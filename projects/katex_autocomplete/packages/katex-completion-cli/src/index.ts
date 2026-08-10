export type CliAdapterStatus = {
  readonly state: "planned";
  readonly summary: string;
};

export const CLI_ADAPTER_STATUS: CliAdapterStatus = {
  state: "planned",
  summary: "Phase 0 placeholder. The standalone CLI is introduced in Phase 6."
};
