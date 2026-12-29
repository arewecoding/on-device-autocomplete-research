import { describe, expect, it } from "vitest";

import { createCompletionService } from "./completion-service";

describe("createCompletionService", () => {
  it("propagates macros into preview rendering", async () => {
    const service = createCompletionService();

    const result = await service.inspect({
      text: "\\RR",
      cursor: 3,
      macros: [
        {
          name: "\\RR",
          expansion: "\\mathbb{R}"
        }
      ]
    });

    expect(result.preview.error).toBeUndefined();
    expect(result.preview.html).toContain("katex");
  });

  it("returns single-line lsp diagnostics for multi-line input", async () => {
    const service = createCompletionService();

    const result = await service.inspect({
      text: "\\frac{\n",
      cursor: 6
    });

    expect(
      result.lsp.diagnostics.some((diagnostic) =>
        diagnostic.message.includes("exactly one physical line")
      )
    ).toBe(true);
  });

  it("escapes HTML in preview error output to prevent XSS", async () => {
    const service = createCompletionService();

    const result = await service.inspect({
      text: "\\frac{<script>alert(1)</script>",
      cursor: 5
    });

    expect(result.preview.error).toBeDefined();
    expect(result.preview.html).not.toContain("<script>");
    expect(result.preview.html).toContain("&lt;");
  });
});
