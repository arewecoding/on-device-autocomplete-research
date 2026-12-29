export type ProfileSchemaVersion = 1;

export type ProfileEntryKind = "command" | "environment";

export type ProfileSafety = "safe";

export type ArgumentSlotKind = "required" | "optional";

export type ProfileArgumentSlot = {
  readonly name: string;
  readonly kind: ArgumentSlotKind;
  readonly placeholder: string;
};

export type ProfileExample = {
  readonly input: string;
  readonly displayMode?: boolean;
};

export type ProfileProvenanceSource = {
  readonly id: string;
  readonly url: string;
  readonly description: string;
};

export type ValidationPolicy = {
  readonly throwOnError: true;
  readonly trust: false;
  readonly strict: "error";
  readonly maxExpand: number;
  readonly maxSize: number;
  readonly maxSourceLength: number;
  readonly singleLineOnly: true;
};

/**
 * core: hand-curated in profile-source.json, ranked first.
 * extended: generated from the pinned KaTeX source by extract-katex-catalog.mjs.
 */
export type ProfileTier = "core" | "extended";

export type ProfileEntry = {
  readonly name: string;
  readonly kind: ProfileEntryKind;
  readonly tier: ProfileTier;
  readonly category: string;
  readonly completionEligible: boolean;
  readonly safety: ProfileSafety;
  readonly insertText: string;
  readonly snippetTemplate?: string;
  readonly argumentSlots: readonly ProfileArgumentSlot[];
  readonly examples: readonly ProfileExample[];
};

export type BlockedProfileEntry = {
  readonly name: string;
  readonly kind: ProfileEntryKind;
  readonly category: string;
  readonly blockedReason: string;
  readonly examples: readonly ProfileExample[];
};

export type ProfileManifest = {
  readonly schemaVersion: ProfileSchemaVersion;
  readonly katexVersion: string;
  readonly sourceChecksumSha256: string;
  readonly generatedFrom: readonly ProfileProvenanceSource[];
  readonly notes: readonly string[];
  readonly entryCounts: {
    readonly enabled: number;
    readonly core: number;
    readonly extended: number;
    readonly blocked: number;
  };
};

export type LanguageProfile = {
  readonly manifest: ProfileManifest;
  readonly validationPolicy: ValidationPolicy;
  readonly entries: readonly ProfileEntry[];
  readonly blockedEntries: readonly BlockedProfileEntry[];
};
