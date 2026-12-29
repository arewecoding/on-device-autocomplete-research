export type Utf16Offset = number;

export type TextRange = {
  readonly start: Utf16Offset;
  readonly end: Utf16Offset;
};

export type TextSelection = TextRange;

export type AnalyzerMode = "math" | "text";

export type GroupKind = "brace" | "bracket";

export type GroupState = {
  readonly kind: GroupKind;
  readonly start: Utf16Offset;
  readonly end?: Utf16Offset;
  readonly modeAtOpen: AnalyzerMode;
  readonly introducedByCommand?: string;
};

export type EnvironmentState = {
  readonly name: string;
  readonly start: Utf16Offset;
  readonly rowIndex: number;
};

export type ScriptKind = "subscript" | "superscript";

export type PendingScriptState = {
  readonly kind: ScriptKind;
  readonly operatorOffset: Utf16Offset;
  readonly awaitingArgument: boolean;
};

export type ArgumentExpectation = {
  readonly command: string;
  readonly expectedArgumentCount: number;
  readonly completedArgumentCount: number;
  readonly nextArgumentIndex: number;
  readonly isInsideArgument: boolean;
};

export type CompletionCandidateKind =
  | "command"
  | "snippet"
  | "formula"
  | "fragment"
  | "symbol";

export type CompletionCandidateSource =
  | "deterministic"
  | "memory"
  | "retrieval"
  | "ngram"
  | "model";

export type DiagnosticSeverity = "error" | "warning" | "info";

export type FormulaRecordKind = "formula" | "fragment" | "symbol" | "snippet";

export type FormulaScopeKind = "session" | "document" | "workspace" | "global";

export type FormulaPrivacy = "private" | "shared";

export type HostMacro = {
  readonly name: string;
  readonly expansion: string;
  readonly argumentCount?: number;
};

export type FormulaScope = {
  readonly kind: FormulaScopeKind;
  readonly scopeId: string;
};

export type CompletionRequest = {
  readonly requestId: string;
  readonly documentVersion: number;
  readonly source: string;
  readonly selection: TextSelection;
  readonly scope: FormulaScope;
  readonly maxCandidates?: number;
  readonly macros?: readonly HostMacro[];
};

export type ScoreEvidence = Readonly<Record<string, number>>;

export type CompletionSnippet = {
  readonly template: string;
  readonly tabStops: readonly Utf16Offset[];
};

export type CompletionCandidate = {
  readonly id: string;
  readonly label: string;
  readonly kind: CompletionCandidateKind;
  readonly source: CompletionCandidateSource;
  readonly score: number;
  readonly scoreEvidence: ScoreEvidence;
  readonly textEdit: {
    readonly range: TextRange;
    readonly newText: string;
  };
  readonly snippet?: CompletionSnippet;
  readonly detail?: string;
};

export type CompletionDiagnostic = {
  readonly severity: DiagnosticSeverity;
  readonly message: string;
  readonly range: TextRange;
  readonly code?: string;
};

export type AnalysisState = {
  readonly replacementRange: TextRange;
  readonly activeCommand?: string;
  readonly activeCommandRange?: TextRange;
  readonly openGroupCount: number;
  readonly openGroups: readonly GroupState[];
  readonly activeEnvironment?: string;
  readonly environmentStack: readonly EnvironmentState[];
  readonly inMathMode: boolean;
  readonly mode: AnalyzerMode;
  readonly selectionLength: number;
  readonly sourceLength: number;
  readonly rowIndex: number;
  readonly argumentExpectation?: ArgumentExpectation;
  readonly pendingScript?: PendingScriptState;
  readonly scannedWindow: TextRange;
  readonly truncated: boolean;
};

export type CompletionResponse = {
  readonly requestId: string;
  readonly documentVersion: number;
  readonly selection: TextSelection;
  readonly candidates: readonly CompletionCandidate[];
  readonly diagnostics: readonly CompletionDiagnostic[];
};

export type ValidationOptions = {
  readonly macros?: readonly HostMacro[];
};

export type ValidationResult = {
  readonly valid: boolean;
  readonly diagnostics: readonly CompletionDiagnostic[];
};

export type CompletionOptions = {
  readonly signal?: AbortSignal;
};

export type CompletionEngine = {
  analyze(source: string, selection: TextSelection): AnalysisState;
  validate(source: string, options?: ValidationOptions): ValidationResult;
  complete(
    request: CompletionRequest,
    options?: CompletionOptions
  ): Promise<CompletionResponse>;
};

export type FormulaRecord = {
  readonly id: string;
  readonly kind: FormulaRecordKind;
  readonly scope: FormulaScope;
  readonly source: string;
  readonly label?: string;
  readonly metadata?: Readonly<Record<string, string>>;
  readonly provenance?: string;
  readonly privacy?: FormulaPrivacy;
  readonly usageCount?: number;
  readonly createdAt: string;
  readonly updatedAt: string;
};

export type FormulaSearchQuery = {
  readonly scope: FormulaScope;
  readonly kinds?: readonly FormulaRecordKind[];
  readonly prefix?: string;
  readonly source?: string;
  readonly limit: number;
};

export type FormulaSearchHit = {
  readonly record: FormulaRecord;
  readonly score: number;
  readonly evidence: ScoreEvidence;
};

export type FormulaStore = {
  upsert(record: FormulaRecord): Promise<void>;
  remove(recordId: string): Promise<void>;
  get(recordId: string): Promise<FormulaRecord | null>;
  list(scope: FormulaScope): Promise<readonly FormulaRecord[]>;
};

export type FormulaRetriever = {
  search(query: FormulaSearchQuery): Promise<readonly FormulaSearchHit[]>;
  rebuild(records: readonly FormulaRecord[]): Promise<void>;
};

export type FeedbackEventType = "shown" | "accepted" | "dismissed";

export type FeedbackEvent = {
  readonly requestId: string;
  readonly candidateId: string;
  readonly eventType: FeedbackEventType;
  readonly occurredAt: string;
  readonly scope: FormulaScope;
  readonly recordId?: string;
};

export type FeedbackStore = {
  record(event: FeedbackEvent): Promise<void>;
};

export type ContractFixture = {
  readonly id: string;
  readonly title: string;
  readonly request: CompletionRequest;
  readonly response: CompletionResponse;
  readonly analysis: AnalysisState;
  readonly memoryRecords?: readonly FormulaRecord[];
};
