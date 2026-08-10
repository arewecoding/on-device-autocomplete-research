export type SqliteAdapterStatus = {
  readonly state: "planned";
  readonly summary: string;
};

export const SQLITE_ADAPTER_STATUS: SqliteAdapterStatus = {
  state: "planned",
  summary: "Phase 0 placeholder. The SQLite adapter is introduced in Phase 4."
};
