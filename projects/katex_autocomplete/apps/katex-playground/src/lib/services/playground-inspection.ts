import type {
  FormulaScope,
  HostMacro
} from "@arewecoding/katex-completion-core";

export type PlaygroundPreset = {
  readonly id: string;
  readonly label: string;
  readonly description: string;
  readonly source: string;
  readonly selectionStart?: number;
  readonly selectionEnd?: number;
};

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
    description: "Invalid input that should surface diagnostics.",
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
  }
];

export const DEFAULT_SCOPE_KIND: FormulaScope["kind"] = "document";
export const DEFAULT_SCOPE_ID = "playground";
export const DEFAULT_MAX_CANDIDATES = 8;

type ParsedMacroLine = {
  readonly name: string;
  readonly expansion: string;
};

const normalizeMacroLine = (line: string): ParsedMacroLine | null => {
  const trimmed = line.trim();

  if (trimmed.length === 0) {
    return null;
  }

  const separatorIndex = trimmed.indexOf("=");
  if (separatorIndex <= 0 || separatorIndex === trimmed.length - 1) {
    return null;
  }

  const name = trimmed.slice(0, separatorIndex).trim();
  const expansion = trimmed.slice(separatorIndex + 1).trim();

  if (!name.startsWith("\\") || expansion.length === 0) {
    return null;
  }

  return {
    name,
    expansion
  };
};

export const parseMacroEditorValue = (value: string): readonly HostMacro[] =>
  value
    .split(/\r?\n/u)
    .map(normalizeMacroLine)
    .filter((line): line is ParsedMacroLine => line !== null)
    .map((line) => ({
      name: line.name,
      expansion: line.expansion
    }));
