import { describe, expect, it } from "vitest";

import { createCompletionEngine } from "./engine.js";
import { CONTRACT_FIXTURES } from "./fixtures.js";
import { InMemoryFormulaRetriever, InMemoryFormulaStore } from "./memory.js";

const engine = createCompletionEngine();

describe("deterministic completion engine", () => {
  it("completes a command prefix with a valid deterministic candidate", async () => {
    const fixture = CONTRACT_FIXTURES.find((entry) => entry.id === "command-prefix");
    expect(fixture).toBeDefined();

    const response = await engine.complete(fixture!.request);

    expect(response.candidates[0]?.textEdit.newText).toBe("\\sqrt{}");
    expect(response.candidates[0]?.textEdit.range).toEqual({
      start: 0,
      end: 3
    });
    expect(response.candidates[0]?.kind).toBe("snippet");
  });

  it("replaces the leading backslash when completing at a zero-width cursor", async () => {
    const response = await engine.complete({
      requestId: "req-cursor-sqrt",
      documentVersion: 1,
      source: "\\sq",
      selection: {
        start: 3,
        end: 3
      },
      scope: {
        kind: "document",
        scopeId: "note-1"
      }
    });

    expect(response.candidates[0]?.textEdit).toEqual({
      range: {
        start: 0,
        end: 3
      },
      newText: "\\sqrt{}"
    });
  });

  const completeAtEnd = (source: string, maxCandidates?: number) =>
    engine.complete({
      requestId: `req-${source}`,
      documentVersion: 1,
      source,
      selection: { start: source.length, end: source.length },
      scope: { kind: "document", scopeId: "note-1" },
      ...(maxCandidates === undefined ? {} : { maxCandidates })
    });

  it("suggests KaTeX commands from the generated catalog, such as \\dfrac", async () => {
    const response = await completeAtEnd("\\df");

    expect(response.candidates[0]?.textEdit.newText).toBe("\\dfrac{}{}");
    expect(response.candidates[0]?.snippet?.tabStops).toEqual([7, 9]);
  });

  it("ranks curated commands above generated ones for the same prefix", async () => {
    const response = await completeAtEnd("\\s");

    expect(response.candidates.map((candidate) => candidate.textEdit.newText)).toEqual([
      "\\sqrt{}",
      "\\sum_{}^{}",
      "\\sin",
      "\\sigma",
      "\\Sigma"
    ]);
    expect(response.candidates.every((c) => c.scoreEvidence.coreTier === 1)).toBe(true);
  });

  it("ranks a command typed out in full above longer commands sharing its prefix", async () => {
    const response = await completeAtEnd("x \\in \\R");

    expect(response.candidates[0]?.textEdit.newText).toBe("\\R");
    expect((await completeAtEnd("\\le")).candidates[0]?.textEdit.newText).toBe("\\le");
  });

  it("keeps valid lower-ranked candidates when higher-ranked ones fail validation", async () => {
    // Inside \text{} the top-ranked math commands are invalid; the engine
    // must keep looking instead of returning an empty list.
    const response = await completeAtEnd("\\text{\\a", 2);

    expect(response.candidates.map((candidate) => candidate.textEdit.newText)).toEqual([
      "\\aa",
      "\\AA"
    ]);
  });

  it("emits a structural snippet for fraction commands with insertText-relative tabStops", async () => {
    const fixture = CONTRACT_FIXTURES.find((entry) => entry.id === "structural-snippet");
    expect(fixture).toBeDefined();

    const response = await engine.complete(fixture!.request);
    const fracCandidate = response.candidates.find(
      (candidate) => candidate.textEdit.newText === "\\frac{}{}"
    );

    expect(fracCandidate).toBeDefined();
    expect(fracCandidate?.snippet?.tabStops).toEqual([6, 8]);
  });

  it("wraps explicit selections with a deterministic safe candidate", async () => {
    const fixture = CONTRACT_FIXTURES.find((entry) => entry.id === "selection-replacement");
    expect(fixture).toBeDefined();

    const response = await engine.complete(fixture!.request);

    expect(response.candidates[0]?.textEdit.newText).toBe("(x+y)");
  });

  it("abstains on unsupported unknown commands", async () => {
    const fixture = CONTRACT_FIXTURES.find((entry) => entry.id === "abstention");
    expect(fixture).toBeDefined();

    const response = await engine.complete(fixture!.request);

    expect(response.candidates).toHaveLength(0);
  });

  it("validates emitted candidates against the full hypothetical formula", async () => {
    const response = await engine.complete({
      requestId: "req-cos",
      documentVersion: 1,
      source: "\\sin + \\sq",
      selection: {
        start: 8,
        end: 10
      },
      scope: {
        kind: "document",
        scopeId: "note-1"
      }
    });

    expect(response.candidates[0]?.textEdit.newText).toBe("\\sqrt{}");
  });

  it("creates pending-script snippets when the analyzer reports a missing script argument", async () => {
    const response = await engine.complete({
      requestId: "req-script",
      documentVersion: 1,
      source: "a_",
      selection: {
        start: 2,
        end: 2
      },
      scope: {
        kind: "document",
        scopeId: "note-1"
      }
    });

    expect(response.candidates[0]?.textEdit.newText).toBe("_{}");
  });

  it("returns multiple prefix matches for short ambiguous commands like \\e", async () => {
    const response = await engine.complete({
      requestId: "req-e-prefix",
      documentVersion: 1,
      source: "\\e",
      selection: {
        start: 2,
        end: 2
      },
      scope: {
        kind: "document",
        scopeId: "note-1"
      },
      maxCandidates: 8
    });

    const emitted = response.candidates.map((candidate) => candidate.textEdit.newText);

    expect(emitted.length).toBeGreaterThan(1);
    expect(emitted).toContain("\\epsilon");
    expect(emitted).toContain("\\eta");
  });

  it("completes commands inside unclosed outer braces using hypothetical closure", async () => {
    const response = await engine.complete({
      requestId: "req-open-group",
      documentVersion: 1,
      source: "\\frac{\\sq",
      selection: {
        start: 9,
        end: 9
      },
      scope: {
        kind: "document",
        scopeId: "note-1"
      }
    });

    expect(response.candidates[0]?.textEdit).toEqual({
      range: {
        start: 6,
        end: 9
      },
      newText: "\\sqrt{}"
    });
  });

  it("surfaces validated memory-backed candidates when a retriever is configured", async () => {
    const store = new InMemoryFormulaStore();
    await store.upsert({
      id: "mem-loss",
      kind: "symbol",
      scope: {
        kind: "document",
        scopeId: "note-1"
      },
      source: "\\mathcal{L}_{total}",
      label: "\\mathcal{L}_{total}",
      usageCount: 5,
      createdAt: "2026-09-06T00:00:00.000Z",
      updatedAt: "2026-09-06T00:00:00.000Z"
    });
    const retriever = new InMemoryFormulaRetriever(store);
    await retriever.rebuild(store.values());

    const memoryEngine = createCompletionEngine({ retriever });
    const response = await memoryEngine.complete({
      requestId: "req-memory",
      documentVersion: 1,
      source: "\\mathcal",
      selection: {
        start: 8,
        end: 8
      },
      scope: {
        kind: "document",
        scopeId: "note-1"
      }
    });

    expect(
      response.candidates.some(
        (candidate) =>
          candidate.source === "memory" &&
          candidate.textEdit.newText === "\\mathcal{L}_{total}"
      )
    ).toBe(true);
  });

  it("normalizes replacement range to include leading backslash for non-empty selection", async () => {
    const response = await engine.complete({
      requestId: "req-selection-sq",
      documentVersion: 1,
      source: "\\sq",
      selection: {
        start: 1,
        end: 3
      },
      scope: {
        kind: "document",
        scopeId: "note-1"
      }
    });

    const sqrtCandidate = response.candidates.find(
      (candidate) => candidate.textEdit.newText === "\\sqrt{}"
    );
    expect(sqrtCandidate).toBeDefined();
    expect(sqrtCandidate?.textEdit.range).toEqual({
      start: 0,
      end: 3
    });
  });

  it("does not treat double backslash row-break or escaped backslash as an active command prefix", async () => {
    const response = await engine.complete({
      requestId: "req-row-break-no-prefix",
      documentVersion: 1,
      source: "\\\\sq",
      selection: {
        start: 4,
        end: 4
      },
      scope: {
        kind: "document",
        scopeId: "note-1"
      }
    });

    const sqrtCandidate = response.candidates.find(
      (candidate) => candidate.textEdit.newText === "\\sqrt{}"
    );
    expect(sqrtCandidate).toBeUndefined();
  });

  it("does not treat row-break \\\\b in a matrix as active command prefix \\beta", async () => {
    const response = await engine.complete({
      requestId: "req-matrix-row-break-b",
      documentVersion: 1,
      source: "\\begin{matrix} a \\\\b",
      selection: {
        start: 20,
        end: 20
      },
      scope: {
        kind: "document",
        scopeId: "note-1"
      }
    });

    const betaCandidate = response.candidates.find(
      (candidate) => candidate.textEdit.newText === "\\beta"
    );
    expect(betaCandidate).toBeUndefined();
  });

  it("preserves row break when completing an odd backslash command prefix like \\\\\\sq", async () => {
    const response = await engine.complete({
      requestId: "req-row-break-odd-sqrt",
      documentVersion: 1,
      source: "\\\\\\sq",
      selection: {
        start: 5,
        end: 5
      },
      scope: {
        kind: "document",
        scopeId: "note-1"
      }
    });

    const sqrtCandidate = response.candidates.find(
      (candidate) => candidate.textEdit.newText === "\\sqrt{}"
    );
    expect(sqrtCandidate).toBeDefined();
    expect(sqrtCandidate?.textEdit.range).toEqual({
      start: 2,
      end: 5
    });
  });

  it("completes inside nested multi-argument commands like \\frac{\\sqrt{\\al", async () => {
    const response = await engine.complete({
      requestId: "req-nested-frac-sqrt-alpha",
      documentVersion: 1,
      source: "\\frac{\\sqrt{\\al",
      selection: {
        start: 15,
        end: 15
      },
      scope: {
        kind: "document",
        scopeId: "note-1"
      }
    });

    const alphaCandidate = response.candidates.find(
      (candidate) => candidate.textEdit.newText === "\\alpha"
    );
    expect(alphaCandidate).toBeDefined();
    expect(alphaCandidate?.textEdit.range).toEqual({
      start: 12,
      end: 15
    });
  });

  it("completes inside unclosed environments with strict LIFO hypothetical closures", async () => {
    const response = await engine.complete({
      requestId: "req-unclosed-matrix",
      documentVersion: 1,
      source: "{ \\begin{matrix} a & \\al",
      selection: {
        start: 24,
        end: 24
      },
      scope: {
        kind: "document",
        scopeId: "note-1"
      }
    });

    const alphaCandidate = response.candidates.find(
      (candidate) => candidate.textEdit.newText === "\\alpha"
    );
    expect(alphaCandidate).toBeDefined();
    expect(alphaCandidate?.textEdit.range).toEqual({
      start: 21,
      end: 24
    });
  });

  it("completes inside nested command argument contexts with correctly scoped closures", async () => {
    const response = await engine.complete({
      requestId: "req-nested-commands",
      documentVersion: 1,
      source: "\\sqrt{\\frac{\\al",
      selection: {
        start: 15,
        end: 15
      },
      scope: {
        kind: "document",
        scopeId: "note-1"
      }
    });

    const alphaCandidate = response.candidates.find(
      (candidate) => candidate.textEdit.newText === "\\alpha"
    );
    expect(alphaCandidate).toBeDefined();
    expect(alphaCandidate?.textEdit.range).toEqual({
      start: 12,
      end: 15
    });
  });

  it("abstains on memory candidates when retriever returns hits without prefix evidence", async () => {
    const mockRetriever = {
      async search() {
        return [
          {
            record: {
              id: "mem-unrelated",
              kind: "symbol" as const,
              scope: {
                kind: "document" as const,
                scopeId: "note-1"
              },
              source: "\\alpha",
              label: "\\alpha",
              createdAt: "2026-09-06T00:00:00.000Z",
              updatedAt: "2026-09-06T00:00:00.000Z"
            },
            score: 0.8,
            evidence: {
              prefix: 0,
              lexical: 0.9,
              structural: 0.8
            }
          }
        ];
      }
    };

    const memoryEngine = createCompletionEngine({ retriever: mockRetriever });
    const response = await memoryEngine.complete({
      requestId: "req-memory-abstain",
      documentVersion: 1,
      source: "\\unknowncommand",
      selection: {
        start: 15,
        end: 15
      },
      scope: {
        kind: "document",
        scopeId: "note-1"
      }
    });

    expect(response.candidates).toHaveLength(0);
  });
});
