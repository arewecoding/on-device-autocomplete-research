import { KATEX_PROFILE_ENTRIES } from "@arewecoding/katex-language-profile";

import {
  DATASET_REJECTION_REASONS,
  DATASET_SOURCE_KINDS,
  DATASET_SPLITS,
  FORMULA_EXTRACTION_METHODS,
  INTENDED_FORMULA_VALIDITIES,
  VALIDATION_STATUSES
} from "./dataset-contracts.js";
import type {
  DatasetRejectionReason,
  DatasetValidationDiagnostic,
  FormulaValidationResultRecord,
  NormalizedFormulaRecord,
  RawFormulaRecord,
  ValidationStatus
} from "./dataset-contracts.js";
import { validateFormula } from "./validator.js";

export type DatasetRecordPair = {
  readonly raw: RawFormulaRecord;
  readonly normalized: NormalizedFormulaRecord;
};

export type DatasetValidationPipeline = {
  validate(pair: DatasetRecordPair): FormulaValidationResultRecord;
};

export type DatasetValidationOptions = {
  readonly validatedAt?: string;
  readonly maxPerStructuralFamily?: number;
};

type SeenRecord = {
  readonly id: string;
  readonly split: NormalizedFormulaRecord["split"];
  readonly count: number;
};

const PROFILE_COMMANDS = new Set(
  KATEX_PROFILE_ENTRIES.filter((entry) => entry.kind === "command").map(
    (entry) => entry.name
  )
);

const PROFILE_ENVIRONMENTS = new Set(
  KATEX_PROFILE_ENTRIES.filter((entry) => entry.kind === "environment").map(
    (entry) => entry.name
  )
);

const PROFILE_GLUE_COMMANDS = new Set(["\\begin", "\\end"]);

const PROFILE_CONTROL_SYMBOLS = new Set([
  "\\\\",
  "\\ ",
  "\\!",
  "\\,",
  "\\;",
  "\\:",
  "\\_",
  "\\{",
  "\\}"
]);

const EMAIL_OR_PHONE_PATTERN =
  /[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}|(?:\b|\+)(?:\d{1,3}[-.\s]?)?\(?\d{3}\)?[-.\s]\d{3}[-.\s]\d{4}\b/;

const PERSONAL_FORMULA_SIGNAL_PATTERN =
  /(?<![A-Za-z0-9])(email|gmail|phone|address|salary|password|secret|private|ssn|john|jane)(?![A-Za-z0-9])/i;

const PERSONAL_CONTEXT_SIGNAL_PATTERN =
  /(?<![A-Za-z0-9])(email|gmail|phone|address|salary|password|ssn)(?![A-Za-z0-9])|(?<![A-Za-z0-9])(?:private|secret|personal)\s+(?:note|notes|salary|journal|diary|account|email|address|phone|data)(?![A-Za-z0-9])/i;

const COMMAND_PATTERN = /\\[A-Za-z]+|\\[^A-Za-z\s]/g;

const makeDiagnostic = (
  code: string,
  message: string,
  severity: DatasetValidationDiagnostic["severity"] = "error"
): DatasetValidationDiagnostic => ({
  code,
  message,
  severity
});

const isNonEmptyString = (value: unknown): value is string =>
  typeof value === "string" && value.trim().length > 0;

const asString = (value: unknown): string =>
  typeof value === "string" ? value : "";

const hasAllowedValue = <T extends readonly string[]>(
  values: T,
  value: unknown
): value is T[number] =>
  typeof value === "string" && (values as readonly string[]).includes(value);

const pushReason = (
  target: DatasetRejectionReason[],
  reason: DatasetRejectionReason
) => {
  if (!target.includes(reason)) {
    target.push(reason);
  }
};

const inferStatus = (
  normalized: NormalizedFormulaRecord,
  rejectionReasons: readonly DatasetRejectionReason[],
  renderValid: boolean
): ValidationStatus => {
  if (rejectionReasons.length === 0) {
    if (
      !renderValid &&
      normalized.intendedValidity !== "valid" &&
      normalized.split === "evaluation-only"
    ) {
      return "needs-review";
    }

    return "accepted";
  }

  return "rejected";
};

const validateRawShape = (
  raw: RawFormulaRecord,
  diagnostics: DatasetValidationDiagnostic[],
  rejectionReasons: DatasetRejectionReason[]
) => {
  const requiredStringFields: Array<keyof RawFormulaRecord> = [
    "id",
    "sourceName",
    "sourceLicense",
    "rawFormula",
    "collectedAt"
  ];

  for (const field of requiredStringFields) {
    if (!isNonEmptyString(raw[field])) {
      diagnostics.push(
        makeDiagnostic(
          "dataset-provenance-incomplete",
          `Raw record field '${field}' is required.`
        )
      );
      pushReason(rejectionReasons, "source-provenance-incomplete");
    }
  }

  if (!hasAllowedValue(DATASET_SOURCE_KINDS, raw.sourceKind)) {
    diagnostics.push(
      makeDiagnostic(
        "dataset-source-kind-invalid",
        `Source kind '${String(raw.sourceKind)}' is not part of the dataset contract.`
      )
    );
    pushReason(rejectionReasons, "source-provenance-incomplete");
  }

  if (!hasAllowedValue(FORMULA_EXTRACTION_METHODS, raw.extractionMethod)) {
    diagnostics.push(
      makeDiagnostic(
        "dataset-extraction-method-invalid",
        `Extraction method '${String(raw.extractionMethod)}' is not part of the dataset contract.`
      )
    );
    pushReason(rejectionReasons, "source-provenance-incomplete");
  }

  if (asString(raw.sourceLicense).trim().toLowerCase() === "unknown") {
    diagnostics.push(
      makeDiagnostic(
        "dataset-source-license-unknown",
        "Source license must be known before a record can enter the dataset."
      )
    );
    pushReason(rejectionReasons, "source-license-unknown");
  }

  const formulaText = asString(raw.rawFormula);
  const contextText = `${asString(raw.surroundingText)} ${asString(raw.provenanceNotes)}`;
  if (
    EMAIL_OR_PHONE_PATTERN.test(formulaText) ||
    EMAIL_OR_PHONE_PATTERN.test(contextText) ||
    PERSONAL_FORMULA_SIGNAL_PATTERN.test(formulaText) ||
    PERSONAL_CONTEXT_SIGNAL_PATTERN.test(contextText)
  ) {
    diagnostics.push(
      makeDiagnostic(
        "dataset-personal-content",
        "Record contains a personal/private-content signal and must stay out of the dataset."
      )
    );
    pushReason(rejectionReasons, "personal-or-private-content");
  }
};

const validateNonEmptyStringArray = (
  value: unknown,
  field: string,
  diagnostics: DatasetValidationDiagnostic[],
  rejectionReasons: DatasetRejectionReason[]
) => {
  const valid =
    Array.isArray(value) &&
    value.length > 0 &&
    value.every((item) => isNonEmptyString(item));

  if (!valid) {
    diagnostics.push(
      makeDiagnostic(
        "dataset-array-field-invalid",
        `Normalized record field '${field}' must be a non-empty string array.`
      )
    );
    pushReason(rejectionReasons, "outside-taxonomy-scope");
  }
};

const validateNormalizedShape = (
  normalized: NormalizedFormulaRecord,
  diagnostics: DatasetValidationDiagnostic[],
  rejectionReasons: DatasetRejectionReason[]
) => {
  const requiredStringFields: Array<keyof NormalizedFormulaRecord> = [
    "id",
    "rawRecordId",
    "expression",
    "normalizedExpression",
    "complexity",
    "structuralFamilyId"
  ];

  for (const field of requiredStringFields) {
    if (!isNonEmptyString(normalized[field])) {
      diagnostics.push(
        makeDiagnostic(
          "dataset-normalized-field-missing",
          `Normalized record field '${field}' is required.`
        )
      );
    }
  }

  if (!hasAllowedValue(INTENDED_FORMULA_VALIDITIES, normalized.intendedValidity)) {
    diagnostics.push(
      makeDiagnostic(
        "dataset-intended-validity-invalid",
        `Intended validity '${String(normalized.intendedValidity)}' is not part of the dataset contract.`
      )
    );
  }

  if (!hasAllowedValue(DATASET_SPLITS, normalized.split)) {
    diagnostics.push(
      makeDiagnostic(
        "dataset-split-invalid",
        `Split '${String(normalized.split)}' is not part of the dataset contract.`
      )
    );
  }

  if (!isNonEmptyString(normalized.normalizedExpression)) {
    pushReason(rejectionReasons, "empty-expression");
  }

  validateNonEmptyStringArray(
    normalized.domains,
    "domains",
    diagnostics,
    rejectionReasons
  );
  validateNonEmptyStringArray(
    normalized.commandFamilies,
    "commandFamilies",
    diagnostics,
    rejectionReasons
  );
  validateNonEmptyStringArray(
    normalized.structuralPatterns,
    "structuralPatterns",
    diagnostics,
    rejectionReasons
  );
  validateNonEmptyStringArray(
    normalized.completionTaskTypes,
    "completionTaskTypes",
    diagnostics,
    rejectionReasons
  );
};

const validateLineScope = (
  expression: string,
  diagnostics: DatasetValidationDiagnostic[],
  rejectionReasons: DatasetRejectionReason[]
) => {
  if (expression.trim().length === 0) {
    diagnostics.push(
      makeDiagnostic(
        "dataset-empty-expression",
        "Formula expression must not be empty."
      )
    );
    pushReason(rejectionReasons, "empty-expression");
  }

  if (expression.includes("\n") || expression.includes("\r")) {
    diagnostics.push(
      makeDiagnostic(
        "dataset-not-single-line",
        "Formula expression must stay on a single physical line."
      )
    );
    pushReason(rejectionReasons, "not-single-line");
  }
};

const listCommands = (expression: string): string[] =>
  [...expression.matchAll(COMMAND_PATTERN)].map((match) => match[0]);

const validateProfileSupport = (
  expression: string,
  diagnostics: DatasetValidationDiagnostic[],
  rejectionReasons: DatasetRejectionReason[]
): boolean => {
  const unsupportedCommands = [...new Set(listCommands(expression))].filter(
    (command) =>
      !PROFILE_COMMANDS.has(command) &&
      !PROFILE_GLUE_COMMANDS.has(command) &&
      !PROFILE_CONTROL_SYMBOLS.has(command)
  );

  const unsupportedEnvironments = [
    ...expression.matchAll(/\\(?:begin|end)\{([^}]+)\}/g)
  ]
    .map((match) => match[1])
    .filter(
      (environmentName): environmentName is string =>
        environmentName !== undefined &&
        !PROFILE_ENVIRONMENTS.has(environmentName)
    );

  if (unsupportedCommands.length === 0 && unsupportedEnvironments.length === 0) {
    return true;
  }

  const unsupportedEntries = [...unsupportedCommands, ...unsupportedEnvironments];
  diagnostics.push(
    makeDiagnostic(
      "dataset-unsupported-command",
      `Formula uses commands or environments outside the pinned profile: ${unsupportedEntries.join(", ")}.`
    )
  );
  pushReason(rejectionReasons, "unsupported-katex-command");
  return false;
};

const validateRender = (
  normalized: NormalizedFormulaRecord,
  diagnostics: DatasetValidationDiagnostic[],
  rejectionReasons: DatasetRejectionReason[]
): boolean => {
  const renderResult = validateFormula(normalized.normalizedExpression);
  diagnostics.push(
    ...renderResult.diagnostics.map((diagnostic) =>
      makeDiagnostic(
        diagnostic.code ?? "katex-validation-error",
        diagnostic.message,
        diagnostic.severity
      )
    )
  );

  if (!renderResult.valid && normalized.intendedValidity === "valid") {
    pushReason(rejectionReasons, "invalid-katex");
  }

  return renderResult.valid;
};

const createValidationResult = (
  normalized: NormalizedFormulaRecord,
  renderValid: boolean,
  supportedByProfile: boolean,
  diagnostics: DatasetValidationDiagnostic[],
  rejectionReasons: DatasetRejectionReason[],
  duplicates: {
    exactDuplicateOf: string | null;
    structuralDuplicateOf: string | null;
  },
  validatedAt: string
): FormulaValidationResultRecord => ({
  id: `validation-${normalized.id}`,
  normalizedRecordId: normalized.id,
  status: inferStatus(normalized, rejectionReasons, renderValid),
  renderValid,
  supportedByProfile,
  diagnostics,
  rejectionReasons,
  exactDuplicateOf: duplicates.exactDuplicateOf,
  structuralDuplicateOf: duplicates.structuralDuplicateOf,
  validatedAt
});

export const validateDatasetRecord = (
  pair: DatasetRecordPair,
  options: DatasetValidationOptions = {}
): FormulaValidationResultRecord => {
  const pipeline = createDatasetValidationPipeline(options);
  return pipeline.validate(pair);
};

export const createDatasetValidationPipeline = (
  options: DatasetValidationOptions = {}
): DatasetValidationPipeline => {
  const seenByExpression = new Map<string, SeenRecord>();
  const seenByStructuralFamily = new Map<string, SeenRecord>();
  const validatedAt = options.validatedAt ?? new Date().toISOString();
  const maxPerStructuralFamily = Math.max(
    1,
    options.maxPerStructuralFamily ?? 1
  );

  return {
    validate(pair) {
      const diagnostics: DatasetValidationDiagnostic[] = [];
      const rejectionReasons: DatasetRejectionReason[] = [];

      validateRawShape(pair.raw, diagnostics, rejectionReasons);
      validateNormalizedShape(pair.normalized, diagnostics, rejectionReasons);

      if (pair.raw.id !== pair.normalized.rawRecordId) {
        diagnostics.push(
          makeDiagnostic(
            "dataset-raw-record-link-mismatch",
            `Normalized record '${pair.normalized.id}' points to raw record '${pair.normalized.rawRecordId}', but '${pair.raw.id}' was provided.`
          )
        );
        pushReason(rejectionReasons, "source-provenance-incomplete");
      }

      const normalizedExpression = asString(pair.normalized.normalizedExpression);

      validateLineScope(
        normalizedExpression,
        diagnostics,
        rejectionReasons
      );

      const exactDuplicateOf =
        seenByExpression.get(normalizedExpression)?.id ?? null;
      const structuralDuplicate =
        seenByStructuralFamily.get(pair.normalized.structuralFamilyId) ?? null;

      if (exactDuplicateOf !== null) {
        diagnostics.push(
          makeDiagnostic(
            "dataset-exact-duplicate",
            `Formula is an exact duplicate of '${exactDuplicateOf}'.`
          )
        );
        pushReason(rejectionReasons, "duplicate-exact");
      }

      let hasSplitLeakage = false;
      let exceedsFamilyCap = false;

      if (structuralDuplicate !== null) {
        hasSplitLeakage =
          structuralDuplicate.split !== pair.normalized.split;
        exceedsFamilyCap =
          structuralDuplicate.count >= maxPerStructuralFamily;

        if (hasSplitLeakage) {
          diagnostics.push(
            makeDiagnostic(
              "dataset-structural-split-leakage",
              `Structural family '${pair.normalized.structuralFamilyId}' appears in both '${structuralDuplicate.split}' and '${pair.normalized.split}'.`
            )
          );
          pushReason(rejectionReasons, "duplicate-structural");
        } else if (exceedsFamilyCap) {
          diagnostics.push(
            makeDiagnostic(
              "dataset-structural-duplicate",
              `Formula belongs to an already-seen structural family from '${structuralDuplicate.id}'.`
            )
          );
          pushReason(rejectionReasons, "duplicate-structural");
        }
      }

      const structuralDuplicateOf =
        hasSplitLeakage || exceedsFamilyCap
          ? structuralDuplicate?.id ?? null
          : null;

      const supportedByProfile = validateProfileSupport(
        normalizedExpression,
        diagnostics,
        rejectionReasons
      );
      const renderValid =
        rejectionReasons.includes("not-single-line") ||
        rejectionReasons.includes("empty-expression")
          ? false
          : validateRender(
              {
                ...pair.normalized,
                normalizedExpression
              },
              diagnostics,
              rejectionReasons
            );

      const result = createValidationResult(
        pair.normalized,
        renderValid,
        supportedByProfile,
        diagnostics,
        rejectionReasons,
        { exactDuplicateOf, structuralDuplicateOf },
        validatedAt
      );

      if (
        result.status === "accepted" ||
        (result.status === "needs-review" &&
          pair.normalized.split === "evaluation-only")
      ) {
        seenByExpression.set(normalizedExpression, {
          id: pair.normalized.id,
          split: pair.normalized.split,
          count: 1
        });
        seenByStructuralFamily.set(pair.normalized.structuralFamilyId, {
          id: structuralDuplicate?.id ?? pair.normalized.id,
          split: structuralDuplicate?.split ?? pair.normalized.split,
          count: (structuralDuplicate?.count ?? 0) + 1
        });
      }

      for (const reason of rejectionReasons) {
        if (!DATASET_REJECTION_REASONS.includes(reason)) {
          throw new Error(`Unexpected dataset rejection reason: ${reason}`);
        }
      }

      if (!VALIDATION_STATUSES.includes(result.status)) {
        throw new Error(`Unexpected dataset validation status: ${result.status}`);
      }

      return result;
    }
  };
};
