import { describe, expect, it } from "vitest";

import { createCompletionEngine } from "./engine.js";
import { CONTRACT_FIXTURES } from "./fixtures.js";

const engine = createCompletionEngine();

describe("deterministic completion engine", () => {
  it("completes a command prefix with a valid deterministic candidate", async () => {
    const fixture = CONTRACT_FIXTURES.find((entry) => entry.id === "command-prefix");
    expect(fixture).toBeDefined();

    const response = await engine.complete(fixture!.request);

    expect(response.candidates[0]?.textEdit.newText).toBe("\\sqrt{}");
    expect(response.candidates[0]?.kind).toBe("snippet");
  });

  it("emits a structural snippet for fraction commands", async () => {
    const fixture = CONTRACT_FIXTURES.find((entry) => entry.id === "structural-snippet");
    expect(fixture).toBeDefined();

    const response = await engine.complete(fixture!.request);

    expect(response.candidates.some((candidate) => candidate.textEdit.newText === "\\frac{}{}")).toBe(true);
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
});
