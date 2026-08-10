import { readFileSync } from "node:fs";

const rootPackage = JSON.parse(readFileSync("package.json", "utf8"));

const expectedPackages = [
  "@arewecoding/katex-language-profile",
  "@arewecoding/katex-completion-core",
  "@arewecoding/katex-memory-sqlite",
  "@arewecoding/katex-lsp",
  "@arewecoding/katex-completion-cli"
];

const packageFiles = [
  "packages/katex-language-profile/package.json",
  "packages/katex-completion-core/package.json",
  "packages/katex-memory-sqlite/package.json",
  "packages/katex-lsp/package.json",
  "packages/katex-completion-cli/package.json"
];

const failures = [];

if (rootPackage.private !== true) {
  failures.push("workspace package.json must stay private while the repository is unlicensed");
}

if (rootPackage.type !== "module") {
  failures.push("workspace package.json must use ESM");
}

for (const packageFile of packageFiles) {
  const packageJson = JSON.parse(readFileSync(packageFile, "utf8"));

  if (!expectedPackages.includes(packageJson.name)) {
    failures.push(`${packageFile}: unexpected package name ${packageJson.name}`);
  }

  if (packageJson.private !== true) {
    failures.push(`${packageFile}: packages must remain private in Phase 0`);
  }

  if (packageJson.type !== "module") {
    failures.push(`${packageFile}: packages must use ESM`);
  }

  if (packageJson.version !== "0.0.0-phase-0") {
    failures.push(`${packageFile}: version must stay pinned to 0.0.0-phase-0 during the contract phase`);
  }
}

if (failures.length > 0) {
  console.error("workspace lint failed");
  for (const failure of failures) {
    console.error(`- ${failure}`);
  }
  process.exitCode = 1;
}
