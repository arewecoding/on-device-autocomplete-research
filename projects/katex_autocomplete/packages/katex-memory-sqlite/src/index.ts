import Database from "better-sqlite3";

import {
  deriveFormulaFeatures,
  InMemoryFeedbackStore,
  InMemoryFormulaRetriever,
  InMemoryFormulaStore
} from "@arewecoding/katex-completion-core";
import type {
  FeedbackEvent,
  FeedbackStore,
  FormulaRecord,
  FormulaRetriever,
  FormulaSearchHit,
  FormulaSearchQuery,
  FormulaStore
} from "@arewecoding/katex-completion-core";

const withOptionalProperty = <T extends object, K extends string, V>(
  target: T,
  key: K,
  value: V | undefined
): T & Partial<Record<K, V>> =>
  value === undefined
    ? target
    : {
        ...target,
        [key]: value
      };

type StoredRecordRow = {
  id: string;
  kind: FormulaRecord["kind"];
  scope_kind: FormulaRecord["scope"]["kind"];
  scope_id: string;
  source: string;
  label: string | null;
  metadata_json: string | null;
  provenance: string | null;
  privacy: FormulaRecord["privacy"] | null;
  usage_count: number | null;
  created_at: string;
  updated_at: string;
};

const fromRow = (row: StoredRecordRow): FormulaRecord => {
  let record: FormulaRecord = {
    id: row.id,
    kind: row.kind,
    scope: {
      kind: row.scope_kind,
      scopeId: row.scope_id
    },
    source: row.source,
    createdAt: row.created_at,
    updatedAt: row.updated_at
  };

  record = withOptionalProperty(record, "label", row.label ?? undefined);
  record = withOptionalProperty(
    record,
    "metadata",
    row.metadata_json === null
      ? undefined
      : (JSON.parse(row.metadata_json) as Readonly<Record<string, string>>)
  );
  record = withOptionalProperty(record, "provenance", row.provenance ?? undefined);
  record = withOptionalProperty(record, "privacy", row.privacy ?? undefined);
  record = withOptionalProperty(record, "usageCount", row.usage_count ?? undefined);

  return record;
};

const createSchema = (database: Database.Database): void => {
  database.exec(`
    PRAGMA journal_mode = WAL;

    CREATE TABLE IF NOT EXISTS formula_records (
      id TEXT PRIMARY KEY,
      kind TEXT NOT NULL,
      scope_kind TEXT NOT NULL,
      scope_id TEXT NOT NULL,
      source TEXT NOT NULL,
      label TEXT,
      metadata_json TEXT,
      provenance TEXT,
      privacy TEXT,
      usage_count INTEGER,
      created_at TEXT NOT NULL,
      updated_at TEXT NOT NULL
    );

    CREATE TABLE IF NOT EXISTS formula_features (
      record_id TEXT PRIMARY KEY,
      normalized_source TEXT NOT NULL,
      token_blob TEXT NOT NULL,
      command_blob TEXT NOT NULL,
      structural_fingerprint TEXT NOT NULL,
      FOREIGN KEY(record_id) REFERENCES formula_records(id) ON DELETE CASCADE
    );

    CREATE INDEX IF NOT EXISTS formula_records_scope_idx
      ON formula_records(scope_kind, scope_id, kind);

    CREATE VIRTUAL TABLE IF NOT EXISTS formula_fts
      USING fts5(record_id UNINDEXED, normalized_source, tokens);
  `);
};

export class SqliteFormulaStore implements FormulaStore {
  readonly #database: Database.Database;

  constructor(databasePath: string) {
    this.#database = new Database(databasePath);
    createSchema(this.#database);
  }

  database(): Database.Database {
    return this.#database;
  }

  async upsert(record: FormulaRecord): Promise<void> {
    const metadataJson =
      record.metadata === undefined ? null : JSON.stringify(record.metadata);
    this.#database
      .prepare(
        `INSERT INTO formula_records (
          id, kind, scope_kind, scope_id, source, label, metadata_json,
          provenance, privacy, usage_count, created_at, updated_at
        ) VALUES (
          @id, @kind, @scope_kind, @scope_id, @source, @label, @metadata_json,
          @provenance, @privacy, @usage_count, @created_at, @updated_at
        )
        ON CONFLICT(id) DO UPDATE SET
          kind = excluded.kind,
          scope_kind = excluded.scope_kind,
          scope_id = excluded.scope_id,
          source = excluded.source,
          label = excluded.label,
          metadata_json = excluded.metadata_json,
          provenance = excluded.provenance,
          privacy = excluded.privacy,
          usage_count = excluded.usage_count,
          created_at = excluded.created_at,
          updated_at = excluded.updated_at`
      )
      .run({
        id: record.id,
        kind: record.kind,
        scope_kind: record.scope.kind,
        scope_id: record.scope.scopeId,
        source: record.source,
        label: record.label ?? null,
        metadata_json: metadataJson,
        provenance: record.provenance ?? null,
        privacy: record.privacy ?? null,
        usage_count: record.usageCount ?? null,
        created_at: record.createdAt,
        updated_at: record.updatedAt
      });
  }

  async remove(recordId: string): Promise<void> {
    this.#database.prepare("DELETE FROM formula_records WHERE id = ?").run(recordId);
    this.#database.prepare("DELETE FROM formula_features WHERE record_id = ?").run(recordId);
    this.#database.prepare("DELETE FROM formula_fts WHERE record_id = ?").run(recordId);
  }

  async get(recordId: string): Promise<FormulaRecord | null> {
    const row = this.#database
      .prepare("SELECT * FROM formula_records WHERE id = ?")
      .get(recordId) as StoredRecordRow | undefined;

    return row === undefined ? null : fromRow(row);
  }

  async list(scope: FormulaRecord["scope"]): Promise<readonly FormulaRecord[]> {
    const rows = this.#database
      .prepare(
        "SELECT * FROM formula_records WHERE scope_kind = ? AND scope_id = ? ORDER BY id"
      )
      .all(scope.kind, scope.scopeId) as StoredRecordRow[];

    return rows.map(fromRow);
  }
}

export class SqliteFormulaRetriever implements FormulaRetriever {
  readonly #store: SqliteFormulaStore;
  readonly #memoryStore = new InMemoryFormulaStore();
  readonly #memoryRetriever = new InMemoryFormulaRetriever(this.#memoryStore);

  constructor(store: SqliteFormulaStore) {
    this.#store = store;
  }

  async rebuild(records: readonly FormulaRecord[]): Promise<void> {
    const database = this.#store.database();
    const replaceFeatureStatement = database.prepare(
      `INSERT INTO formula_features (
        record_id, normalized_source, token_blob, command_blob, structural_fingerprint
      ) VALUES (@record_id, @normalized_source, @token_blob, @command_blob, @structural_fingerprint)
      ON CONFLICT(record_id) DO UPDATE SET
        normalized_source = excluded.normalized_source,
        token_blob = excluded.token_blob,
        command_blob = excluded.command_blob,
        structural_fingerprint = excluded.structural_fingerprint`
    );
    const replaceFtsStatement = database.prepare(
      `INSERT INTO formula_fts (rowid, record_id, normalized_source, tokens)
       VALUES (
         COALESCE((SELECT rowid FROM formula_fts WHERE record_id = @record_id), NULL),
         @record_id,
         @normalized_source,
         @tokens
       )`
    );
    const deleteAllFeatures = database.prepare("DELETE FROM formula_features");
    const deleteAllFts = database.prepare("DELETE FROM formula_fts");

    const transaction = database.transaction((recordsToIndex: readonly FormulaRecord[]) => {
      deleteAllFeatures.run();
      deleteAllFts.run();

      for (const record of recordsToIndex) {
        const features = deriveFormulaFeatures(record);
        replaceFeatureStatement.run({
          record_id: record.id,
          normalized_source: features.normalizedSource,
          token_blob: features.tokens.join(" "),
          command_blob: features.commands.join(" "),
          structural_fingerprint: features.structuralFingerprint
        });
        replaceFtsStatement.run({
          record_id: record.id,
          normalized_source: features.normalizedSource,
          tokens: features.tokens.join(" ")
        });
      }
    });

    transaction(records);

    for (const record of records) {
      await this.#memoryStore.upsert(record);
    }
    await this.#memoryRetriever.rebuild(records);
  }

  async search(query: FormulaSearchQuery): Promise<readonly FormulaSearchHit[]> {
    const records = await this.#store.list(query.scope);
    await this.#memoryRetriever.rebuild(records);
    return this.#memoryRetriever.search(query);
  }
}

export class SqliteFeedbackStore implements FeedbackStore {
  readonly #store: SqliteFormulaStore;
  readonly #memoryFeedbackStore: InMemoryFeedbackStore;
  readonly #memoryStore = new InMemoryFormulaStore();

  constructor(store: SqliteFormulaStore) {
    this.#store = store;
    this.#memoryFeedbackStore = new InMemoryFeedbackStore(this.#memoryStore);
  }

  async record(event: FeedbackEvent): Promise<void> {
    if (event.recordId === undefined || event.eventType !== "accepted") {
      return;
    }

    const record = await this.#store.get(event.recordId);
    if (record === null) {
      return;
    }

    await this.#memoryStore.upsert(record);
    await this.#memoryFeedbackStore.record(event);
    const updated = await this.#memoryStore.get(event.recordId);
    if (updated !== null) {
      await this.#store.upsert(updated);
    }
  }
}
