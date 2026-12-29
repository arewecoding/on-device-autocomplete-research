import { describe, expect, it } from "vitest";

import { createCompletionEngine } from "./engine.js";
import {
  evaluateCompletionFixtures,
  evaluateRetrievalFixtures
} from "./eval.js";
import { InMemoryFormulaRetriever, InMemoryFormulaStore } from "./memory.js";

const engine = createCompletionEngine();

describe("evaluation helpers", () => {
  it("computes completion metrics from frozen-like fixtures", async () => {
    const metrics = await evaluateCompletionFixtures(engine, [
      {
        id: "fixture-1",
        title: "sqrt",
        request: {
          requestId: "fixture-1",
          documentVersion: 1,
          source: "\\sq",
          selection: { start: 1, end: 3 },
          scope: { kind: "document", scopeId: "note-1" }
        },
        expectedTopK: ["\\sqrt{}"],
        expectedFirst: "\\sqrt{}"
      },
      {
        id: "fixture-2",
        title: "abstain",
        request: {
          requestId: "fixture-2",
          documentVersion: 1,
          source: "\\unknowncommand",
          selection: { start: 1, end: 15 },
          scope: { kind: "document", scopeId: "note-1" }
        },
        expectedTopK: [],
        expectedFirst: null
      }
    ]);

    expect(metrics.sampleSize).toBe(2);
    expect(metrics.coverage).toBe(0.5);
    expect(metrics.abstentionRate).toBe(0.5);
    expect(metrics.validRate).toBe(1);
    expect(metrics.mrr).toBe(0.5);
    expect(metrics.recallAt1).toBe(0.5);
    expect(metrics.averageKeystrokesSaved).toBe(2.5);
  });

  it("computes retrieval metrics from relevant IDs", async () => {
    const store = new InMemoryFormulaStore();
    const retriever = new InMemoryFormulaRetriever(store);

    await store.upsert({
      id: "record-1",
      kind: "formula",
      scope: { kind: "document", scopeId: "note-1" },
      source: "\\frac{x}{y}",
      createdAt: "2026-08-11T12:00:00.000Z",
      updatedAt: "2026-08-11T12:00:00.000Z"
    });
    await retriever.rebuild(store.values());

    const metrics = await evaluateRetrievalFixtures(retriever, [
      {
        id: "retrieval-1",
        query: {
          scope: { kind: "document", scopeId: "note-1" },
          prefix: "\\fr",
          source: "\\frac",
          limit: 5
        },
        relevantRecordIds: ["record-1"]
      }
    ]);

    expect(metrics.mrr).toBe(1);
    expect(metrics.recallAt1).toBe(1);
  });

  it("returns zeroed metrics for empty fixture sets", async () => {
    const completionMetrics = await evaluateCompletionFixtures(engine, []);
    expect(completionMetrics.sampleSize).toBe(0);
    expect(completionMetrics.coverage).toBe(0);

    const store = new InMemoryFormulaStore();
    const retriever = new InMemoryFormulaRetriever(store);
    const retrievalMetrics = await evaluateRetrievalFixtures(retriever, []);
    expect(retrievalMetrics.sampleSize).toBe(0);
    expect(retrievalMetrics.mrr).toBe(0);
  });
});
