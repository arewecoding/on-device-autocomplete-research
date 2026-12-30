// Publishes the release, one package per run of the release workflow's step, so
// that each step holds only its own token. The steps that compile are in a job
// of their own: steps of one job share a machine, and a build script could
// reach the tokens of the later ones.
// Design: docs/rust-release-design.md, sections 7.5 and R18.
//
//   node scripts/release-publish.mjs
//       prints the plan; touches no registry
//   node scripts/release-publish.mjs --execute --only <crate>
//       publishes one crate. A version already on
//       the registry is skipped if its checksum is ours, and fails otherwise.
//   node scripts/release-publish.mjs --execute --only <package> --npm --artifacts <dir>
//       publishes one npm package from its tarball in <dir>
//   node scripts/release-publish.mjs --execute --only tauri-plugin-katex-complete --prepare
//       compiles the plugin's package (no token, no OIDC), after the core is
//       uploaded
//
// Nothing is compiled and no package script runs while a token is present.
// `--execute` works only in the workflow, on a pushed katex-v* tag.

import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const rust = join(root, "rust");
const pluginDir = join(rust, "crates", "tauri-plugin-katex");
const pluginManifest = join(pluginDir, "Cargo.toml");
const targetDir = join(rust, "target");
const PLUGIN = "tauri-plugin-katex-complete";
const CORE = "katex-complete";

const { values: options } = parseArgs({
  options: {
    execute: { type: "boolean", default: false },
    prepare: { type: "boolean", default: false },
    only: { type: "string" },
    // `katex-complete` is a crate and an npm package: this picks the latter.
    npm: { type: "boolean", default: false },
    artifacts: { type: "string" },
  },
});

function fail(message) {
  console.error(`release publish: ${message}`);
  process.exit(1);
}

const readJson = (path) => JSON.parse(readFileSync(path, "utf8"));
const lines = (text) => text.split(/\r?\n/).filter((line) => line !== "");

function run(command, args, extra = {}) {
  const result = spawnSync(command, args, {
    cwd: rust,
    stdio: "inherit",
    encoding: "utf8",
    ...extra,
  });
  if (result.error !== undefined || result.status !== 0) {
    const reason = result.error?.message ?? `exit ${result.status}`;
    fail(`\`${command} ${args.join(" ")}\` failed (${reason})`);
  }
  return result.stdout;
}

function crateVersion(name, manifest) {
  const json = run(
    "cargo",
    [
      "metadata",
      "--format-version",
      "1",
      "--no-deps",
      "--manifest-path",
      manifest,
    ],
    { stdio: "pipe", maxBuffer: 64 * 1024 * 1024 },
  );
  const found = JSON.parse(json).packages.find((p) => p.name === name);
  return found?.version ?? fail(`no crate ${name} in ${manifest}`);
}

// The publish order: a package goes after what it depends on.
const crates = [
  "katex-complete-catalog",
  CORE,
  "katex-complete-memory",
  "katex-complete-lsp",
  PLUGIN,
].map((name) => ({
  kind: "crate",
  name,
  version: crateVersion(
    name,
    name === PLUGIN ? pluginManifest : join(rust, "Cargo.toml"),
  ),
  where: name === PLUGIN ? ["--manifest-path", pluginManifest] : ["-p", name],
}));
const cargoArgs = (p) => ["publish", "--no-verify", "--locked", ...p.where];
const tarballs = [join(root, "packages", "katex-complete-wasm"), pluginDir].map(
  (folder) => {
    const { name, version } = readJson(join(folder, "package.json"));
    const stem = name.replace(/^@/, "").replace("/", "-");
    return { kind: "npm", name, version, file: `${stem}-${version}.tgz` };
  },
);
let packages = [...crates, ...tarballs];
if (options.only !== undefined) {
  const kind = options.npm ? "npm" : "crate";
  packages = packages.filter((p) => p.name === options.only && p.kind === kind);
  if (packages.length === 0) fail(`no ${kind} ${options.only}`);
}
if (options.prepare && options.only !== PLUGIN) {
  fail(`--prepare is for --only ${PLUGIN}`);
}

const PUBLISH_FLAGS = [
  "--ignore-scripts",
  "--provenance",
  "--access",
  "public",
];

function printPlan() {
  console.log("plan (nothing is published without --execute):");
  let step = 0;
  const line = (p, token, what) => {
    step += 1;
    console.log(`${step}. ${p.name} ${p.version} [${token}] ${what}`);
  };
  for (const p of packages) {
    if (p.name === PLUGIN) {
      line(
        p,
        "no token",
        `wait for ${CORE} in the index, cargo package -p ${PLUGIN} (compiles), compare its file list`,
      );
    }
    if (p.kind === "crate") {
      line(
        p,
        "CARGO_REGISTRY_TOKEN",
        `cargo ${cargoArgs(p).join(" ").replace(pluginManifest, "<plugin>/Cargo.toml")}`,
      );
    } else {
      line(p, "NPM_TOKEN", `npm publish ${p.file} ${PUBLISH_FLAGS.join(" ")}`);
    }
  }
  console.log(
    "A version already on its registry is skipped if its checksum is ours.",
  );
}

/**
 * The registry's checksum of this version, or `undefined` if it has none.
 * Anything but yes or no stops the run.
 */
async function registryChecksum({ kind, name, version }) {
  const url =
    kind === "crate"
      ? `https://index.crates.io/${name.slice(0, 2)}/${name.slice(2, 4)}/${name}`
      : `https://registry.npmjs.org/${name.replace("/", "%2f")}/${version}`;
  const response = await fetch(url, {
    headers: { "user-agent": "katex-release-publish" },
    signal: AbortSignal.timeout(60_000),
  });
  if (response.status === 404) return undefined;
  if (!response.ok) fail(`${url}: HTTP ${response.status}`);
  let checksum;
  if (kind === "npm") {
    checksum = (await response.json()).dist?.integrity;
  } else {
    const entry = lines(await response.text())
      .map((line) => JSON.parse(line))
      .find((line) => line.vers === version);
    if (entry === undefined) return undefined;
    checksum = entry.cksum;
  }
  return checksum ?? fail(`${url}: no checksum for ${version}`);
}

function checkedTarball(p) {
  if (options.artifacts === undefined) fail("npm needs --artifacts <dir>");
  const tarball = resolve(options.artifacts, p.file);
  if (!existsSync(tarball)) fail(`no checked tarball ${tarball}`);
  return tarball;
}

/**
 * The checksum of what we would upload. A crate is packaged from this checkout,
 * as `cargo publish` does it; `--no-verify` compiles nothing. (The .crate files
 * of the check job come from a copy without git, so their bytes differ.)
 */
function ownChecksum(p) {
  if (p.kind === "npm") {
    const bytes = readFileSync(checkedTarball(p));
    return `sha512-${createHash("sha512").update(bytes).digest("base64")}`;
  }
  run("cargo", ["package", "--no-verify", "--locked", ...p.where], {
    env: { ...process.env, CARGO_TARGET_DIR: targetDir },
  });
  const file = join(targetDir, "package", `${p.name}-${p.version}.crate`);
  return createHash("sha256").update(readFileSync(file)).digest("hex");
}

/**
 * Whether our package is on the registry. The same version with other bytes is
 * someone else's, or not what was checked: that stops the run.
 */
async function isPublished(p) {
  const found = await registryChecksum(p);
  if (found === undefined) return false;
  if (found !== ownChecksum(p)) {
    fail(
      `${p.name} ${p.version} is on the registry with another checksum: ` +
        "check who owns it before anything else is published",
    );
  }
  return true;
}

async function preparePlugin(plugin) {
  // The last one is there when the job has `id-token: write`, which Trusted
  // Publishing turns into a publish token.
  const held = [
    "CARGO_REGISTRY_TOKEN",
    "NPM_TOKEN",
    "NODE_AUTH_TOKEN",
    "ACTIONS_ID_TOKEN_REQUEST_TOKEN",
  ].filter((name) => process.env[name]);
  if (held.length > 0) fail(`--prepare compiles: unset ${held.join(", ")}`);

  const core = crates.find((p) => p.name === CORE);
  for (let attempt = 1; !(await isPublished(core)); attempt += 1) {
    if (attempt === 20) fail(`${CORE} ${core.version} is not in the index`);
    await new Promise((done) => setTimeout(done, 15_000));
  }
  const where = ["--locked", "--manifest-path", pluginManifest];
  run("cargo", ["package", ...where]);
  const listed = lines(
    run("cargo", ["package", "--list", ...where], { stdio: "pipe" }),
  )
    .map((line) => line.replaceAll("\\", "/"))
    .sort();
  const committed = lines(
    readFileSync(join(rust, "release", "files", `${PLUGIN}.txt`), "utf8"),
  );
  if (listed.join("\n") !== committed.join("\n")) {
    fail(`${plugin.name}: its file list differs from the committed one`);
  }
}

function publish(p) {
  if (p.kind === "crate") {
    run("cargo", cargoArgs(p));
    return;
  }
  run("npm", ["publish", checkedTarball(p), ...PUBLISH_FLAGS]);
}

if (!options.execute) {
  printPlan();
} else {
  const { GITHUB_ACTIONS, GITHUB_EVENT_NAME, GITHUB_REF } = process.env;
  if (options.only === undefined) fail("--execute needs --only <package>");
  const [p] = packages;
  if (
    GITHUB_ACTIONS !== "true" ||
    GITHUB_EVENT_NAME !== "push" ||
    GITHUB_REF !== `refs/tags/katex-v${p.version}`
  ) {
    fail(`--execute runs only in the workflow, on the tag katex-v${p.version}`);
  }
  if (await isPublished(p)) {
    console.log(`${p.name} ${p.version} is on the registry already: skipped`);
  } else if (options.prepare) {
    await preparePlugin(p);
  } else {
    publish(p);
  }
}
