import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const workspaceDirectory = process.cwd();
const sourcePath = join(
  workspaceDirectory,
  "packages",
  "katex-language-profile",
  "data",
  "profile-source.json"
);
const outputPath = join(
  workspaceDirectory,
  "packages",
  "katex-language-profile",
  "src",
  "generated-profile.ts"
);

const canonicalize = (value) => {
  if (Array.isArray(value)) {
    return value.map((item) => canonicalize(item));
  }

  if (value !== null && typeof value === "object") {
    return Object.keys(value)
      .sort()
      .reduce((accumulator, key) => {
        accumulator[key] = canonicalize(value[key]);
        return accumulator;
      }, {});
  }

  return value;
};

const catalogPath = join(
  workspaceDirectory,
  "packages",
  "katex-language-profile",
  "data",
  "katex-catalog.json"
);

const sourceDocument = JSON.parse(readFileSync(sourcePath, "utf8"));
const catalogDocument = JSON.parse(readFileSync(catalogPath, "utf8"));
const normalizedSource = canonicalize(sourceDocument);
const normalizedCatalog = canonicalize(catalogDocument);

if (normalizedCatalog.katexVersion !== normalizedSource.katexVersion) {
  throw new Error(
    `katex-catalog.json was generated for KaTeX ${normalizedCatalog.katexVersion}, but the profile pins ${normalizedSource.katexVersion}. Run npm run profile:catalog.`
  );
}

const sourceChecksumSha256 = createHash("sha256")
  .update(JSON.stringify({ curated: normalizedSource, catalog: normalizedCatalog }))
  .digest("hex");

const byName = (left, right) => left.name.localeCompare(right.name);
const entryKey = (entry) => `${entry.kind}:${entry.name}`;

// Curated entries are the core tier and win on name collisions. Generated
// catalog entries fill in every other command KaTeX accepts as the extended
// tier. Blocked names never come back through the catalog.
const blockedNames = new Set(normalizedSource.blockedEntries.map((entry) => entry.name));
const coreEntries = normalizedSource.entries.map((entry) =>
  canonicalize({ ...entry, tier: "core" })
);
const coreKeys = new Set(coreEntries.map(entryKey));
const extendedEntries = normalizedCatalog.entries
  .filter((entry) => !coreKeys.has(entryKey(entry)) && !blockedNames.has(entry.name))
  .map((entry) => canonicalize({ ...entry, tier: "extended" }));

const entries = [...coreEntries, ...extendedEntries].sort(byName);
const blockedEntries = [...normalizedSource.blockedEntries].sort(byName);

const generatedProfile = {
  manifest: {
    schemaVersion: normalizedSource.schemaVersion,
    katexVersion: normalizedSource.katexVersion,
    sourceChecksumSha256,
    generatedFrom: normalizedSource.provenance,
    notes: [...normalizedSource.notes, ...normalizedCatalog.notes],
    entryCounts: {
      enabled: entries.length,
      core: coreEntries.length,
      extended: extendedEntries.length,
      blocked: blockedEntries.length
    }
  },
  validationPolicy: normalizedSource.policy,
  entries,
  blockedEntries
};

const generatedFile = `import type { LanguageProfile } from "./types.js";

export const GENERATED_LANGUAGE_PROFILE: LanguageProfile = ${JSON.stringify(
  generatedProfile,
  null,
  2
)
  .replace(/"([^"]+)":/g, "$1:")
  .replace(/\\\\/g, "\\\\")} as const;
`;

if (process.argv.includes("--check")) {
  // Checkouts with core.autocrlf have CRLF line endings.
  const currentFile = readFileSync(outputPath, "utf8").replace(/\r\n/g, "\n");
  if (currentFile !== generatedFile) {
    console.error("KaTeX language profile is out of date. Run npm.cmd run profile:generate.");
    process.exitCode = 1;
  }
} else {
  writeFileSync(outputPath, generatedFile);
}
