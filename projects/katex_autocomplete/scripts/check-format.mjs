import { readFileSync } from "node:fs";
import { join } from "node:path";

const filesToCheck = [
  "README.md",
  "package.json",
  "tsconfig.base.json",
  "tsconfig.json",
  "vitest.config.ts",
  "docs/README.md",
  "docs/rust-engine-plan.md",
  "docs/rust-lsp-design.md",
  "docs/rust-memory-design.md",
  "docs/rust-release-design.md",
  "docs/rust-tauri-design.md",
  "docs/rust-wasm-design.md",
  "docs/implementation-plan.md",
  "docs/phases/phase-0-foundation.md",
  "docs/phases/phase-1-language-profile.md",
  "docs/phases/phase-2-analyzer.md",
  "docs/phases/phase-3-deterministic-engine.md",
  "docs/phases/phase-4-memory-retrieval.md",
  "docs/phases/phase-5-evaluation.md",
  "docs/phases/phase-6-cli-lsp.md",
  "docs/phases/phase-7-hardening-v1.md",
  "docs/adr/0001-standalone-engine.md",
  "docs/adr/0002-versioned-katex-profile.md",
  "docs/adr/0003-bounded-structural-analyzer.md",
  "docs/adr/0004-strict-hypothetical-validation.md",
  "docs/adr/0005-authoritative-records-derived-indexes.md",
  "docs/adr/0006-frozen-evaluation-fixtures.md",
  "docs/adr/0007-thin-adapter-boundaries.md",
  "docs/adr/0008-non-neural-v1.md",
  "evaluation/completion-fixtures.json",
  "evaluation/retrieval-fixtures.json",
  "evaluation/manual-review-template.csv",
  "evaluation/reports/phase-5-baseline.json",
  "evaluation/reports/phase-5-baseline.md",
  "packages/katex-language-profile/package.json",
  "packages/katex-language-profile/tsconfig.json",
  "packages/katex-language-profile/data/profile-source.json",
  "packages/katex-language-profile/src/generated-profile.ts",
  "packages/katex-language-profile/src/index.ts",
  "packages/katex-language-profile/src/profile.test.ts",
  "packages/katex-language-profile/src/types.ts",
  "packages/katex-completion-core/package.json",
  "packages/katex-completion-core/tsconfig.json",
  "packages/katex-completion-core/src/analyzer.test.ts",
  "packages/katex-completion-core/src/analyzer.ts",
  "packages/katex-completion-core/src/engine.test.ts",
  "packages/katex-completion-core/src/engine.ts",
  "packages/katex-completion-core/src/contracts.ts",
  "packages/katex-completion-core/src/fixtures.ts",
  "packages/katex-completion-core/src/index.ts",
  "packages/katex-completion-core/src/contracts.test.ts",
  "packages/katex-completion-core/src/validator.test.ts",
  "packages/katex-completion-core/src/validator.ts",
  "packages/katex-completion-core/src/memory.test.ts",
  "packages/katex-completion-core/src/memory.ts",
  "packages/katex-completion-core/src/eval.test.ts",
  "packages/katex-completion-core/src/eval.ts",
  "packages/katex-memory-sqlite/package.json",
  "packages/katex-memory-sqlite/tsconfig.json",
  "packages/katex-memory-sqlite/src/sqlite.test.ts",
  "packages/katex-memory-sqlite/src/index.ts",
  "packages/katex-lsp/package.json",
  "packages/katex-lsp/tsconfig.json",
  "packages/katex-lsp/src/index.test.ts",
  "packages/katex-lsp/src/index.ts",
  "packages/katex-completion-cli/package.json",
  "packages/katex-completion-cli/tsconfig.json",
  "packages/katex-completion-cli/src/index.test.ts",
  "packages/katex-completion-cli/src/index.ts",
  "packages/katex-complete-wasm/package.json",
  "packages/katex-complete-wasm/tsconfig.json",
  "packages/katex-complete-wasm/tsconfig.golden.json",
  "packages/katex-complete-wasm/README.md",
  "packages/katex-complete-wasm/.gitignore",
  "packages/katex-complete-wasm/src/drift.test.ts",
  "packages/katex-complete-wasm/src/engine.test.ts",
  "packages/katex-complete-wasm/src/exports.test.ts",
  "packages/katex-complete-wasm/src/index.ts",
  "packages/katex-complete-wasm/src/node.ts",
  "packages/katex-complete-wasm/src/types.ts",
  "packages/katex-complete-wasm/golden/analyze.json",
  "packages/katex-complete-wasm/golden/check.json",
  "packages/katex-complete-wasm/golden/complete.json",
  "packages/katex-complete-wasm/golden/error.json",
  "packages/katex-complete-wasm/golden/full-analyze-request.json",
  "packages/katex-complete-wasm/golden/full-check-request.json",
  "packages/katex-complete-wasm/golden/full-complete-request.json",
  "packages/katex-complete-wasm/golden/full-engine-options.json",
  "packages/katex-complete-wasm/golden/golden.ts",
  "rust/crates/tauri-plugin-katex/tsconfig.golden.json",
  "rust/crates/tauri-plugin-katex/tests/golden/wasm-types.ts",
  "editors/README.md",
  "editors/vscode/README.md",
  "packages/katex-lsp/README.md",
  "rust/crates/katex-lsp/README.md",
  "rust/crates/katex-complete-memory/README.md",
  "scripts/build-wasm.mjs",
  "apps/katex-playground/README.md",
  "packages/katex-completion-cli/README.md",
  "packages/katex-completion-core/README.md",
  "packages/katex-memory-sqlite/README.md",
  "scripts/check-format.mjs",
  "scripts/check-links.mjs",
  "scripts/smoke-ts-engine.mjs",
  "scripts/check-workspace-lint.mjs",
  "scripts/generate-katex-profile.mjs",
  "scripts/generate-phase5-report.mjs",
  "scripts/smoke-adapters.mjs",
  "scripts/wasm-parity.mjs",
  "../../.github/workflows/katex-release-check.yml",
  "../../.github/workflows/katex-release.yml",
  "packages/katex-complete-wasm/THIRD_PARTY_WASM.md",
  "rust/crates/katex-catalog/README.md",
  "rust/crates/katex-complete/README.md",
  "rust/crates/katex-complete-cli/README.md",
  "rust/crates/tauri-plugin-katex/README.md",
  "rust/oracle/eval-notes.mjs",
  "rust/oracle/eval-notes-selftest.mjs",
  "rust/oracle/eval/check.mjs",
  "rust/oracle/eval/validity.mjs",
  "rust/oracle/eval/fetch.mjs",
  "rust/oracle/eval/filter.mjs",
  "rust/oracle/eval/harvest.py",
  "rust/oracle/eval/sources.json",
  "rust/oracle/eval/testdata/selftest.mjs",
  "rust/release/files/katex-complete-catalog.txt",
  "rust/release/files/katex-complete.txt",
  "rust/release/files/katex-complete-memory.txt",
  "rust/release/files/katex-complete-lsp.txt",
  "rust/release/files/tauri-plugin-katex-complete.txt",
  "rust/release/files/npm-katex-complete.txt",
  "rust/release/files/npm-tauri-plugin-katex-complete-api.txt",
  "scripts/release-check.mjs",
  "scripts/release-publish.mjs",
  "scripts/sync-licenses.mjs",
  "CHANGELOG.md",
  "docs/releasing.md",
  "docs/research-background.md",
  "docs/phase-1-implementation-plan.md",
  "docs/standalone-playground-handoff.md",
  "rust/README.md",
  "rust/oracle/README.md",
  "rust/fixtures/eval/README.md",
  "rust/fixtures/eval/v1/NOTICE.md"
];

const failures = [];

for (const relativePath of filesToCheck) {
  const absolutePath = join(process.cwd(), relativePath);
  const content = readFileSync(absolutePath, "utf8");

  if (!content.endsWith("\n")) {
    failures.push(`${relativePath}: expected a trailing newline`);
  }

  const lines = content.split("\n");
  for (let index = 0; index < lines.length; index += 1) {
    const line = lines[index] ?? "";

    if (line.endsWith(" ") || line.endsWith("\t")) {
      failures.push(`${relativePath}:${index + 1}: trailing whitespace`);
    }
  }

  if (relativePath.endsWith(".md")) checkTables(relativePath, lines);
}

// An unescaped `|`, even inside backticks, adds a cell to a GFM table row, and
// the cells past the header are dropped from the page.
function checkTables(relativePath, lines) {
  let fenced = false;
  let columns = 0;
  lines.forEach((line, index) => {
    if (/^\s*(```|~~~)/.test(line)) fenced = !fenced;
    if (fenced || !/^\s*\|/.test(line)) {
      columns = 0;
      return;
    }
    const cells = line.trim().replace(/\\\|/g, "").split("|").length - 2;
    columns ||= cells;
    if (cells > columns) {
      failures.push(
        `${relativePath}:${index + 1}: ${cells} table cells, the header has ${columns}`,
      );
    }
  });
}

if (failures.length > 0) {
  console.error("format check failed");
  for (const failure of failures) {
    console.error(`- ${failure}`);
  }
  process.exitCode = 1;
}
