import { describe, expect, it } from "vitest";

import { parseMacroEditorValue, PLAYGROUND_PRESETS } from "./presets";

describe("parseMacroEditorValue", () => {
  it("parses macro lines and ignores the other rows", () => {
    expect(
      parseMacroEditorValue("\\RR=\\mathbb{R}\ninvalid\n\\NN = \\mathbb{N}\n\\x=")
    ).toEqual([
      { name: "\\RR", expansion: "\\mathbb{R}" },
      { name: "\\NN", expansion: "\\mathbb{N}" }
    ]);
  });
});

describe("PLAYGROUND_PRESETS", () => {
  it("keeps representative presets, with carets inside their sources", () => {
    expect(PLAYGROUND_PRESETS.map((preset) => preset.source)).toEqual(
      expect.arrayContaining(["\\sq", "\\frac{", "x_", "\\left(", "\\begin{"])
    );

    for (const preset of PLAYGROUND_PRESETS) {
      expect(preset.cursor ?? 0).toBeLessThanOrEqual(preset.source.length);
    }
  });

  it("puts the carets where the descriptions say", () => {
    const before = (id: string): string => {
      const preset = PLAYGROUND_PRESETS.find((entry) => entry.id === id);

      return preset?.source.slice(0, preset.cursor) ?? "";
    };

    // In the second cell of the second row, and at the end of the word.
    expect(before("matrix").endsWith("c & ")).toBe(true);
    expect(before("aligned").endsWith("\\al")).toBe(true);
  });
});
