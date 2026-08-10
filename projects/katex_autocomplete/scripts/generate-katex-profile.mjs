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

const sourceDocument = JSON.parse(readFileSync(sourcePath, "utf8"));
const normalizedSource = canonicalize(sourceDocument);
const sourceChecksumSha256 = createHash("sha256")
  .update(JSON.stringify(normalizedSource))
  .digest("hex");

const entries = [...normalizedSource.entries].sort((left, right) =>
  left.name.localeCompare(right.name)
);
const blockedEntries = [...normalizedSource.blockedEntries].sort((left, right) =>
  left.name.localeCompare(right.name)
);

const generatedProfile = {
  manifest: {
    schemaVersion: normalizedSource.schemaVersion,
    katexVersion: normalizedSource.katexVersion,
    sourceChecksumSha256,
    generatedFrom: normalizedSource.provenance,
    notes: normalizedSource.notes,
    entryCounts: {
      enabled: entries.length,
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
  const currentFile = readFileSync(outputPath, "utf8");
  if (currentFile !== generatedFile) {
    console.error("KaTeX language profile is out of date. Run npm.cmd run profile:generate.");
    process.exitCode = 1;
  }
} else {
  writeFileSync(outputPath, generatedFile);
}
