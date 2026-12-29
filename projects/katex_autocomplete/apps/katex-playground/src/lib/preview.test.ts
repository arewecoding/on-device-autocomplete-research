import { describe, expect, it } from "vitest";

import { katexOptions, renderPreview } from "./preview";

const inline = { display: "inline", strictness: "default" } as const;

describe("katexOptions", () => {
  it("maps the toggles", () => {
    expect(katexOptions(inline)).toEqual({
      displayMode: false,
      strict: "ignore",
      maxExpand: 1000,
      trust: false,
      throwOnError: true,
      macros: {}
    });
    expect(
      katexOptions({ display: "display", strictness: "error" })
    ).toMatchObject({ displayMode: true, strict: "error" });
  });

  it("builds a fresh macros object per call", () => {
    const settings = {
      ...inline,
      macros: [{ name: "\\RR", expansion: "\\mathbb{R}" }]
    };

    expect(katexOptions(settings).macros).toEqual({ "\\RR": "\\mathbb{R}" });
    expect(katexOptions(settings).macros).not.toBe(
      katexOptions(settings).macros
    );
  });
});

describe("renderPreview", () => {
  it("renders inline and display", () => {
    expect(renderPreview("x^2", inline).html).not.toContain("katex-display");
    expect(
      renderPreview("x^2", { ...inline, display: "display" }).html
    ).toContain("katex-display");
  });

  it("follows strictness", () => {
    expect(renderPreview("é", inline).error).toBeUndefined();
    expect(
      renderPreview("é", { ...inline, strictness: "error" }).error
    ).toBeDefined();
  });

  it("uses macros and does not keep definitions between renders", () => {
    const macros = [{ name: "\\RR", expansion: "\\mathbb{R}" }];

    expect(renderPreview("\\RR", { ...inline, macros }).error).toBeUndefined();
    expect(renderPreview("\\gdef\\qq{1}\\qq", inline).error).toBeUndefined();
    expect(renderPreview("\\qq", inline).error).toBeDefined();
  });

  it("trusts no input and allows 1000 expansions", () => {
    expect(
      renderPreview("\\href{https://example.com}{x}", inline).html
    ).not.toContain("<a ");

    const repeat = (count: number) => `\\def\\a{}${"\\a".repeat(count)}`;

    expect(renderPreview(repeat(900), inline).error).toBeUndefined();
    expect(renderPreview(repeat(1100), inline).error).toBeDefined();
  });

  it("escapes an error message", () => {
    const preview = renderPreview("\\nope <b>&\"'", inline);

    expect(preview.error).toBeDefined();
    expect(preview.html.startsWith("<pre>")).toBe(true);
    expect(preview.html).not.toContain("<b>");
    expect(preview.html).toContain("&lt;b&gt;");
  });

  it("renders an astral character", () => {
    expect(renderPreview("\\text{\u{1d465}}", inline).html).toContain(
      "\u{1d465}"
    );
  });
});
