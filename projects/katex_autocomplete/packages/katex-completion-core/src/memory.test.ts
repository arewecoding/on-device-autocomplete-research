import { describe, expect, it } from "vitest";

import {
  deriveFormulaFeatures,
  InMemoryFeedbackStore,
  InMemoryFormulaRetriever,
  InMemoryFormulaStore
} from "./memory.js";
import type { FormulaRecord } from "./contracts.js";

const now = "2026-08-11T12:00:00.000Z";

const formulaRecords: readonly FormulaRecord[] = [
  {
    id: "record-1",
    kind: "formula",
    scope: {
      kind: "document",
      scopeId: "note-1"
    },
    source: "\\frac{x}{y}",
    label: "fraction",
    provenance: "manual",
    privacy: "private",
    usageCount: 2,
    createdAt: now,
    updatedAt: now
  },
  {
    id: "record-2",
    kind: "symbol",
    scope: {
      kind: "document",
      scopeId: "note-1"
    },
    source: "\\mathcal{L}",
    label: "loss",
    provenance: "manual",
    privacy: "private",
    usageCount: 5,
    createdAt: now,
    updatedAt: now
  },
  {
    id: "record-3",
    kind: "formula",
    scope: {
      kind: "document",
      scopeId: "note-2"
    },
    source: "\\sqrt{x}",
    createdAt: now,
    updatedAt: now
  }
] as const;

describe("memory helpers", () => {
  it("derives normalized lexical and structural features", () => {
    const features = deriveFormulaFeatures(formulaRecords[0]);

    expect(features.normalizedSource).toBe("\\frac{x}{y}");
    expect(features.tokens).toContain("\\frac");
    expect(features.commands).toEqual(["\\frac"]);
    expect(features.structuralFingerprint).toContain("commands:\\frac");
  });
});

describe("in-memory memory system", () => {
  it("stores and lists records by scope", async () => {
    const store = new InMemoryFormulaStore();
    await store.upsert(formulaRecords[0]);
    await store.upsert(formulaRecords[1]);
    await store.upsert(formulaRecords[2]);

    const listed = await store.list({
      kind: "document",
      scopeId: "note-1"
    });

    expect(listed.map((record) => record.id)).toEqual(["record-1", "record-2"]);
  });

  it("retrieves scoped results with transparent score evidence", async () => {
    const store = new InMemoryFormulaStore();
    const retriever = new InMemoryFormulaRetriever(store);

    for (const record of formulaRecords) {
      await store.upsert(record);
    }

    await retriever.rebuild(store.values());

    const results = await retriever.search({
      scope: {
        kind: "document",
        scopeId: "note-1"
      },
      prefix: "\\fr",
      source: "\\frac",
      limit: 5
    });

    expect(results[0]?.record.id).toBe("record-1");
    expect(results[0]?.evidence.prefix).toBeGreaterThan(0);
    expect(results[0]?.evidence.structural).toBeGreaterThan(0);
  });

  it("increments usage counts on accepted feedback events", async () => {
    const store = new InMemoryFormulaStore();
    const feedbackStore = new InMemoryFeedbackStore(store);
    await store.upsert(formulaRecords[0]);

    await feedbackStore.record({
      requestId: "req-1",
      candidateId: "candidate-1",
      recordId: "record-1",
      eventType: "accepted",
      occurredAt: "2026-08-11T12:30:00.000Z",
      scope: {
        kind: "document",
        scopeId: "note-1"
      }
    });

    const updated = await store.get("record-1");
    expect(updated?.usageCount).toBe(3);
    expect(updated?.updatedAt).toBe("2026-08-11T12:30:00.000Z");
  });
});
