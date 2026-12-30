import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";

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
const versionRules = new Map([["@arewecoding/katex-complete-wasm", "0.1.0"]]);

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

// The guest package is not a workspace, so the rules above do not reach it.
const guestFile = "rust/crates/tauri-plugin-katex/package.json";
const guest = JSON.parse(readFileSync(guestFile, "utf8"));
if (guest.private !== true) {
  failures.push(`${guestFile}: packages must remain private in Phase 0`);
}
if (guest.version !== "0.1.0") {
  failures.push(`${guestFile}: version must stay pinned to 0.1.0`);
}

// The standard library brings crates into the module that `cargo tree` does
// not show. Their panic paths name them. Skipped until the module is built.
const wasmFile = "packages/katex-complete-wasm/wasm/katex_complete_bg.wasm";
if (existsSync(wasmFile)) {
  const notices = readFileSync("packages/katex-complete-wasm/THIRD_PARTY_WASM.md", "utf8");
  const linked = readFileSync(wasmFile, "latin1").matchAll(/\/cargo\/registry\/[0-9a-f]+\/([\w-]+?)-\d+\./g);
  for (const name of new Set(Array.from(linked, (match) => match[1]))) {
    if (!new RegExp(`^###? ${name}\\b`, "m").test(notices)) {
      failures.push(`THIRD_PARTY_WASM.md: no notice for ${name}, which ${wasmFile} links`);
    }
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
