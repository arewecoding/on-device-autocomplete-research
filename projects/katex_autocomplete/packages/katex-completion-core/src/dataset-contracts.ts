export const DATASET_SOURCE_KINDS = [
  "documentation-derived",
  "curated-hand-fixtures",
  "public-real-formulas",
  "synthetic-task-generated",
  "interaction-replay-fixtures"
] as const;

export type DatasetSourceKind = (typeof DATASET_SOURCE_KINDS)[number];

export const DATASET_SPLITS = [
  "train",
  "validation",
  "test",
  "evaluation-only"
] as const;

export type DatasetSplit = (typeof DATASET_SPLITS)[number];

export const INTENDED_FORMULA_VALIDITIES = [
  "valid",
  "invalid-incomplete",
  "invalid-unsupported",
  "invalid-other"
] as const;

export type IntendedFormulaValidity =
  (typeof INTENDED_FORMULA_VALIDITIES)[number];

export const VALIDATION_STATUSES = [
  "accepted",
  "rejected",
  "needs-review"
] as const;

export type ValidationStatus = (typeof VALIDATION_STATUSES)[number];

export const DATASET_REJECTION_REASONS = [
  "personal-or-private-content",
  "not-single-line",
  "empty-expression",
  "unsupported-katex-command",
  "invalid-katex",
  "duplicate-exact",
  "duplicate-structural",
  "source-license-unknown",
  "source-provenance-incomplete",
  "quality-too-trivial",
  "quality-too-dense",
  "outside-taxonomy-scope"
] as const;

export type DatasetRejectionReason =
  (typeof DATASET_REJECTION_REASONS)[number];

export const FORMULA_EXTRACTION_METHODS = [
  "manual-curation",
  "documentation-parser",
  "public-dataset-parser",
  "synthetic-generator",
  "local-interaction-replay"
] as const;

export type FormulaExtractionMethod =
  (typeof FORMULA_EXTRACTION_METHODS)[number];

export type RawFormulaRecord = {
  id: string;
  sourceKind: DatasetSourceKind;
  sourceName: string;
  sourceUrl: string | null;
  sourceLicense: string;
  rawFormula: string;
  surroundingText?: string | null;
  extractionMethod: FormulaExtractionMethod;
  collectedAt: string;
  provenanceNotes?: string | null;
};

export type NormalizedFormulaRecord = {
  id: string;
  rawRecordId: string;
  expression: string;
  normalizedExpression: string;
  intendedValidity: IntendedFormulaValidity;
  domains: string[];
  commandFamilies: string[];
  structuralPatterns: string[];
  completionTaskTypes: string[];
  complexity: string;
  structuralFamilyId: string;
  split: DatasetSplit;
  normalizationNotes?: string[];
};

export type DatasetValidationDiagnostic = {
  code: string;
  message: string;
  severity: "info" | "warning" | "error";
};

export type FormulaValidationResultRecord = {
  id: string;
  normalizedRecordId: string;
  status: ValidationStatus;
  renderValid: boolean;
  supportedByProfile: boolean;
  diagnostics: DatasetValidationDiagnostic[];
  rejectionReasons: DatasetRejectionReason[];
  exactDuplicateOf: string | null;
  structuralDuplicateOf: string | null;
  validatedAt: string;
};

export type SyntheticGenerationTask = {
  id: string;
  providerPolicy: "provider-neutral";
  objective: string;
  targetCount: number;
  domains: string[];
  commandFamilies: string[];
  structuralPatterns: string[];
  completionTaskTypes: string[];
  difficultyMix: Record<string, number>;
  requiredCommands: string[];
  forbiddenContent: string[];
  validationRequirements: string[];
};

export const INTERACTION_EVENT_TYPES = [
  "suggestion-shown",
  "suggestion-accepted",
  "suggestion-dismissed",
  "suggestion-edited-after-acceptance",
  "typed-after-rejection"
] as const;

export type InteractionEventType = (typeof INTERACTION_EVENT_TYPES)[number];

export const INTERACTION_SUGGESTION_SOURCES = [
  "deterministic-profile",
  "note-local-memory",
  "global-memory",
  "neural-suggestion"
] as const;

export type InteractionSuggestionSource =
  (typeof INTERACTION_SUGGESTION_SOURCES)[number];

export type CompletionInteractionEvent = {
  id: string;
  sessionId: string;
  eventType: InteractionEventType;
  privacyMode: "local-only";
  timestamp: string;
  context: {
    lineBeforeCursor: string;
    lineAfterCursor: string;
    scopeKind: "inline-math" | "display-math" | "katex-block";
  };
  suggestion: {
    candidateId: string;
    label: string;
    insertText: string;
    rank: number;
    source: InteractionSuggestionSource;
  };
  outcome: {
    accepted: boolean;
    acceptedBy: "tab" | "enter" | "mouse" | "touch" | null;
    finalLine: string;
    postAcceptEditDistance: number | null;
  };
};
