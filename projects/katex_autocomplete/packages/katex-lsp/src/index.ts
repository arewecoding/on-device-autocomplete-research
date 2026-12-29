import { createCompletionEngine } from "@arewecoding/katex-completion-core";
import type {
  CompletionCandidate,
  CompletionDiagnostic,
  CompletionEngine,
  CompletionRequest,
  FormulaScope,
  HostMacro
} from "@arewecoding/katex-completion-core";

export type LspPosition = {
  readonly line: number;
  readonly character: number;
};

export type LspRange = {
  readonly start: LspPosition;
  readonly end: LspPosition;
};

export type LspTextDocument = {
  readonly uri: string;
  readonly version: number;
  readonly text: string;
  readonly scope: FormulaScope;
  readonly macros?: readonly HostMacro[];
};

export type LspDocumentSnapshot = LspTextDocument;

export type LspCompletionItem = {
  readonly label: string;
  readonly detail?: string;
  readonly kind: CompletionCandidate["kind"];
  readonly source: CompletionCandidate["source"];
  readonly score: number;
  readonly textEdit: {
    readonly range: LspRange;
    readonly newText: string;
  };
};

export type LspDiagnostic = {
  readonly severity: CompletionDiagnostic["severity"];
  readonly message: string;
  readonly code?: string;
  readonly range: LspRange;
};

export type LspCompletionResult = {
  readonly documentVersion: number;
  readonly items: readonly LspCompletionItem[];
};

export type LspServerCapabilities = {
  readonly positionEncoding: "utf-16";
  readonly textDocumentSync: "full";
  readonly completionProvider: {
    readonly triggerCharacters: readonly string[];
    readonly resolveProvider: false;
  };
  readonly diagnosticProvider: {
    readonly interFileDependencies: false;
    readonly workspaceDiagnostics: false;
  };
};

export type LspSession = {
  openDocument(document: LspTextDocument): void;
  updateDocument(document: LspTextDocument): void;
  closeDocument(uri: string): void;
  getDocument(uri: string): LspDocumentSnapshot | null;
  getDiagnostics(uri: string): readonly LspDiagnostic[];
  getCompletion(
    uri: string,
    position: LspPosition,
    maxCandidates?: number
  ): Promise<LspCompletionResult>;
  capabilities(): LspServerCapabilities;
};

export const STANDALONE_LSP_CAPABILITIES: LspServerCapabilities = {
  positionEncoding: "utf-16",
  textDocumentSync: "full",
  completionProvider: {
    triggerCharacters: ["\\", "_", "^", "{", "}"],
    resolveProvider: false
  },
  diagnosticProvider: {
    interFileDependencies: false,
    workspaceDiagnostics: false
  }
};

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

const offsetToPosition = (offset: number): LspPosition => ({
  line: 0,
  character: offset
});

const rangeToLsp = (range: { readonly start: number; readonly end: number }): LspRange => ({
  start: offsetToPosition(range.start),
  end: offsetToPosition(range.end)
});

const positionToOffset = (document: LspTextDocument, position: LspPosition): number => {
  if (position.line !== 0) {
    throw new Error("Standalone KaTeX LSP only supports single-line documents.");
  }

  if (position.character < 0 || position.character > document.text.length) {
    throw new Error("LSP position is outside the current single-line document.");
  }

  return position.character;
};

const singleLineDiagnostics = (document: LspTextDocument): readonly LspDiagnostic[] => {
  const newlineOffset = document.text.indexOf("\n");
  if (newlineOffset === -1) {
    return [];
  }

  return [
    {
      severity: "error",
      message: "Standalone KaTeX LSP currently supports exactly one physical line.",
      code: "single-line-only",
      range: {
        start: { line: 0, character: newlineOffset },
        end: { line: 1, character: 0 }
      }
    }
  ];
};

const mapCompletionCandidate = (candidate: CompletionCandidate): LspCompletionItem =>
  withOptionalProperty(
    {
      label: candidate.label,
      kind: candidate.kind,
      source: candidate.source,
      score: candidate.score,
      textEdit: {
        range: rangeToLsp(candidate.textEdit.range),
        newText: candidate.textEdit.newText
      }
    },
    "detail",
    candidate.detail
  );

const mapDiagnostic = (diagnostic: CompletionDiagnostic): LspDiagnostic =>
  withOptionalProperty(
    {
      severity: diagnostic.severity,
      message: diagnostic.message,
      range: rangeToLsp(diagnostic.range)
    },
    "code",
    diagnostic.code
  );

export const createLspSession = (
  engine: CompletionEngine = createCompletionEngine()
): LspSession => {
  const documents = new Map<string, LspTextDocument>();

  const getRequiredDocument = (uri: string): LspTextDocument => {
    const document = documents.get(uri);
    if (document === undefined) {
      throw new Error(`document is not open: ${uri}`);
    }
    return document;
  };

  return {
    openDocument(document: LspTextDocument): void {
      documents.set(document.uri, document);
    },

    updateDocument(document: LspTextDocument): void {
      const current = getRequiredDocument(document.uri);
      if (document.version <= current.version) {
        throw new Error(
          `stale document version for ${document.uri}: ${document.version} <= ${current.version}`
        );
      }
      documents.set(document.uri, document);
    },

    closeDocument(uri: string): void {
      documents.delete(uri);
    },

    getDocument(uri: string): LspDocumentSnapshot | null {
      return documents.get(uri) ?? null;
    },

    getDiagnostics(uri: string): readonly LspDiagnostic[] {
      const document = getRequiredDocument(uri);
      const validation = engine.validate(
        document.text,
        withOptionalProperty({}, "macros", document.macros)
      );

      return [
        ...singleLineDiagnostics(document),
        ...validation.diagnostics.map(mapDiagnostic)
      ];
    },

    async getCompletion(
      uri: string,
      position: LspPosition,
      maxCandidates?: number
    ): Promise<LspCompletionResult> {
      const document = getRequiredDocument(uri);
      const offset = positionToOffset(document, position);
      let request: CompletionRequest = {
        requestId: uri,
        documentVersion: document.version,
        source: document.text,
        selection: {
          start: offset,
          end: offset
        },
        scope: document.scope
      };
      request = withOptionalProperty(request, "maxCandidates", maxCandidates);
      request = withOptionalProperty(request, "macros", document.macros);

      const response = await engine.complete(request);
      return {
        documentVersion: document.version,
        items: response.candidates.map(mapCompletionCandidate)
      };
    },

    capabilities(): LspServerCapabilities {
      return STANDALONE_LSP_CAPABILITIES;
    }
  };
};
