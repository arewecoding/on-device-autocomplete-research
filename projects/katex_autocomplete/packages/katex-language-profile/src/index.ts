import { GENERATED_LANGUAGE_PROFILE } from "./generated-profile.js";

export const KATEX_LANGUAGE_PROFILE = GENERATED_LANGUAGE_PROFILE;
export const KATEX_VALIDATION_POLICY =
  KATEX_LANGUAGE_PROFILE.validationPolicy;
export const KATEX_PROFILE_MANIFEST = KATEX_LANGUAGE_PROFILE.manifest;
export const KATEX_PROFILE_ENTRIES = KATEX_LANGUAGE_PROFILE.entries;
export const KATEX_BLOCKED_PROFILE_ENTRIES =
  KATEX_LANGUAGE_PROFILE.blockedEntries;
export type {
  BlockedProfileEntry,
  LanguageProfile,
  ProfileArgumentSlot,
  ProfileEntry,
  ProfileEntryKind,
  ProfileExample,
  ProfileManifest,
  ProfileProvenanceSource,
  ProfileSafety,
  ProfileSchemaVersion,
  ProfileTier,
  ValidationPolicy
} from "./types.js";
