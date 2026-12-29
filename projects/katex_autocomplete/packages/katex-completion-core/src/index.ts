export { analyzeFormula } from "./analyzer.js";
export { createCompletionEngine } from "./engine.js";
export type { CompletionEngineOptions } from "./engine.js";
export {
  evaluateCompletionFixtures,
  evaluateRetrievalFixtures,
  loadRetrievalRecords
} from "./eval.js";
export {
  DATASET_REJECTION_REASONS,
  DATASET_SOURCE_KINDS,
  DATASET_SPLITS,
  FORMULA_EXTRACTION_METHODS,
  INTENDED_FORMULA_VALIDITIES,
  INTERACTION_EVENT_TYPES,
  INTERACTION_SUGGESTION_SOURCES,
  VALIDATION_STATUSES
} from "./dataset-contracts.js";
export type {
  CompletionInteractionEvent,
  DatasetRejectionReason,
  DatasetSourceKind,
  DatasetSplit,
  DatasetValidationDiagnostic,
  FormulaExtractionMethod,
  FormulaValidationResultRecord,
  IntendedFormulaValidity,
  InteractionEventType,
  InteractionSuggestionSource,
  NormalizedFormulaRecord,
  RawFormulaRecord,
  SyntheticGenerationTask,
  ValidationStatus
} from "./dataset-contracts.js";
export {
  createDatasetValidationPipeline,
  validateDatasetRecord
} from "./dataset-validation.js";
export type {
  DatasetRecordPair,
  DatasetValidationOptions,
  DatasetValidationPipeline
} from "./dataset-validation.js";
export {
  createMarkdownFormulaAdapter,
  ingestFormulaSourceManifest
} from "./dataset-ingestion.js";
export type {
  FormulaCandidate,
  FormulaIngestionResult,
  FormulaSourceAdapter,
  FormulaSourceAdapterKind,
  FormulaSourceManifest,
  FormulaSourceManifestEntry
} from "./dataset-ingestion.js";
export type {
  CompletionEvalFixture,
  CompletionEvalMetrics,
  RetrievalEvalFixture,
  RetrievalEvalMetrics
} from "./eval.js";
export {
  deriveFormulaFeatures,
  InMemoryFeedbackStore,
  InMemoryFormulaRetriever,
  InMemoryFormulaStore
} from "./memory.js";
export { validateFormula } from "./validator.js";
export type {
  AnalysisState,
  AnalyzerMode,
  ArgumentExpectation,
  CompletionCandidate,
  CompletionCandidateKind,
  CompletionCandidateSource,
  CompletionDiagnostic,
  CompletionEngine,
  CompletionOptions,
  CompletionRequest,
  CompletionResponse,
  CompletionSnippet,
  ContractFixture,
  DiagnosticSeverity,
  FormulaPrivacy,
  EnvironmentState,
  FeedbackEvent,
  FeedbackEventType,
  FeedbackStore,
  FormulaRecord,
  FormulaRecordKind,
  FormulaRetriever,
  FormulaScope,
  FormulaScopeKind,
  FormulaSearchHit,
  FormulaSearchQuery,
  FormulaStore,
  GroupKind,
  GroupState,
  HostMacro,
  PendingScriptState,
  ScoreEvidence,
  ScriptKind,
  TextRange,
  TextSelection,
  Utf16Offset,
  ValidationOptions,
  ValidationResult
} from "./contracts.js";
export { CONTRACT_FIXTURES } from "./fixtures.js";
