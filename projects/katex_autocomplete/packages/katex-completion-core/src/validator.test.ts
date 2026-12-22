import { describe, expect, it } from "vitest";

import { validateFormula } from "./validator.js";

describe("validateFormula", () => {
  it("accepts valid single-line KaTeX under the pinned policy", () => {
    expect(validateFormula("\\frac{x}{y}").valid).toBe(true);
  });

  it("rejects formulas that contain physical newlines", () => {
    const result = validateFormula("\\frac{x}{y}\n+1");

    expect(result.valid).toBe(false);
    expect(result.diagnostics[0]?.code).toBe("source-newline");
  });

  it("rejects blocked trust-requiring commands", () => {
    const result = validateFormula("\\href{https://example.com}{x}");

    expect(result.valid).toBe(false);
    expect(result.diagnostics[0]?.code).toBe("blocked-command");
  });

  it("does not misclassify macros with a blocked command prefix as blocked-command", () => {
    const result = validateFormula("\\hrefx", {
      macros: [
        {
          name: "\\hrefx",
          expansion: "x"
        }
      ]
    });

    expect(result.valid).toBe(true);
  });

  it("rejects parse-invalid formulas", () => {
    const result = validateFormula("\\frac{");

    expect(result.valid).toBe(false);
    expect(result.diagnostics[0]?.code).toBe("katex-parse-error");
  });
});
