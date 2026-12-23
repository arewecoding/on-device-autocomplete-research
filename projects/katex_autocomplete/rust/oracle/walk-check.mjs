// Runs the seeded random walk (`examples/walk.rs`, release) under both strict
// settings and both display modes, and renders every completion it makes with
// check-prefixes.mjs. A shell pipeline would hide a walk that dies halfway, so
// this script checks the exit status of both programs.
// Usage: node rust/oracle/walk-check.mjs [--steps=N] [--seeds=1,2]
import { spawn, spawnSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

const { values } = parseArgs({
  options: {
    steps: { type: "string", default: "8000" },
    seeds: { type: "string", default: "1,2,3" },
  },
});

const root = fileURLToPath(new URL("../../", import.meta.url));
const manifest = ["--manifest-path", "rust/Cargo.toml", "-p", "katex-complete"];
const cargo = ["run", "--release", "--quiet", ...manifest, "--example", "walk"];

const build = spawnSync(
  "cargo",
  ["build", "--release", "--quiet", ...manifest, "--example", "walk"],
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

const started = Date.now();
let failed = 0;
for (const strict of ["--strict=error", "--strict=default"]) {
  for (const display of [false, true]) {
    for (const seed of values.seeds.split(",")) {
      const flags = [strict, "--seed", seed, "--steps", values.steps];
      if (display) {
        flags.push("--display");
      }
      console.log(`walk ${flags.join(" ")}`);
      const walk = spawn("cargo", [...cargo, "--", ...flags], {
        cwd: root,
        stdio: ["ignore", "pipe", "inherit"],
      });
      const check = spawn(
        process.execPath,
        ["rust/oracle/check-prefixes.mjs", strict],
        { cwd: root, stdio: ["pipe", "inherit", "inherit"] },
      );
      // The checker may die first; its exit status reports that.
      check.stdin.on("error", () => {});
      walk.stdout.pipe(check.stdin);
      const codes = await Promise.all([exit(walk), exit(check)]);
      if (codes.some((code) => code !== 0)) {
        console.error(`failed: walk exit ${codes[0]}, check ${codes[1]}`);
        failed += 1;
      }
    }
  }
}

const seconds = ((Date.now() - started) / 1000).toFixed(1);
console.log(`${failed} walks failed, ${seconds} s`);
process.exitCode = failed > 0 ? 1 : 0;
