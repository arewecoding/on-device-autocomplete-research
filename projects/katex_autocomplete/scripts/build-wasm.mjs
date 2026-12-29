// Builds rust/crates/katex-complete-wasm with wasm-pack into
// packages/katex-complete-wasm/wasm and holds it to a size budget.
// Design: docs/rust-wasm-design.md, section 6. Runs from any folder.

import { spawnSync } from "node:child_process";
import { readFileSync, rmSync } from "node:fs";
import { homedir } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { gzipSync } from "node:zlib";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const crate = join(root, "rust", "crates", "katex-complete-wasm");
const outDir = join(root, "packages", "katex-complete-wasm", "wasm");
const wasmFile = join(outDir, "katex_complete_bg.wasm");

const TARGET = "wasm32-unknown-unknown";
const MAX_RAW_BYTES = 850_000;
const MAX_GZIP_BYTES = 285_000;
const INSTALL_WASM_PACK = "cargo install wasm-pack --version 0.14.0 --locked";
const LINKER_HINT =
  "On Windows, if the error names link.exe, run this from PowerShell: " +
  "Git Bash's link.exe shadows the MSVC linker.";

function fail(message, status = 1) {
  console.error(`build-wasm: ${message}`);
  process.exit(status);
}

/** The output of a tool that must be installed. */
function probe(command, args, install) {
  const result = spawnSync(command, args, { cwd: crate, encoding: "utf8" });
  if (result.error !== undefined || result.status !== 0) {
    const reason = result.error?.message ?? result.stderr.trim();
    fail(`cannot run ${command}: ${reason}\nInstall it with: ${install}`);
  }
  return result.stdout;
}

probe("cargo", ["--version"], "https://rustup.rs");

const version = probe("wasm-pack", ["--version"], INSTALL_WASM_PACK).trim();
if (!/^wasm-pack 0\.14\./.test(version)) {
  fail(
    `found ${version}, need 0.14.x\n` +
      `Install it with: ${INSTALL_WASM_PACK} --force`,
  );
}

const addTarget = `rustup target add ${TARGET}`;
const targets = probe("rustup", ["target", "list", "--installed"], addTarget);
if (!targets.split(/\r?\n/).includes(TARGET)) {
  fail(`the ${TARGET} target is missing\nInstall it with: ${addTarget}`);
}

// Panic messages keep the source paths of dependencies, which would put the
// builder's home folder, and so the user name, into the .wasm. The encoded
// form of RUSTFLAGS allows spaces in a path; a later remap wins.
const rustflags =
  process.env.CARGO_ENCODED_RUSTFLAGS?.split("\x1f") ??
  process.env.RUSTFLAGS?.split(" ") ??
  [];
for (const [from, to] of [
  [homedir(), "~"],
  [process.env.CARGO_HOME, "/cargo"],
  [process.env.RUSTUP_HOME, "/rustup"],
]) {
  if (from) rustflags.push(`--remap-path-prefix=${from}=${to}`);
}
const env = {
  ...process.env,
  CARGO_ENCODED_RUSTFLAGS: rustflags.filter(Boolean).join("\x1f"),
};

const started = performance.now();
// The output is passed through: wasm-bindgen's warning about the missing
// target_features section is expected (the profile strips it).
const build = spawnSync(
  "wasm-pack",
  [
    "build",
    crate,
    "--target",
    "web",
    "--profile",
    "wasm",
    "--no-opt",
    "--no-pack",
    "--out-dir",
    outDir,
    "--out-name",
    "katex_complete",
    "--",
    "--locked",
  ],
  { cwd: root, env, stdio: "inherit" },
);
if (build.error !== undefined || build.status !== 0) {
  const reason = build.error?.message ?? `exit ${build.status ?? build.signal}`;
  const hint = process.platform === "win32" ? `\n${LINKER_HINT}` : "";
  fail(`wasm-pack failed (${reason})${hint}`, build.status || 1);
}

// wasm-pack ignores its whole output folder, which would leave the .wasm out
// of `npm pack`. The package's own .gitignore lists /wasm/.
rmSync(join(outDir, ".gitignore"), { force: true });

const bytes = readFileSync(wasmFile);
const gzip = gzipSync(bytes, { level: 9 }).length;
const seconds = ((performance.now() - started) / 1000).toFixed(1);
const size = (actual, max) =>
  `${actual.toLocaleString("en-US")} of ${max.toLocaleString("en-US")} bytes`;

console.log(
  `build-wasm: katex_complete_bg.wasm raw ${size(bytes.length, MAX_RAW_BYTES)}, ` +
    `gzip ${size(gzip, MAX_GZIP_BYTES)}; built in ${seconds} s`,
);
if (bytes.length > MAX_RAW_BYTES || gzip > MAX_GZIP_BYTES) {
  fail(
    "over the size budget (docs/rust-wasm-design.md, section 6). " +
      "Find what grew before raising it.",
  );
}
