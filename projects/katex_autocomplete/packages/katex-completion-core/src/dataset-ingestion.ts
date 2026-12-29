import type {
  DatasetSourceKind,
  DatasetSplit,
  FormulaExtractionMethod,
  FormulaValidationResultRecord,
  NormalizedFormulaRecord,
  RawFormulaRecord
} from "./dataset-contracts.js";
import {
  createDatasetValidationPipeline,
  type DatasetValidationOptions
} from "./dataset-validation.js";

export type FormulaSourceAdapterKind = "markdown-latex";

export type FormulaSourceManifest = {
  readonly version: string;
  readonly defaults: {
    readonly split: DatasetSplit;
    readonly collectedAt: string;
  };
  readonly sources: readonly FormulaSourceManifestEntry[];
};

export type FormulaSourceManifestEntry = {
  readonly id: string;
  readonly sourceKind: DatasetSourceKind;
  readonly sourceName: string;
  readonly sourceUrl: string | null;
  readonly sourceLicense: string;
  readonly adapterKind: FormulaSourceAdapterKind;
  readonly content: string;
  readonly collectedAt?: string;
  readonly defaultDomains?: readonly string[];
  readonly provenanceNotes?: string;
};

export type FormulaCandidate = {
  readonly rawFormula: string;
  readonly surroundingText: string | null;
  readonly extractionMethod: FormulaExtractionMethod;
};

export type FormulaSourceAdapter = {
  readonly kind: FormulaSourceAdapterKind;
  extract(source: FormulaSourceManifestEntry): FormulaCandidate[];
};

export type FormulaIngestionResult = {
  readonly manifestVersion: string;
  readonly rawRecords: RawFormulaRecord[];
  readonly normalizedRecords: NormalizedFormulaRecord[];
  readonly validationResults: FormulaValidationResultRecord[];
};

const MARKDOWN_LATEX_PATTERN =
  /(?<!\\)\$\$([^\r\n]+?)(?<!\\)\$\$|(?<![$\\])\$([^$\r\n]+?)(?<!\\)\$(?!\$)/g;

const COMMAND_PATTERN = /\\[A-Za-z]+|\\[^A-Za-z\s]/g;

const collapseWhitespace = (value: string): string =>
  value.replace(/\s+/g, " ").trim();

const getLineAround = (content: string, start: number): string => {
  const lineStart = content.lastIndexOf("\n", start) + 1;
  const nextLine = content.indexOf("\n", start);
  const lineEnd = nextLine === -1 ? content.length : nextLine;
  return collapseWhitespace(content.slice(lineStart, lineEnd));
};

const unique = (values: readonly string[]): string[] => [...new Set(values)];

const listCommands = (expression: string): string[] =>
  unique([...expression.matchAll(COMMAND_PATTERN)].map((match) => match[0]));

const extractMarkdownLatex = (
  source: FormulaSourceManifestEntry
): FormulaCandidate[] =>
  [...source.content.matchAll(MARKDOWN_LATEX_PATTERN)].map((match) => ({
    rawFormula: collapseWhitespace(match[1] ?? match[2] ?? ""),
    surroundingText:
      typeof match.index === "number"
        ? getLineAround(source.content, match.index)
        : null,
    extractionMethod: "documentation-parser"
  }));

export const createMarkdownFormulaAdapter = (): FormulaSourceAdapter => ({
  kind: "markdown-latex",
  extract(source) {
    return extractMarkdownLatex(source).filter(
      (candidate) => candidate.rawFormula.length > 0
    );
  }
});

const getAdapter = (kind: FormulaSourceAdapterKind): FormulaSourceAdapter => {
  switch (kind) {
    case "markdown-latex":
      return createMarkdownFormulaAdapter();
  }
};

const padOccurrence = (index: number): string =>
  String(index + 1).padStart(3, "0");

const inferCommandFamilies = (commands: readonly string[]): string[] => {
  const families: string[] = [];

  if (
    commands.some((command) =>
      ["\\alpha", "\\beta", "\\eta", "\\epsilon"].includes(command)
    )
  ) {
    families.push("greek-lowercase");
  }

  if (
    commands.some((command) =>
      ["\\sqrt", "\\frac", "\\binom"].includes(command)
    )
  ) {
    families.push("structures");
  }

  if (
    commands.some((command) =>
      ["\\sin", "\\cos", "\\log", "\\ln"].includes(command)
    )
  ) {
    families.push("operators");
  }

  if (commands.length === 0) {
    families.push("plain-expression");
  }

  return unique(families.length > 0 ? families : ["general-command"]);
};

const inferStructuralPatterns = (
  expression: string,
  commands: readonly string[]
): string[] => {
  const patterns: string[] = [];

  if (expression.includes("\\sqrt")) {
    patterns.push("root");
  }

  if (expression.includes("\\frac")) {
    patterns.push("fraction");
  }

  if (/[A-Za-z0-9}\])][_^]/.test(expression)) {
    patterns.push("scripted-symbol");
  }

  if (/[=<>]/.test(expression)) {
    patterns.push("binary-relation");
  }

  if (patterns.length === 0 && commands.length === 0) {
    patterns.push("symbol-only");
  }

  return unique(patterns.length > 0 ? patterns : ["generic-expression"]);
};

const inferCompletionTaskTypes = (
  expression: string,
  commands: readonly string[]
): string[] => {
  const taskTypes: string[] = [];

  if (commands.length > 0) {
    taskTypes.push("command-prefix");
  }

  if (expression.includes("\\sqrt") || expression.includes("\\frac")) {
    taskTypes.push("structural-snippet");
  }

  if (expression.includes("_") || expression.includes("^")) {
    taskTypes.push("script-continuation");
  }

  return unique(taskTypes.length > 0 ? taskTypes : ["formula-continuation"]);
};

const inferComplexity = (
  expression: string,
  commands: readonly string[]
): string => {
  const commandCount = commands.length;
  const symbolCount = expression.replace(/\s/g, "").length;

  if (symbolCount <= 8 && commandCount <= 1) {
    return "level-1-atomic";
  }

  if (symbolCount <= 24 && commandCount <= 2) {
    return "level-2-simple-expression";
  }

  return "level-3-composed-expression";
};

const deriveStructuralFamilyId = (
  expression: string,
  commands: readonly string[]
): string => {
  const commandSkeleton = commands
    .map((command) => command.replace("\\", "cmd-"))
    .join("-");
  const skeleton = expression
    .replace(/\\[A-Za-z]+/g, "\\cmd")
    .replace(/[A-Za-z]+/g, "v")
    .replace(/\d+/g, "n")
    .replace(/\s+/g, "");

  return `${commandSkeleton || "plain"}:${skeleton}`;
};

const createRecords = (
  manifest: FormulaSourceManifest,
  source: FormulaSourceManifestEntry,
  candidate: FormulaCandidate,
  occurrenceIndex: number
): {
  readonly raw: RawFormulaRecord;
  readonly normalized: NormalizedFormulaRecord;
} => {
  const occurrence = padOccurrence(occurrenceIndex);
  const rawId = `raw-${source.id}-${occurrence}`;
  const normalizedExpression = collapseWhitespace(candidate.rawFormula);
  const commands = listCommands(normalizedExpression);

  const raw: RawFormulaRecord = {
    id: rawId,
    sourceKind: source.sourceKind,
    sourceName: source.sourceName,
    sourceUrl: source.sourceUrl,
    sourceLicense: source.sourceLicense,
    rawFormula: candidate.rawFormula,
    surroundingText: candidate.surroundingText,
    extractionMethod: candidate.extractionMethod,
    collectedAt: source.collectedAt ?? manifest.defaults.collectedAt,
    provenanceNotes:
      source.provenanceNotes ??
      `Extracted with ${source.adapterKind} from source '${source.id}'.`
  };

  const normalized: NormalizedFormulaRecord = {
    id: `norm-${source.id}-${occurrence}`,
    rawRecordId: rawId,
    expression: candidate.rawFormula,
    normalizedExpression,
    intendedValidity: "valid",
    domains:
      source.defaultDomains !== undefined && source.defaultDomains.length > 0
        ? [...source.defaultDomains]
        : ["general-note-taking"],
    commandFamilies: inferCommandFamilies(commands),
    structuralPatterns: inferStructuralPatterns(normalizedExpression, commands),
    completionTaskTypes: inferCompletionTaskTypes(
      normalizedExpression,
      commands
    ),
    complexity: inferComplexity(normalizedExpression, commands),
    structuralFamilyId: deriveStructuralFamilyId(
      normalizedExpression,
      commands
    ),
    split: manifest.defaults.split,
    normalizationNotes: ["single-line", "source-ingestion"]
  };

  return { raw, normalized };
};

export const ingestFormulaSourceManifest = (
  manifest: FormulaSourceManifest,
  validationOptions: DatasetValidationOptions = {}
): FormulaIngestionResult => {
  const validationPipeline = createDatasetValidationPipeline(validationOptions);
  const rawRecords: RawFormulaRecord[] = [];
  const normalizedRecords: NormalizedFormulaRecord[] = [];
  const validationResults: FormulaValidationResultRecord[] = [];

  for (const source of manifest.sources) {
    const adapter = getAdapter(source.adapterKind);
    const candidates = adapter.extract(source);

    candidates.forEach((candidate, index) => {
      const records = createRecords(manifest, source, candidate, index);
      rawRecords.push(records.raw);
      normalizedRecords.push(records.normalized);
      validationResults.push(validationPipeline.validate(records));
    });
  }

  return {
    manifestVersion: manifest.version,
    rawRecords,
    normalizedRecords,
    validationResults
  };
};
