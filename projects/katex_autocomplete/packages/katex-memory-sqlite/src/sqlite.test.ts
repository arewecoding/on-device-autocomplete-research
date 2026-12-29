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

  it("synchronizes FTS5 on upsert without requiring rebuild", async () => {
    const store = new SqliteFormulaStore(makeDatabasePath());
    const retriever = new SqliteFormulaRetriever(store);

    await store.upsert(records[0]!);

    const results = await retriever.search({
      scope: {
        kind: "document",
        scopeId: "note-1"
      },
      prefix: "\\fr",
      source: "\\frac",
      limit: 5
    });

    expect(results).toHaveLength(1);
    expect(results[0]?.record.id).toBe("sqlite-1");
    expect(results[0]?.evidence.prefix).toBeGreaterThan(0);
  });

  it("updates FTS index when an existing record is upserted with new content", async () => {
    const store = new SqliteFormulaStore(makeDatabasePath());
    const retriever = new SqliteFormulaRetriever(store);

    await store.upsert(records[0]!);

    const updatedRecord: FormulaRecord = {
      ...records[0]!,
      source: "\\sqrt{z}",
      updatedAt: "2026-08-11T13:05:00.000Z"
    };
    await store.upsert(updatedRecord);

    const oldResults = await retriever.search({
      scope: {
        kind: "document",
        scopeId: "note-1"
      },
      prefix: "\\fr",
      source: "\\frac",
      limit: 5
    });
    expect(oldResults).toEqual([]);

    const newResults = await retriever.search({
      scope: {
        kind: "document",
        scopeId: "note-1"
      },
      prefix: "\\sq",
      source: "\\sqrt",
      limit: 5
    });
    expect(newResults).toHaveLength(1);
    expect(newResults[0]?.record.id).toBe("sqlite-1");
    expect(newResults[0]?.record.source).toBe("\\sqrt{z}");
  });

  it("removes FTS entry when record is removed", async () => {
    const store = new SqliteFormulaStore(makeDatabasePath());
    const retriever = new SqliteFormulaRetriever(store);

    await store.upsert(records[0]!);
    await store.remove("sqlite-1");

    const results = await retriever.search({
      scope: {
        kind: "document",
        scopeId: "note-1"
      },
      prefix: "\\fr",
      source: "\\frac",
      limit: 5
    });
    expect(results).toEqual([]);

    const loaded = await store.get("sqlite-1");
    expect(loaded).toBeNull();
  });

  it("enforces strict cross-scope isolation for FTS matches", async () => {
    const store = new SqliteFormulaStore(makeDatabasePath());
    const retriever = new SqliteFormulaRetriever(store);

    const scopeBRecord: FormulaRecord = {
      ...records[0]!,
      id: "scope-b-record",
      scope: {
        kind: "document",
        scopeId: "note-2"
      }
    };
    await store.upsert(scopeBRecord);

    const resultsScopeA = await retriever.search({
      scope: {
        kind: "document",
        scopeId: "note-1"
      },
      prefix: "\\fr",
      source: "\\frac",
      limit: 5
    });
    expect(resultsScopeA).toEqual([]);

    const resultsScopeB = await retriever.search({
      scope: {
        kind: "document",
        scopeId: "note-2"
      },
      prefix: "\\fr",
      source: "\\frac",
      limit: 5
    });
    expect(resultsScopeB).toHaveLength(1);
    expect(resultsScopeB[0]?.record.id).toBe("scope-b-record");
  });

  it("handles multi-token queries and punctuation / non-alphanumeric queries safely", async () => {
    const store = new SqliteFormulaStore(makeDatabasePath());
    const retriever = new SqliteFormulaRetriever(store);

    const fractionRecord: FormulaRecord = {
      id: "frac-half",
      kind: "formula",
      scope: {
        kind: "document",
        scopeId: "note-1"
      },
      source: "\\frac{1}{2}",
      createdAt: now,
      updatedAt: now
    };
    await store.upsert(fractionRecord);

    const multiTokenResults = await retriever.search({
      scope: {
        kind: "document",
        scopeId: "note-1"
      },
      source: "\\frac{1}{2}",
      prefix: "\\frac{1}{2}",
      limit: 5
    });
    expect(multiTokenResults).toHaveLength(1);
    expect(multiTokenResults[0]?.record.id).toBe("frac-half");

    const punctuationResults = await retriever.search({
      scope: {
        kind: "document",
        scopeId: "note-1"
      },
      prefix: "{}",
      limit: 5
    });
    expect(punctuationResults).toEqual([]);

    const emptyBracesRecord: FormulaRecord = {
      id: "braces-empty",
      kind: "formula",
      scope: {
        kind: "document",
        scopeId: "note-1"
      },
      source: "{}",
      createdAt: now,
      updatedAt: now
    };
    await store.upsert(emptyBracesRecord);

    const matchedBracesResults = await retriever.search({
      scope: {
        kind: "document",
        scopeId: "note-1"
      },
      prefix: "{}",
      limit: 5
    });
    expect(matchedBracesResults).toHaveLength(1);
    expect(matchedBracesResults[0]?.record.id).toBe("braces-empty");
  });

  it("returns empty array for empty scope or queries with no matches without error", async () => {
    const store = new SqliteFormulaStore(makeDatabasePath());
    const retriever = new SqliteFormulaRetriever(store);

    const emptyScopeResults = await retriever.search({
      scope: {
        kind: "document",
        scopeId: "nonexistent-doc"
      },
      prefix: "\\alpha",
      limit: 5
    });
    expect(emptyScopeResults).toEqual([]);

    await store.upsert(records[0]!);
    const noMatchResults = await retriever.search({
      scope: {
        kind: "document",
        scopeId: "note-1"
      },
      prefix: "\\nonexistentcommand",
      limit: 5
    });
    expect(noMatchResults).toEqual([]);
  });

  it("executes concurrent searches across different scopes without state crossover or race hazards", async () => {
    const store = new SqliteFormulaStore(makeDatabasePath());
    const retriever = new SqliteFormulaRetriever(store);

    const doc1Record: FormulaRecord = {
      id: "doc-1-rec",
      kind: "formula",
      scope: {
        kind: "document",
        scopeId: "doc-1"
      },
      source: "\\alpha + 1",
      createdAt: now,
      updatedAt: now
    };
    const doc2Record: FormulaRecord = {
      id: "doc-2-rec",
      kind: "formula",
      scope: {
        kind: "document",
        scopeId: "doc-2"
      },
      source: "\\beta + 2",
      createdAt: now,
      updatedAt: now
    };

    await store.upsert(doc1Record);
    await store.upsert(doc2Record);

    const [results1, results2] = await Promise.all([
      retriever.search({
        scope: {
          kind: "document",
          scopeId: "doc-1"
        },
        prefix: "\\al",
        limit: 5
      }),
      retriever.search({
        scope: {
          kind: "document",
          scopeId: "doc-2"
        },
        prefix: "\\be",
        limit: 5
      })
    ]);

    expect(results1).toHaveLength(1);
    expect(results1[0]?.record.id).toBe("doc-1-rec");

    expect(results2).toHaveLength(1);
    expect(results2[0]?.record.id).toBe("doc-2-rec");
  });

  it("filters search results by kinds if specified in query", async () => {
    const store = new SqliteFormulaStore(makeDatabasePath());
    const retriever = new SqliteFormulaRetriever(store);

    for (const record of records) {
      await store.upsert(record);
    }

    const formulaOnly = await retriever.search({
      scope: {
        kind: "document",
        scopeId: "note-1"
      },
      kinds: ["formula"],
      prefix: "\\",
      limit: 5
    });
    expect(formulaOnly.length).toBeGreaterThan(0);
    expect(formulaOnly.every((hit) => hit.record.kind === "formula")).toBe(true);

    const emptyKinds = await retriever.search({
      scope: {
        kind: "document",
        scopeId: "note-1"
      },
      kinds: [],
      prefix: "\\",
      limit: 5
    });
    expect(emptyKinds).toEqual([]);
  });

  it("does not return unrelated records for non-alphanumeric queries when no records match", async () => {
    const store = new SqliteFormulaStore(makeDatabasePath());
    const retriever = new SqliteFormulaRetriever(store);

    await store.upsert({
      id: "frac-half",
      kind: "formula",
      scope: {
        kind: "document",
        scopeId: "note-no-match"
      },
      source: "\\frac{1}{2}",
      createdAt: now,
      updatedAt: now
    });

    await store.upsert({
      id: "plain-text",
      kind: "formula",
      scope: {
        kind: "document",
        scopeId: "note-no-match"
      },
      source: "x + y",
      createdAt: now,
      updatedAt: now
    });

    const bracesResults = await retriever.search({
      scope: {
        kind: "document",
        scopeId: "note-no-match"
      },
      prefix: "{}",
      limit: 5
    });
    expect(bracesResults).toEqual([]);

    const slashResults = await retriever.search({
      scope: {
        kind: "document",
        scopeId: "note-no-match"
      },
      prefix: "\\",
      limit: 5
    });
    expect(slashResults).toHaveLength(1);
    expect(slashResults[0]?.record.id).toBe("frac-half");
  });

  it("enforces distinct records and respects limit in FTS queries", async () => {
    const store = new SqliteFormulaStore(makeDatabasePath());
    const retriever = new SqliteFormulaRetriever(store);

    for (let i = 1; i <= 20; i += 1) {
      await store.upsert({
        id: `alpha-${i}`,
        kind: "symbol",
        scope: {
          kind: "document",
          scopeId: "note-limit"
        },
        source: `\\alpha_{${i}}`,
        usageCount: i,
        createdAt: now,
        updatedAt: now
      });
    }

    const results = await retriever.search({
      scope: {
        kind: "document",
        scopeId: "note-limit"
      },
      prefix: "\\alpha",
      limit: 3
    });

    expect(results).toHaveLength(3);
    const ids = results.map((r) => r.record.id);
    expect(new Set(ids).size).toBe(3);
  });
});
