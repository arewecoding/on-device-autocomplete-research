import { mkdtempSync } from "node:fs";
import { join } from "node:path";
import { tmpdir } from "node:os";

import { describe, expect, it } from "vitest";

import {
  SqliteFeedbackStore,
  SqliteFormulaRetriever,
  SqliteFormulaStore
} from "./index.js";
import type { FormulaRecord } from "@arewecoding/katex-completion-core";

const now = "2026-08-11T13:00:00.000Z";

const makeDatabasePath = (): string => join(mkdtempSync(join(tmpdir(), "katex-sqlite-")), "memory.db");

const records: readonly FormulaRecord[] = [
  {
    id: "sqlite-1",
    kind: "formula",
    scope: {
      kind: "document",
      scopeId: "note-1"
    },
    source: "\\frac{x}{y}",
    provenance: "manual",
    privacy: "private",
    usageCount: 1,
    createdAt: now,
    updatedAt: now
  },
  {
    id: "sqlite-2",
    kind: "symbol",
    scope: {
      kind: "document",
      scopeId: "note-1"
    },
    source: "\\mathcal{L}",
    usageCount: 4,
    createdAt: now,
    updatedAt: now
  }
] as const;

describe("SQLite memory adapter", () => {
  it("stores and loads authoritative records", async () => {
    const store = new SqliteFormulaStore(makeDatabasePath());
    await store.upsert(records[0]!);

    const loaded = await store.get("sqlite-1");
    expect(loaded?.source).toBe("\\frac{x}{y}");
    expect(loaded?.provenance).toBe("manual");
  });

  it("rebuilds and searches retrieval indexes", async () => {
    const store = new SqliteFormulaStore(makeDatabasePath());
    const retriever = new SqliteFormulaRetriever(store);

    for (const record of records) {
      await store.upsert(record);
    }

    await retriever.rebuild(records);

    const results = await retriever.search({
      scope: {
        kind: "document",
        scopeId: "note-1"
      },
      prefix: "\\fr",
      source: "\\frac",
      limit: 5
    });

    expect(results[0]?.record.id).toBe("sqlite-1");
    expect(results[0]?.evidence.prefix).toBeGreaterThan(0);
  });

  it("persists accepted feedback as usage-count updates", async () => {
    const store = new SqliteFormulaStore(makeDatabasePath());
    const feedbackStore = new SqliteFeedbackStore(store);
    await store.upsert(records[0]!);

    await feedbackStore.record({
      requestId: "req-sqlite",
      candidateId: "candidate-sqlite",
      recordId: "sqlite-1",
      eventType: "accepted",
      occurredAt: "2026-08-11T13:15:00.000Z",
      scope: {
        kind: "document",
        scopeId: "note-1"
      }
    });

    const updated = await store.get("sqlite-1");
    expect(updated?.usageCount).toBe(2);
    expect(updated?.updatedAt).toBe("2026-08-11T13:15:00.000Z");
  });
});
