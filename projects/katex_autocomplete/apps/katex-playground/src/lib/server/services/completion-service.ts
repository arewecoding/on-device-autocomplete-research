import { performance } from "node:perf_hooks";

import { createCompletionEngine } from "@arewecoding/katex-completion-core";
import type {
  CompletionEngine,
  CompletionRequest,
  FormulaScope,
  HostMacro
} from "@arewecoding/katex-completion-core";
import {
  createLspSession,
  STANDALONE_LSP_CAPABILITIES
} from "@arewecoding/katex-lsp";
import katex from "katex";

import type {
  PlaygroundHealthResponse,
  PlaygroundInspectRequest,
  PlaygroundInspectResponse
} from "$lib/contracts";

const DEFAULT_SCOPE: FormulaScope = {
  kind: "document",
  scopeId: "playground"
};

const DEFAULT_MAX_CANDIDATES = 5;

const withOptionalProperty = <T extends object, K extends string, V>(
  target: T,
  key: K,
  value: V | undefined
): T & Partial<Record<K, V>> =>
  value === undefined
    ? target
    : {
        ...target,
        [key]: value
      };

const clamp = (value: number, minimum: number, maximum: number): number =>
  Math.min(Math.max(value, minimum), maximum);

const buildScope = (request: PlaygroundInspectRequest): FormulaScope => ({
  kind: request.scopeKind ?? DEFAULT_SCOPE.kind,
  scopeId: request.scopeId ?? DEFAULT_SCOPE.scopeId
});

const buildSelection = (
  request: PlaygroundInspectRequest,
  source: string
): { readonly start: number; readonly end: number } => {
  if (
    typeof request.selectionStart === "number" &&
    typeof request.selectionEnd === "number"
  ) {
    return {
      start: clamp(request.selectionStart, 0, source.length),
      end: clamp(request.selectionEnd, 0, source.length)
    };
  }

  const cursor =
    typeof request.cursor === "number"
      ? clamp(request.cursor, 0, source.length)
      : source.length;

  return { start: cursor, end: cursor };
};

export type CompletionService = {
  health(): PlaygroundHealthResponse;
  inspect(request: PlaygroundInspectRequest): Promise<PlaygroundInspectResponse>;
};

export type RenderPreviewService = {
  render(source: string, macros?: readonly HostMacro[]): {
    readonly html: string;
    readonly error?: string;
  };
};

const escapeHtml = (value: string): string =>
  value
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");

export const createRenderPreviewService = (): RenderPreviewService => ({
  render(source, macros) {
    try {
      const katexMacros =
        macros === undefined
          ? undefined
          : Object.fromEntries(macros.map((macro) => [macro.name, macro.expansion]));
      return {
        html: katex.renderToString(source, {
          displayMode: true,
          throwOnError: true,
          trust: false,
          strict: "error",
          maxExpand: 100,
          ...(katexMacros === undefined ? {} : { macros: katexMacros })
        })
      };
    } catch (error) {
      const message = error instanceof Error ? error.message : String(error);
      return {
        html: `<pre>${escapeHtml(message)}</pre>`,
        error: message
      };
    }
  }
});

export const createCompletionService = (
  engine: CompletionEngine = createCompletionEngine(),
  previewService: RenderPreviewService = createRenderPreviewService()
): CompletionService => ({
  health() {
    return {
      status: "ready",
      localOnly: true,
      workspace: "@arewecoding/katex-autocomplete-workspace",
      runtime: {
        node: process.version
      },
      capabilities: STANDALONE_LSP_CAPABILITIES
    };
  },

  async inspect(request) {
    const source = String(request.text ?? "");
    const scope = buildScope(request);
    const selection = buildSelection(request, source);
    const maxCandidates = clamp(
      request.maxCandidates ?? DEFAULT_MAX_CANDIDATES,
      1,
      10
    );

    const analyzeStarted = performance.now();
    const analysis = engine.analyze(source, selection);
    const analysisMs = performance.now() - analyzeStarted;

    const validationStarted = performance.now();
    const validation = engine.validate(
      source,
      withOptionalProperty({}, "macros", request.macros)
    );
    const validationMs = performance.now() - validationStarted;

    let completionRequest: CompletionRequest = {
      requestId: "playground",
      documentVersion: 1,
      source,
      selection,
      scope
    };
    completionRequest = withOptionalProperty(
      completionRequest,
      "maxCandidates",
      maxCandidates
    );
    completionRequest = withOptionalProperty(
      completionRequest,
      "macros",
      request.macros
    );

    const completionStarted = performance.now();
    const completion = await engine.complete(completionRequest);
    const completionMs = performance.now() - completionStarted;

    const session = createLspSession(engine);
    session.openDocument(
      withOptionalProperty(
        {
          uri: "file:///playground.katex",
          version: 1,
          text: source,
          scope
        },
        "macros",
        request.macros
      )
    );

    return {
      request: {
        source,
        selection,
        scope,
        maxCandidates
      },
      analysis,
      validation,
      completion,
      lsp: {
        diagnostics: session.getDiagnostics("file:///playground.katex"),
        capabilities: session.capabilities()
      },
      preview: previewService.render(source, request.macros),
      metrics: {
        analysisMs: Number(analysisMs.toFixed(1)),
        validationMs: Number(validationMs.toFixed(1)),
        completionMs: Number(completionMs.toFixed(1))
      }
    };
  }
});
