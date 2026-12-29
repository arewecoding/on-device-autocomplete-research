// Runs the prefix gate (`examples/prefixes.rs`, release) under both strict
// settings and renders every completion it writes with check-prefixes.mjs. A
// shell pipeline would hide a producer that dies halfway, so this script checks
// the exit status of both programs.
// Usage: node rust/oracle/prefix-check.mjs
import { spawn, spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL("../../", import.meta.url));
const manifest = ["--manifest-path", "rust/Cargo.toml", "-p", "katex-complete"];
const inputs = ["rust/fixtures/corpus.jsonl", "rust/fixtures/grammar"];

const build = spawnSync(
  "cargo",
  ["build", "--release", "--quiet", ...manifest, "--example", "prefixes"],
  { cwd: root, stdio: "inherit" },
);
if (build.status !== 0) {
  process.exit(1);
}

/** Resolves with the exit code, or 1 for a program that did not exit. */
const exit = (child) =>
  new Promise((resolve) => {
    child.on("error", (error) => {
      console.error(error.message);
      resolve(1);
    });
    child.on("close", (code) => resolve(code ?? 1));
  });

let failed = 0;
for (const strict of ["--strict=error", "--strict=default"]) {
  const producer = spawn(
    "cargo",
    [
      "run",
      "--release",
      "--quiet",
      ...manifest,
      "--example",
      "prefixes",
      "--",
      strict,
      ...inputs,
    ],
    { cwd: root, stdio: ["ignore", "pipe", "inherit"] },
  );
  const check = spawn(
    process.execPath,
    ["rust/oracle/check-prefixes.mjs", strict],
    { cwd: root, stdio: ["pipe", "inherit", "inherit"] },
  );
  // The checker may die first; its exit status reports that.
  check.stdin.on("error", () => {});
  producer.stdout.pipe(check.stdin);
  const codes = await Promise.all([exit(producer), exit(check)]);
  if (codes.some((code) => code !== 0)) {
    console.error(
      `${strict} failed: producer exit ${codes[0]}, check ${codes[1]}`,
    );
    failed += 1;
  }
}

process.exitCode = failed > 0 ? 1 : 0;
