import { describe, expect, it } from "vitest";

import {
  createMarkdownFormulaAdapter,
  ingestFormulaSourceManifest
} from "./dataset-ingestion.js";

describe("Phase 2D source ingestion", () => {
  it("extracts single-line formulas from markdown-like source content", () => {
    const adapter = createMarkdownFormulaAdapter();
    const candidates = adapter.extract({
      id: "source-fixture-markdown",
      sourceName: "Tiny public markdown fixture",
      sourceUrl: "https://example.test/formulas.md",
      sourceLicense: "CC-BY-4.0",
      sourceKind: "public-real-formulas",
      adapterKind: "markdown-latex",
      content:
        "Euler's identity: $e^{i\\pi}+1=0$.\n\nRoot form: $$\\sqrt{x}$$\n\nSkip multiline: $$a\n+b$$",
      collectedAt: "2026-09-06T00:00:00.000Z",
      defaultDomains: ["general-note-taking"]
    });

    expect(candidates.map((candidate) => candidate.rawFormula)).toEqual([
      "e^{i\\pi}+1=0",
      "\\sqrt{x}"
    ]);
    expect(candidates[0]?.surroundingText).toContain("Euler");
  });

  it("does not treat escaped markdown dollar signs as formula delimiters", () => {
    const adapter = createMarkdownFormulaAdapter();
    const candidates = adapter.extract({
      id: "source-escaped-dollar",
      sourceName: "Tiny public markdown fixture",
      sourceUrl: "https://example.test/escaped-dollar.md",
      sourceLicense: "CC-BY-4.0",
      sourceKind: "public-real-formulas",
      adapterKind: "markdown-latex",
      content: "Cost is \\$5 and formula is $x$.",
      collectedAt: "2026-09-06T00:00:00.000Z",
      defaultDomains: ["general-note-taking"]
    });

    expect(candidates.map((candidate) => candidate.rawFormula)).toEqual(["x"]);
  });

  it("turns source candidates into raw, normalized, and validation records", () => {
    const result = ingestFormulaSourceManifest(
      {
        version: "phase-2d-test/v1",
        defaults: {
          split: "evaluation-only",
          collectedAt: "2026-09-06T00:00:00.000Z"
        },
        sources: [
          {
            id: "source-fixture-markdown",
            sourceName: "Tiny public markdown fixture",
            sourceUrl: "https://example.test/formulas.md",
            sourceLicense: "CC-BY-4.0",
            sourceKind: "public-real-formulas",
            adapterKind: "markdown-latex",
            content: "Root form: $\\sqrt{x}$ and fraction: $\\frac{a}{b}$.",
            defaultDomains: ["algebra"]
          }
        ]
      },
      { validatedAt: "2026-09-06T00:00:00.000Z" }
    );

    expect(result.rawRecords).toHaveLength(2);
    expect(result.normalizedRecords).toHaveLength(2);
    expect(result.validationResults.map((record) => record.status)).toEqual([
      "accepted",
      "accepted"
    ]);
    expect(result.normalizedRecords[0]).toMatchObject({
      rawRecordId: "raw-source-fixture-markdown-001",
      normalizedExpression: "\\sqrt{x}",
      split: "evaluation-only",
      domains: ["algebra"]
    });
  });

  it("tags subscripted and superscripted formulas with the scripted-symbol structural pattern", () => {
    const result = ingestFormulaSourceManifest(
      {
        version: "phase-2d-test/v1",
        defaults: {
          split: "evaluation-only",
          collectedAt: "2026-09-06T00:00:00.000Z"
        },
        sources: [
          {
            id: "source-scripted",
            sourceName: "Tiny public markdown fixture",
            sourceUrl: "https://example.test/scripted.md",
            sourceLicense: "CC-BY-4.0",
            sourceKind: "public-real-formulas",
            adapterKind: "markdown-latex",
            content: "Indexed sequence: $x_1 + (a+b)^2$.",
            defaultDomains: ["algebra"]
          }
        ]
      },
      { validatedAt: "2026-09-06T00:00:00.000Z" }
    );

    expect(result.normalizedRecords[0]?.structuralPatterns).toContain(
      "scripted-symbol"
    );
  });

  it("keeps duplicate detection manifest-wide across source entries", () => {
    const result = ingestFormulaSourceManifest(
      {
        version: "phase-2d-test/v1",
        defaults: {
          split: "evaluation-only",
          collectedAt: "2026-09-06T00:00:00.000Z"
        },
        sources: [
          {
            id: "source-duplicate-a",
            sourceName: "Tiny public markdown fixture A",
            sourceUrl: "https://example.test/duplicate-a.md",
            sourceLicense: "CC-BY-4.0",
            sourceKind: "public-real-formulas",
            adapterKind: "markdown-latex",
            content: "First copy: $x+y$.",
            defaultDomains: ["algebra"]
          },
          {
            id: "source-duplicate-b",
            sourceName: "Tiny public markdown fixture B",
            sourceUrl: "https://example.test/duplicate-b.md",
            sourceLicense: "CC-BY-4.0",
            sourceKind: "public-real-formulas",
            adapterKind: "markdown-latex",
            content: "Second copy: $x+y$.",
            defaultDomains: ["algebra"]
          }
        ]
      },
      { validatedAt: "2026-09-06T00:00:00.000Z" }
    );

    expect(result.validationResults[0]?.status).toBe("accepted");
    expect(result.validationResults[1]).toMatchObject({
      status: "rejected",
      rejectionReasons: ["duplicate-exact", "duplicate-structural"]
    });
  });

  it("keeps private-looking source content out of accepted records", () => {
    const result = ingestFormulaSourceManifest(
      {
        version: "phase-2d-test/v1",
        defaults: {
          split: "evaluation-only",
          collectedAt: "2026-09-06T00:00:00.000Z"
        },
        sources: [
          {
            id: "source-private-signal",
            sourceName: "Tiny public markdown fixture",
            sourceUrl: "https://example.test/private-signal.md",
            sourceLicense: "CC-BY-4.0",
            sourceKind: "public-real-formulas",
            adapterKind: "markdown-latex",
            content: "Private salary note: $x+y$.",
            defaultDomains: ["general-note-taking"]
          }
        ]
      },
      { validatedAt: "2026-09-06T00:00:00.000Z" }
    );

    expect(result.validationResults[0]).toMatchObject({
      status: "rejected",
      rejectionReasons: ["personal-or-private-content"]
    });
  });
});
