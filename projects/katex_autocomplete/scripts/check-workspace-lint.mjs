import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";

const rootPackage = JSON.parse(readFileSync("package.json", "utf8"));

const expectedPackages = [
  "@arewecoding/katex-language-profile",
  "@arewecoding/katex-completion-core",
  "@arewecoding/katex-memory-sqlite",
  "@arewecoding/katex-lsp",
  "@arewecoding/katex-completion-cli",
  "@arewecoding/katex-complete-wasm"
];

const packageFiles = [
  "packages/katex-language-profile/package.json",
  "packages/katex-completion-core/package.json",
  "packages/katex-memory-sqlite/package.json",
  "packages/katex-lsp/package.json",
  "packages/katex-completion-cli/package.json",
  "packages/katex-complete-wasm/package.json"
];

// The packages that bind the Rust engine are versioned apart from the
// TypeScript phases.
const versionRules = new Map([["@arewecoding/katex-complete-wasm", "0.0.0"]]);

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

  const version = versionRules.get(packageJson.name) ?? "0.0.0-phase-7";
  if (packageJson.version !== version) {
    failures.push(`${packageFile}: version must stay pinned to ${version}`);
  }
}

if (failures.length > 0) {
  console.error("workspace lint failed");
  for (const failure of failures) {
    console.error(`- ${failure}`);
  }
  process.exitCode = 1;
}

try {
  execFileSync("node", ["./scripts/generate-katex-profile.mjs", "--check"], {
    cwd: process.cwd(),
    stdio: "pipe"
  });
} catch (error) {
  const output = error instanceof Error && "stdout" in error
    ? String(error.stdout) + String(error.stderr)
    : String(error);

  console.error("workspace lint failed");
  console.error(output.trim());
  process.exitCode = 1;
}

try {
  execFileSync("node", ["./scripts/generate-phase5-report.mjs", "--check"], {
    cwd: process.cwd(),
    stdio: "pipe"
  });
} catch (error) {
  const output = error instanceof Error && "stdout" in error
    ? String(error.stdout) + String(error.stderr)
    : String(error);

  console.error("workspace lint failed");
  console.error(output.trim());
  process.exitCode = 1;
}

try {
  execFileSync("node", ["./scripts/smoke-adapters.mjs"], {
    cwd: process.cwd(),
    stdio: "pipe"
  });
} catch (error) {
  const output = error instanceof Error && "stdout" in error
    ? String(error.stdout) + String(error.stderr)
    : String(error);

  console.error("workspace lint failed");
  console.error(output.trim());
  process.exitCode = 1;
}
