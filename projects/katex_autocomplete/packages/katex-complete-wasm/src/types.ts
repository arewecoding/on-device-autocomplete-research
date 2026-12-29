/**
 * The requests, responses and options of the engine.
 *
 * The types mirror the Rust ones by hand, with the names and documentation of
 * the Tauri plugin's guest bindings. Three checks keep them in step:
 * golden/golden.ts (real responses), the plugin's tests/golden/wasm-types.ts
 * (equality with its types) and drift.test.ts (the Rust enum variants). This
 * file imports nothing, so that those checks need no built `.wasm`.
 *
 * Positions count UTF-16 code units, as the indices of a JavaScript string do,
 * unless a request says `encoding: "utf8"`.
 *
 * @module
 */

/** A range of positions, counted in the request's encoding. */
export interface Span {
  start: number;
  end: number;
}

/** The values of {@link PositionEncoding}. */
export const POSITION_ENCODINGS = ["utf8", "utf16"] as const;

/** How positions are counted. A JavaScript string is "utf16". */
export type PositionEncoding = (typeof POSITION_ENCODINGS)[number];

/** The values of {@link MathMode}. */
export const MATH_MODES = ["inline", "display"] as const;

/** Inline or display math. */
export type MathMode = (typeof MATH_MODES)[number];

/** The values of {@link TriggerKind}. */
export const TRIGGER_KINDS = ["automatic", "invoked"] as const;

/** Why completion was asked for. */
export type TriggerKind = (typeof TRIGGER_KINDS)[number];

/** The values of {@link Strictness}. */
export const STRICTNESS_LEVELS = ["default", "error"] as const;

/** KaTeX's default `strict`, or `strict: "error"`. */
export type Strictness = (typeof STRICTNESS_LEVELS)[number];

/** The values of {@link Definitions}. */
export const DEFINITIONS_POLICIES = ["allow", "refuse"] as const;

/** Whether commands that define, such as `\def`, are accepted. */
export type Definitions = (typeof DEFINITIONS_POLICIES)[number];

/** A macro that the app defines, such as `\RR` as `\mathbb{R}`. */
export interface Macro {
  /** One control sequence, including the backslash. */
  name: string;
  /** The replacement text, with `#1` to `#9` for the arguments. */
  expansion: string;
  /** Counted from the text if left out. */
  parameters?: number;
}

/**
 * What an engine is built with. An unknown top-level field is refused; one
 * inside a macro is ignored.
 */
export interface EngineOptions {
  /** The default is "default". */
  strictness?: Strictness;
  /** The default is "allow". */
  definitions?: Definitions;
  /** The macros of every request. They are compiled once. */
  macros?: Macro[];
}

/** The request of `complete`. An unknown top-level field is refused. */
export interface CompleteRequest {
  source: string;
  /** Empty is the cursor. */
  selection: Span;
  /** The default is "utf16". */
  encoding?: PositionEncoding;
  /** The default is "inline". */
  mode?: MathMode;
  /** The default is "automatic". */
  trigger?: TriggerKind;
  /** The default is 5; more than 50 counts as 50. */
  maxCandidates?: number;
  /** Added to the engine's macros; the same name wins. */
  macros?: Macro[];
}

/** The request of `analyze`. An unknown top-level field is refused. */
export interface AnalyzeRequest {
  source: string;
  cursor: number;
  /** The default is "utf16". */
  encoding?: PositionEncoding;
  /** The default is "inline". */
  mode?: MathMode;
  /** Added to the engine's macros; the same name wins. */
  macros?: Macro[];
}

/** The request of `check`. An unknown top-level field is refused. */
export interface CheckRequest {
  source: string;
  /** The default is "utf16". */
  encoding?: PositionEncoding;
  /** The default is "inline". */
  mode?: MathMode;
  /** Added to the engine's macros; the same name wins. */
  macros?: Macro[];
}

/** The values of {@link CandidateKind}. */
export const CANDIDATE_KINDS = [
  "command",
  "snippet",
  "environment",
  "delimiter",
  "closer",
  "script",
  "wrap",
  "macro",
  "formula",
] as const;

/** What a {@link Candidate} is. */
export type CandidateKind = (typeof CANDIDATE_KINDS)[number];

/** The values of {@link CandidateSource}. */
export const CANDIDATE_SOURCES = [
  "catalog",
  "hostMacro",
  "structure",
  "memory",
  "model",
  "other",
] as const;

/** Where a {@link Candidate} comes from. */
export type CandidateSource = (typeof CANDIDATE_SOURCES)[number];

/** A replacement of a range of the source. */
export interface TextEdit {
  range: Span;
  newText: string;
}

/** A place in a new text to fill in. */
export interface TabStop {
  /** The order of the visit, from 1. */
  index: number;
  /** Inside the new text; empty, or a filler to type over. */
  range: Span;
}

/** One completion that the grammar accepts. */
export interface Candidate {
  label: string;
  /** What the replaced text matches against. */
  filterText: string;
  kind: CandidateKind;
  source: CandidateSource;
  edit: TextEdit;
  tabStops: TabStop[];
  /** From 0 to 1; higher is better. */
  score: number;
  detail: string;
  /** The provider's own payload. */
  data: string | null;
}

/** The response of `complete`. */
export interface CompletionResponse {
  /** Best first. */
  candidates: Candidate[];
  /** Closes the innermost open construct. */
  close: Candidate | null;
  /** The range that built-in candidates replace. */
  replace: Span;
  /** Whether Enter may accept the first candidate. */
  preselect: boolean;
  /** Whether more candidates matched than were returned. */
  isIncomplete: boolean;
}

/** The values of {@link ErrorKind}. */
export const ERROR_KINDS = [
  "unknownCommand",
  "wrongMode",
  "displayOnly",
  "blockedByStrict",
  "notAllowedAsArgument",
  "missingArgument",
  "unmatchedCloser",
  "doubleSuperscript",
  "doubleSubscript",
  "limitsWithoutOperator",
  "doubleInfix",
  "invalidDelimiter",
  "middleWithoutLeft",
  "unknownEnvironment",
  "environmentMismatch",
  "ampersandOutsideAlignment",
  "tooManyColumns",
  "misplacedHline",
  "multipleTag",
  "invalidSize",
  "invalidColor",
  "invalidNumber",
  "invalidCharacter",
  "unterminatedVerb",
  "unterminatedComment",
  "expansionLimit",
  "alreadyDefined",
  "notDefined",
  "unreachableClose",
  "tooDeep",
  "unclosed",
  "definitionRefused",
] as const;

/** Why a token cannot follow. */
export type ErrorKind = (typeof ERROR_KINDS)[number];

/** One thing that is wrong with the source. */
export interface Diagnostic {
  /** The token at fault. */
  span: Span;
  kind: ErrorKind;
  /** Where the unfinished construct begins; set only by `check`. */
  opener: Span | null;
}

/** The values of {@link Mode}. */
export const MODES = ["math", "text"] as const;

/** Whether tokens are read as math or as text. */
export type Mode = (typeof MODES)[number];

/** An unfinished construct around the cursor. */
export interface OpenConstruct {
  /** The command or environment name, if the construct has one. */
  command: string | null;
  /** The index of the argument being read. */
  argument: number | null;
  /** The row of an environment, from zero. */
  row: number | null;
  /** The column of an environment, from zero. */
  column: number | null;
}

/** One part of a {@link Closers} suffix. */
export interface CloserPiece {
  text: string;
}

/** Text that completes the input up to the cursor. */
export interface Closers {
  /** The text to append. */
  suffix: string;
  /** Whether the input with the suffix is complete. */
  complete: boolean;
  /** A partial word that the suffix replaces. */
  replacePartial: Span | null;
  steps: CloserPiece[];
}

/** The response of `analyze`. */
export interface AnalysisReport {
  diagnostics: Diagnostic[];
  /** A command that ends at the cursor and may still grow. */
  partial: Span | null;
  /** The mode the next token is read in. */
  mode: Mode;
  /** Innermost first. */
  open: OpenConstruct[];
  closers: Closers;
}

/** The response of `check`. */
export interface CheckResult {
  /** Empty means that KaTeX is expected to render the source. */
  diagnostics: Diagnostic[];
}

/**
 * The `code` of a `KatexError`. The engine itself refuses with "invalidMacro"
 * or "invalidRequest"; the others come from the JavaScript wrapper.
 */
export type KatexErrorCode =
  | "invalidMacro"
  | "invalidRequest"
  | "notInitialized"
  | "disposed"
  | "crashed";
