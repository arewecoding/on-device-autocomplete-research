export type ProfileManifest = {
  readonly katexVersion: string;
  readonly generatedFrom: readonly string[];
  readonly notes: readonly string[];
};

export const EMPTY_PROFILE_MANIFEST: ProfileManifest = {
  katexVersion: "0.17.0",
  generatedFrom: [],
  notes: [
    "Phase 0 placeholder. The versioned language profile is introduced in Phase 1."
  ]
};
