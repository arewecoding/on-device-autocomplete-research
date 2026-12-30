/**
 * Guest bindings of tauri-plugin-katex-complete. The app needs the permission
 * "katex-complete:default" in a capability.
 *
 * The types mirror the Rust ones by hand; tests/golden/golden.ts checks them
 * against real responses.
 *
 * @module
 */
import { invoke } from "@tauri-apps/api/core";

/** A range of positions, counted in the request's encoding. */
export interface Span {
  start: number;
  end: number;
}

/** How positions are counted. A JavaScript string is "utf16". */
export type PositionEncoding = "utf8" | "utf16";

/** Inline or display math. */
export type MathMode = "inline" | "display";

/** Why completion was asked for. */
export type TriggerKind = "automatic" | "invoked";

/** A macro that the app defines, such as `\RR` as `\mathbb{R}`. */
export interface Macro {
  /** One control sequence, including the backslash. */
  name: string;
  /** The replacement text, with `#1` to `#9` for the arguments. */
  expansion: string;
  /** Counted from the text if left out. */
  parameters?: number;
}

/** The request of {@link complete}. An unknown top-level field is refused. */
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
  /** Added to the app's macros; the same name wins. */
  macros?: Macro[];
}

/** The request of {@link analyze}. An unknown top-level field is refused. */
export interface AnalyzeRequest {
  source: string;
  cursor: number;
  /** The default is "utf16". */
  encoding?: PositionEncoding;
  /** The default is "inline". */
  mode?: MathMode;
  /** Added to the app's macros; the same name wins. */
  macros?: Macro[];
}

/** The request of {@link check}. An unknown top-level field is refused. */
export interface CheckRequest {
  source: string;
  /** The default is "utf16". */
  encoding?: PositionEncoding;
  /** The default is "inline". */
  mode?: MathMode;
  /** Added to the app's macros; the same name wins. */
  macros?: Macro[];
}

/** What a {@link Candidate} is. */
export type CandidateKind =
  | "command"
  | "snippet"
  | "environment"
  | "delimiter"
  | "closer"
  | "script"
  | "wrap"
  | "macro"
  | "formula";

/** Where a {@link Candidate} comes from. */
export type CandidateSource =
  "catalog" | "hostMacro" | "structure" | "memory" | "model" | "other";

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

/** The response of {@link complete}. */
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

/** Why a token cannot follow. */
export type ErrorKind =
  | "unknownCommand"
  | "wrongMode"
  | "displayOnly"
  | "blockedByStrict"
  | "notAllowedAsArgument"
  | "missingArgument"
  | "unmatchedCloser"
  | "doubleSuperscript"
  | "doubleSubscript"
  | "limitsWithoutOperator"
  | "doubleInfix"
  | "invalidDelimiter"
  | "middleWithoutLeft"
  | "unknownEnvironment"
  | "environmentMismatch"
  | "ampersandOutsideAlignment"
  | "tooManyColumns"
  | "misplacedHline"
  | "multipleTag"
  | "invalidSize"
  | "invalidColor"
  | "invalidNumber"
  | "invalidCharacter"
  | "unterminatedVerb"
  | "unterminatedComment"
  | "expansionLimit"
  | "alreadyDefined"
  | "notDefined"
  | "unreachableClose"
  | "tooDeep"
  | "unclosed"
  | "definitionRefused";

/** One thing that is wrong with the source. */
export interface Diagnostic {
  /** The token at fault. */
  span: Span;
  kind: ErrorKind;
  /** Where the unfinished construct begins; set only by {@link check}. */
  opener: Span | null;
}

/** Whether tokens are read as math or as text. */
export type Mode = "math" | "text";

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

/** The response of {@link analyze}. */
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

/** The response of {@link check}. */
export interface CheckResult {
  /** Empty means that KaTeX is expected to render the source. */
  diagnostics: Diagnostic[];
}

/**
 * The error of a command of the plugin. A rejection can also be a plain
 * string: Tauri's own, as for an unknown field or a missing permission.
 */
export interface KatexError {
  code: "invalidMacro";
  message: string;
}

/** The candidates at the cursor or selection. */
export function complete(
  request: CompleteRequest,
): Promise<CompletionResponse> {
  return invoke<CompletionResponse>("plugin:katex-complete|complete", { request });
}

/** What is open and wrong at the cursor, and how to close it. */
export function analyze(request: AnalyzeRequest): Promise<AnalysisReport> {
  return invoke<AnalysisReport>("plugin:katex-complete|analyze", { request });
}

/** Everything that is wrong with a whole formula. */
export function check(request: CheckRequest): Promise<CheckResult> {
  return invoke<CheckResult>("plugin:katex-complete|check", { request });
}
