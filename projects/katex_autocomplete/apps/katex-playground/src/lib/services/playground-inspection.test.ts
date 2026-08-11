import { describe, expect, it } from "vitest";

import {
  parseMacroEditorValue,
  PLAYGROUND_PRESETS
} from "./playground-inspection";

describe("playground inspection helpers", () => {
  it("parses valid macro lines and ignores invalid rows", () => {
    expect(
      parseMacroEditorValue("\\RR=\\mathbb{R}\ninvalid\n\\NN = \\mathbb{N}")
    ).toEqual([
      {
        name: "\\RR",
        expansion: "\\mathbb{R}"
      },
      {
        name: "\\NN",
        expansion: "\\mathbb{N}"
      }
    ]);
  });

  it("keeps representative presets available", () => {
    expect(PLAYGROUND_PRESETS.map((preset) => preset.source)).toEqual(
      expect.arrayContaining(["\\sq", "\\e", "\\frac{", "x_", "\\mathb"])
    );
  });
});
