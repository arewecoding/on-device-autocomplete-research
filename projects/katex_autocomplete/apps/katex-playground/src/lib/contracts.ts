import type {
  AnalysisState,
  CompletionResponse,
  FormulaScope,
  HostMacro,
  ValidationResult
} from "@arewecoding/katex-completion-core";
import type {
  LspDiagnostic,
  LspServerCapabilities
} from "@arewecoding/katex-lsp";

export type PlaygroundInspectRequest = {
  readonly text: string;
  readonly cursor?: number;
  readonly selectionStart?: number;
  readonly selectionEnd?: number;
  readonly scopeKind?: FormulaScope["kind"];
  readonly scopeId?: string;
  readonly maxCandidates?: number;
  readonly macros?: readonly HostMacro[];
};

export type PlaygroundHealthResponse = {
  readonly status: "ready";
  readonly localOnly: true;
  readonly workspace: string;
  readonly runtime: {
    readonly node: string;
  };
  readonly capabilities: LspServerCapabilities;
};

export type PlaygroundInspectResponse = {
  readonly request: {
    readonly source: string;
    readonly selection: {
      readonly start: number;
      readonly end: number;
    };
    readonly scope: FormulaScope;
    readonly maxCandidates: number;
  };
  readonly analysis: AnalysisState;
  readonly validation: ValidationResult;
  readonly completion: CompletionResponse;
  readonly lsp: {
    readonly diagnostics: readonly LspDiagnostic[];
    readonly capabilities: LspServerCapabilities;
  };
  readonly preview: {
    readonly html: string;
    readonly error?: string;
  };
  readonly metrics: {
    readonly analysisMs: number;
    readonly validationMs: number;
    readonly completionMs: number;
  };
};
