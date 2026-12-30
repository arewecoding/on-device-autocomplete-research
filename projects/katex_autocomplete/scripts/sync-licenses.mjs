// Copies the root license and notice files into every published crate and npm
// package, so that each packaged archive carries them (no symlinks: Windows).
//
//   node scripts/sync-licenses.mjs          write the copies
//   node scripts/sync-licenses.mjs --check  fail if a copy is missing or differs

import { existsSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const files = ["LICENSE", "NOTICE", "THIRD_PARTY_NOTICES.md"];

// The publish set. The plugin folder is also the guest npm package.
const folders = [
  "rust/crates/katex-catalog",
  "rust/crates/katex-complete",
  "rust/crates/katex-complete-memory",
  "rust/crates/katex-lsp",
  "rust/crates/tauri-plugin-katex",
  "packages/katex-complete-wasm",
];

const args = process.argv.slice(2);
if (args.some((arg) => arg !== "--check")) {
  console.error("usage: node scripts/sync-licenses.mjs [--check]");
  process.exit(2);
}
const check = args.includes("--check");

const root = fileURLToPath(new URL("..", import.meta.url));
// Line endings follow the checkout (`core.autocrlf`), so they are not compared.
const read = (path) => readFileSync(path, "utf8").replaceAll("\r\n", "\n");

const stale = [];
for (const file of files) {
  const source = read(join(root, file));
  for (const folder of folders) {
    const copy = join(root, folder, file);
    if (existsSync(copy) && read(copy) === source) {
      continue;
    }
    stale.push(`${folder}/${file}`);
    if (!check) {
      writeFileSync(copy, source);
    }
  }
}

if (check && stale.length > 0) {
  console.error(
    "license copies differ from the root files; run node scripts/sync-licenses.mjs",
  );
  for (const path of stale) {
    console.error(`- ${path}`);
  }
  process.exitCode = 1;
} else {
  console.log(
    check
      ? "license copies match"
      : `license copies written: ${String(stale.length)}`,
  );
}
