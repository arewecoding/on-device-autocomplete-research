export type LspAdapterStatus = {
  readonly state: "planned";
  readonly summary: string;
};

export const LSP_ADAPTER_STATUS: LspAdapterStatus = {
  state: "planned",
  summary: "Phase 0 placeholder. The standalone KaTeX LSP is introduced in Phase 6."
};
