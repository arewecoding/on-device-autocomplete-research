/**
 * The presets of the preset list, and the macro box's line format.
 *
 * @module
 */
import type { Macro, MathMode } from "@arewecoding/katex-complete-wasm";

export interface PlaygroundPreset {
  readonly id: string;
  readonly label: string;
  readonly description: string;
  readonly source: string;
  /** The caret; the end of the source if left out. */
  readonly cursor?: number;
  /** Also switches Inline/Display. */
  readonly mode?: MathMode;
}

export const PLAYGROUND_PRESETS: readonly PlaygroundPreset[] = [
  {
    id: "sqrt",
    label: "\\sq",
    description: "Prefix completion for square root.",
    source: "\\sq"
  },
  {
    id: "greek",
    label: "\\e",
    description: "Ambiguous short prefix for Greek and operator commands.",
    source: "\\e"
  },
  {
    id: "fraction",
    label: "\\frac{",
    description: "Unfinished input, with a closer.",
    source: "\\frac{"
  },
  {
    id: "script",
    label: "x_",
    description: "Script placeholder completion.",
    source: "x_"
  },
  {
    id: "style",
    label: "\\mathb",
    description: "Styling command prefix completion.",
    source: "\\mathb"
  },
  {
    id: "left",
    label: "\\left(",
    description: "A delimiter pair to close with Ctrl+Enter.",
    source: "\\left("
  },
  {
    id: "begin",
    label: "\\begin{",
    description: "Environment names.",
    source: "\\begin{"
  },
  {
    id: "matrix",
    label: "matrix",
    description: "Rows and columns, caret in the last cell.",
    source: "\\begin{pmatrix} a & b \\\\ c &  \\end{pmatrix}",
    cursor: 29
  },
  {
    id: "aligned",
    label: "aligned",
    description: "Display math with alignment.",
    source: "\\begin{aligned} a &= b \\\\ c &= \\al \\end{aligned}",
    cursor: 34,
    mode: "display"
  },
  {
    id: "astral",
    label: "\\text{𝑥}",
    description: "An astral character before the caret.",
    source: "\\text{𝑥}\\al"
  }
];

export const DEFAULT_MAX_CANDIDATES = 8;
export const MAX_MAX_CANDIDATES = 50;

const parseLine = (line: string): Macro | null => {
  const separator = line.indexOf("=");
  const name = line.slice(0, separator).trim();
  const expansion = line.slice(separator + 1).trim();

  return separator > 0 && name.startsWith("\\") && expansion.length > 0
    ? { name, expansion }
    : null;
};

/** One `\name=expansion` per line; other lines are ignored. */
export const parseMacroEditorValue = (value: string): Macro[] =>
  value
    .split(/\r?\n/u)
    .map(parseLine)
    .filter((macro): macro is Macro => macro !== null);
