// Checks that everything meant to be published is ready to be. Publishes
// nothing, and works while `publish = false`.
// Design: docs/rust-release-design.md, section 7.2.
//
//   npm run release:check [-- options]
//     --tag katex-vX.Y.Z  the tag must name the version too
//     --verify            compile the packaged crates (CI only: disk)
//     --out <dir>         keep the .crate files and npm tarballs there
//     --write             rewrite rust/release/files/*.txt from the real lists
//
// It needs the built WASM and guest packages:
//   npm run wasm:build && npx tsc -b --force packages/katex-complete-wasm
//   npm ci    (in rust/crates/tauri-plugin-katex)

import { spawnSync } from "node:child_process";
import {
  copyFileSync,
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { homedir, tmpdir } from "node:os";
import { basename, dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const rust = join(root, "rust");
const targetDir = join(rust, "target");
const listDir = join(rust, "release", "files");
const pluginDir = join(rust, "crates", "tauri-plugin-katex");
const pluginManifest = join(pluginDir, "Cargo.toml");
const wasmPackageDir = join(root, "packages", "katex-complete-wasm");

const MAX_CRATE_BYTES = 1_000_000;
// The publish set (R14). The plugin is a workspace of its own.
const WORKSPACE_CRATES = [
  "katex-complete-catalog",
  "katex-complete",
  "katex-complete-memory",
  "katex-complete-lsp",
];
const PLUGIN = "tauri-plugin-katex-complete";
// The folders that do not have their crate's name.
const CRATE_FOLDERS = {
  "katex-complete-catalog": "katex-catalog",
  "katex-complete-lsp": "katex-lsp",
  [PLUGIN]: basename(pluginDir),
};
const folderOf = (name) => CRATE_FOLDERS[name] ?? name;
const NEVER_PUBLISHED = [
  "katex-complete-cli",
  "katex-complete-wasm",
  "katex-complete-eval",
];
const NPM_DIRS = [wasmPackageDir, pluginDir];
const READMES = [
  ...[...WORKSPACE_CRATES, PLUGIN].map(
    (name) => `rust/crates/${folderOf(name)}/README.md`,
  ),
  "packages/katex-complete-wasm/README.md",
];
const DENIED_DIRS = new Set([
  "fixtures",
  "oracle",
  "eval",
  "tests",
  "benches",
  "examples",
  "golden",
]);

const { values: options } = parseArgs({
  options: {
    tag: { type: "string" },
    out: { type: "string" },
    verify: { type: "boolean", default: false },
    write: { type: "boolean", default: false },
  },
});
const outDir = options.out === undefined ? undefined : resolve(options.out);
if (outDir !== undefined) mkdirSync(outDir, { recursive: true });

const failures = [];
const fail = (message) => failures.push(message);
const readJson = (path) => JSON.parse(readFileSync(path, "utf8"));
const lines = (text) => text.split(/\r?\n/).filter((line) => line !== "");

/** Runs a command; on failure records it and returns `undefined`. */
function run(command, args, { cwd = root, env = process.env } = {}) {
  const result = spawnSync(command, args, {
    cwd,
    env,
    encoding: "utf8",
    maxBuffer: 64 * 1024 * 1024,
  });
  if (result.error === undefined && result.status === 0) {
    return result;
  }
  const output =
    result.error?.message ?? `${result.stdout}\n${result.stderr}`.trim();
  fail(
    `\`${basename(command)} ${args.join(" ")}\` failed:\n${output.split(/\r?\n/).slice(-25).join("\n")}`,
  );
  return undefined;
}

function npm(args, cwd) {
  // On Windows `npm` is a .cmd file, which needs a shell, and a shell would
  // split a path with spaces. So run npm's own script: `npm run` names it, and
  // the standard install has it next to node.
  if (process.platform !== "win32") return run("npm", args, { cwd });
  const named = process.env.npm_execpath;
  const script =
    named !== undefined && basename(named) === "npm-cli.js"
      ? named
      : join(dirname(process.execPath), "node_modules/npm/bin/npm-cli.js");
  return run(process.execPath, [script, ...args], { cwd });
}

function metadata(manifest) {
  const result = run(
    "cargo",
    [
      "metadata",
      "--format-version",
      "1",
      "--no-deps",
      "--manifest-path",
      manifest,
    ],
    { cwd: rust },
  );
  return result === undefined ? [] : JSON.parse(result.stdout).packages;
}

const workspace = metadata(join(rust, "Cargo.toml"));
const plugin = metadata(pluginManifest).filter((p) => p.name === PLUGIN);
const published = [
  ...workspace.filter((p) => WORKSPACE_CRATES.includes(p.name)),
  ...plugin,
];
const version = published.find(
  (p) => p.name === "katex-complete-catalog",
)?.version;

// Set when the crates disagree among themselves: every `cargo --locked` call
// would then fail too and bury the cause.
let cratesDisagree = false;

// 1. One version everywhere.
function checkVersions() {
  const before = failures.length;
  const expect = (what, found, wanted = version) => {
    if (found !== wanted) {
      fail(`version: ${what} is ${found}, expected ${wanted}`);
    }
  };
  if (published.length !== WORKSPACE_CRATES.length + 1) {
    fail("version: not all five published crates were found");
  }
  const names = new Set(published.map((p) => p.name));
  for (const crate of published) {
    expect(crate.name, crate.version);
    for (const dependency of crate.dependencies) {
      // A dev-dependency needs no version: cargo drops it from the package.
      if (names.has(dependency.name) && dependency.kind !== "dev") {
        expect(
          `${crate.name}'s requirement on ${dependency.name}`,
          dependency.req,
          `^${version}`,
        );
      }
    }
  }
  cratesDisagree = failures.length > before;
  for (const folder of NPM_DIRS) {
    const json = readJson(join(folder, "package.json"));
    expect(json.name, json.version);
  }
  const playground = readJson(join(root, "apps/katex-playground/package.json"));
  const wasmName = readJson(join(wasmPackageDir, "package.json")).name;
  expect(
    `the playground's dependency on ${wasmName}`,
    playground.dependencies?.[wasmName],
  );
  if (options.tag !== undefined) {
    expect("the tag", options.tag, `katex-v${version}`);
  }
}

// 2. License copies and the notices of what the .wasm links.
function checkNotices() {
  run(process.execPath, [join(root, "scripts/sync-licenses.mjs"), "--check"]);
  if (cratesDisagree) return;

  const tree = run(
    "cargo",
    [
      "tree",
      "-p",
      "katex-complete-wasm",
      "--target",
      "wasm32-unknown-unknown",
      "-e",
      "normal,no-proc-macro",
      "--prefix",
      "none",
      "--format",
      "{p}",
      "--locked",
    ],
    { cwd: rust },
  );
  const notices = readFileSync(
    join(wasmPackageDir, "THIRD_PARTY_WASM.md"),
    "utf8",
  );
  if (tree === undefined) return;
  const ours = new Set(workspace.map((p) => p.name));
  const linked = new Set();
  for (const line of lines(tree.stdout)) {
    const [name, v] = line.split(" ");
    if (!ours.has(name)) linked.add(`${name} ${v.replace(/^v/, "")}`);
  }
  const headings = new Set(
    Array.from(notices.matchAll(/^## (.+?)\s*$/gm), (match) => match[1]),
  );
  for (const crate of linked) {
    if (!headings.has(crate))
      fail(`THIRD_PARTY_WASM.md: no notice for ${crate}`);
  }
  for (const heading of headings) {
    if (!linked.has(heading)) {
      fail(`THIRD_PARTY_WASM.md: ${heading} is not linked into the .wasm`);
    }
  }
}

function checkList(label, file, actual) {
  const sorted = [...actual].sort();
  for (const path of sorted) {
    const parts = path.split("/");
    const name = parts.pop();
    if (
      parts.some((part) => DENIED_DIRS.has(part)) ||
      /^\.env(\.|$)/.test(name)
    ) {
      fail(`${label}: ${path} must not be published`);
    }
  }
  const listFile = join(listDir, file);
  if (options.write) {
    mkdirSync(listDir, { recursive: true });
    writeFileSync(listFile, `${sorted.join("\n")}\n`);
    return;
  }
  if (!existsSync(listFile)) {
    fail(`${label}: rust/release/files/${file} is missing`);
    return;
  }
  const expected = lines(readFileSync(listFile, "utf8"));
  const added = sorted.filter((path) => !expected.includes(path));
  const gone = expected.filter((path) => !sorted.includes(path));
  if (sorted.join("\n") !== expected.join("\n")) {
    fail(
      `${label}: the file list differs from rust/release/files/${file}` +
        added.map((path) => `\n    + ${path}`).join("") +
        gone.map((path) => `\n    - ${path}`).join(""),
    );
  }
}

// 3 and 4. What each crate would ship.
function checkCrateLists() {
  if (cratesDisagree) return;
  for (const name of [...WORKSPACE_CRATES, PLUGIN]) {
    const where =
      name === PLUGIN ? ["--manifest-path", pluginManifest] : ["-p", name];
    // `--allow-dirty`: the check is for the tree as it is, committed or not.
    const result = run(
      "cargo",
      ["package", "--list", "--allow-dirty", "--locked", ...where],
      { cwd: rust, env: { ...process.env, CARGO_TARGET_DIR: targetDir } },
    );
    if (result !== undefined) {
      checkList(
        name,
        `${name}.txt`,
        lines(result.stdout).map((line) => line.replaceAll("\\", "/")),
      );
    }
  }
}

// 5. Package a copy in which the four workspace crates are publishable: cargo
// resolves a sibling that is not on crates.io only then (F12). The plugin
// depends on a crate that is not there yet, so `--list` is all it gets.
function packageCrates() {
  if (cratesDisagree) return;
  const packageDir = join(targetDir, "package");
  const registry = join(packageDir, "tmp-registry");
  const hadRegistry = existsSync(registry);
  const copy = mkdtempSync(join(tmpdir(), "katex-release-"));
  try {
    for (const file of ["Cargo.toml", "Cargo.lock"]) {
      cpSync(join(rust, file), join(copy, file));
    }
    const skipped = new Set([folderOf(PLUGIN), "target", "node_modules"]);
    cpSync(join(rust, "crates"), join(copy, "crates"), {
      recursive: true,
      filter: (source) => !skipped.has(basename(source)),
    });
    for (const name of WORKSPACE_CRATES) {
      const manifest = join(copy, "crates", folderOf(name), "Cargo.toml");
      const text = readFileSync(manifest, "utf8");
      const flipped = text.replace(
        /^publish(\.workspace)?\s*=\s*(true|false)/m,
        "publish = true",
      );
      if (!/^publish = true/m.test(flipped)) {
        fail(`package: ${name}/Cargo.toml has no publish line to set`);
      }
      writeFileSync(manifest, flipped);
    }
    const result = run(
      "cargo",
      [
        "package",
        ...(options.verify ? [] : ["--no-verify"]),
        "--locked",
        ...WORKSPACE_CRATES.flatMap((name) => ["-p", name]),
      ],
      { cwd: copy, env: { ...process.env, CARGO_TARGET_DIR: targetDir } },
    );
    if (result === undefined) return;
    for (const name of WORKSPACE_CRATES) {
      const file = `${name}-${version}.crate`;
      const path = join(packageDir, file);
      if (!existsSync(path)) {
        fail(`package: cargo wrote no ${file}`);
        continue;
      }
      const { size } = statSync(path);
      console.log(`${file}: ${size.toLocaleString("en-US")} bytes`);
      if (size > MAX_CRATE_BYTES) {
        fail(`package: ${file} is ${size} bytes, over ${MAX_CRATE_BYTES}`);
      }
      if (outDir !== undefined) copyFileSync(path, join(outDir, file));
    }
  } finally {
    const remove = (path) => rmSync(path, { recursive: true, force: true });
    remove(copy);
    for (const name of WORKSPACE_CRATES) {
      const stem = `${name}-${version}`;
      remove(join(packageDir, stem));
      remove(join(packageDir, `${stem}.crate`));
      remove(join(packageDir, "tmp-crate", `${stem}.crate`));
    }
    if (!hadRegistry) remove(registry);
  }
}

// 6. What each npm package would ship.
function checkNpmLists() {
  for (const folder of NPM_DIRS) {
    const { name } = readJson(join(folder, "package.json"));
    const pack =
      outDir === undefined ? ["--dry-run"] : ["--pack-destination", outDir];
    const result = npm(["pack", ...pack, "--json", "--ignore-scripts"], folder);
    if (result === undefined) continue;
    const json = JSON.parse(result.stdout);
    const [entry] = Array.isArray(json) ? json : Object.values(json);
    checkList(
      name,
      `npm-${name.replace(/^@.*\//, "")}.txt`,
      entry.files.map((file) => file.path),
    );
  }
}

// 7. No home folder in the .wasm; its panic paths are the usual way in. Those
// paths also name the crates the standard library brings in, which `cargo tree`
// does not show.
function checkWasm() {
  const file = join(wasmPackageDir, "wasm", "katex_complete_bg.wasm");
  if (!existsSync(file)) {
    fail("wasm: the module is not built; run npm run wasm:build");
    return;
  }
  const wasm = readFileSync(file, "latin1");
  const home = homedir();
  const needles = [home, home.replaceAll("\\", "/")];
  if (
    needles.some((needle) => needle.length > 1 && wasm.includes(needle)) ||
    /\/(home|Users)\/[\w.-]+\/|[A-Za-z]:[\\/]Users[\\/]/.test(wasm)
  ) {
    fail("wasm: the module holds a home folder path");
  }
  const notices = readFileSync(
    join(wasmPackageDir, "THIRD_PARTY_WASM.md"),
    "utf8",
  );
  const linked = wasm.matchAll(
    /\/cargo\/registry\/[0-9a-f]+\/([\w-]+?)-\d+\./g,
  );
  for (const name of new Set(Array.from(linked, (match) => match[1]))) {
    if (!new RegExp(`^###? ${name}\\b`, "m").test(notices)) {
      fail(`THIRD_PARTY_WASM.md: no notice for ${name}, which the .wasm links`);
    }
  }
}

// 8. Relative links break on crates.io, docs.rs and npm.
function checkReadmes() {
  for (const readme of READMES) {
    const text = readFileSync(join(root, readme), "utf8");
    const prose = text
      .replace(/^ {0,3}(```|~~~)[\s\S]*?^ {0,3}\1.*$/gm, "")
      .replace(/`[^`\n]*`/g, "");
    const targets = prose.matchAll(
      /\]\(\s*<?([^)\s>]+)|^ {0,3}\[[^\]]+\]:\s*<?([^\s>]+)|\b(?:href|src)=["']([^"']+)/gm,
    );
    for (const match of targets) {
      const link = match[1] ?? match[2] ?? match[3];
      if (!/^(https?:|mailto:|#)/.test(link)) {
        fail(`${readme}: relative link ${link}`);
      }
    }
    if (!/not\s+affiliated/i.test(text)) {
      fail(`${readme}: does not say "not affiliated"`);
    }
    if (/name\s+is\s+a\s+placeholder/i.test(text)) {
      fail(`${readme}: calls the chosen name a placeholder`);
    }
  }
}

// 9. The CLI, WASM and eval crates can never be published.
function checkUnpublishable() {
  for (const name of NEVER_PUBLISHED) {
    const crate = workspace.find((p) => p.name === name);
    // `[]` is `publish = false`; `null` is "any registry".
    if (crate === undefined || crate.publish?.length !== 0) {
      fail(`publish: ${name} must have publish = false`);
    }
  }
  const manifest = readFileSync(join(rust, "Cargo.toml"), "utf8");
  const section = manifest.split(/^\[workspace\.package\]\s*$/m)[1] ?? "";
  if (/^publish\s*=\s*true/m.test(section.split(/^\[/m)[0])) {
    fail("publish: [workspace.package] must not set publish = true");
  }
}

for (const check of [
  checkVersions,
  checkNotices,
  checkCrateLists,
  packageCrates,
  checkNpmLists,
  checkWasm,
  checkReadmes,
  checkUnpublishable,
]) {
  try {
    check();
  } catch (error) {
    fail(`${check.name}: ${error.message}`);
  }
}

if (failures.length > 0) {
  console.error("release check failed");
  if (cratesDisagree) {
    fail("the cargo checks were skipped until the crate versions agree");
  }
  for (const failure of failures) {
    console.error(`- ${failure}`);
  }
  process.exitCode = 1;
} else {
  console.log(`release check passed: version ${version}`);
}
