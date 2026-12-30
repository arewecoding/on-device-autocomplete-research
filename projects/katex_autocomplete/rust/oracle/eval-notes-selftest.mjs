// The canary test of eval-notes.mjs: runs it on made-up notes in a temporary
// folder and fails if anything from them reaches its output, or if it writes a
// file. It needs cargo, and not KATEX_NOTES_DIR.
// Usage: node rust/oracle/eval-notes-selftest.mjs
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import {
  mkdirSync,
  mkdtempSync,
  readdirSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const script = fileURLToPath(new URL("eval-notes.mjs", import.meta.url));
const projectRoot = fileURLToPath(new URL("../../", import.meta.url));
const CANARY = "Zqxcanary";
const STEPS = ["cut", "run", "score", "simulate"];

const gitStatus = () =>
  execFileSync("git", ["status", "--porcelain", "--untracked-files=all"], {
    cwd: projectRoot,
    encoding: "utf8",
  });

const CLASS =
  "P0|P1|P2|P3|ENV0|ENV1|ENV2|END|CLOSE|NOCLOSE|SCRIPT|DELIM|CMD|CHAR";

// Every line that eval-notes.mjs may print: fixed text and digits. A line that
// quotes anything of the notes matches none, canary or not.
const STDOUT_LINES = [
  /^$/,
  /^eval notes run skipped: KATEX_NOTES_DIR is not set$/,
  /^TEST SWITCH SET \(KATEX_NOTES_TEST_\*\): this is not a real run$/,
  /^notes: \d+ Markdown files read, \d+ not UTF-8, \d+ unreadable$/,
  /^folder filter: (none|one folder)$/,
  /^formulas: \d+ occurrences \(\d+ empty, \d+ too long, \d+ repeated, \d+ rejected by KaTeX left out\), \d+ kept$/,
  /^no formulas: nothing to evaluate$/,
  /^cases: \d+$/,
  /^class +cases +offered +hit1 +hit5 +structure1 +useful1 +falseClose +closeHit +preselect +preWrong +malformed +saved +invalid +unclosable$/,
  new RegExp(`^(${CLASS}|total)( +\\d+){14}$`),
  /^simulation: \d+ test formulas, \d+ characters, \d+ keys, \d+ malformed$/,
  /^safety \(all must be 0\): invalid \d+, panics 0$/,
  /^evaluation failed in step (cut|run|score|simulate) \(exit status (\d+|none), its output is dropped\)$/,
  /^panic at row \d+$/,
  /^to see whether it builds: cargo build --release -p katex-complete-eval$/,
];
const STDERR_LINES = [
  /^$/,
  /^eval notes run failed: [A-Za-z]+( [A-Z_]+)?$/,
  /^usage: node rust\/oracle\/eval-notes\.mjs \[--folder NAME\]$/,
  /^no Markdown files in the folder given to --folder$/,
];

/** Runs eval-notes.mjs and fails on any output that is not a fixed line. */
function run(env, args = [], node = []) {
  const clean = Object.fromEntries(
    Object.entries(process.env).filter(
      ([name]) => !name.toUpperCase().startsWith("KATEX_NOTES"),
    ),
  );
  const result = spawnSync(process.execPath, [...node, script, ...args], {
    cwd: projectRoot,
    env: { ...clean, ...env },
    encoding: "utf8",
  });
  for (const stream of [result.stdout, result.stderr]) {
    assert.ok(
      !stream.toLowerCase().includes(CANARY.toLowerCase()),
      "the canary reached the output",
    );
  }
  for (const [stream, allowed] of [
    [result.stdout, STDOUT_LINES],
    [result.stderr, STDERR_LINES],
  ]) {
    for (const line of stream.split(/\r?\n/)) {
      assert.ok(
        allowed.some((pattern) => pattern.test(line)),
        `not a fixed line: ${line}`,
      );
    }
  }
  return result;
}

/** The exit status, with the output, which is free of the canary. */
function expectStatus(result, status) {
  assert.equal(result.status, status, `${result.stdout}${result.stderr}`);
  return result.stdout + result.stderr;
}

/** The rows of the table, by class, each as its numbers by column. */
function table(output) {
  const lines = output.split("\n");
  const start = lines.findIndex((line) => line.startsWith("class "));
  assert.ok(start >= 0, "no table");
  const columns = lines[start].trim().split(/\s+/).slice(1);
  return new Map(
    lines.slice(start + 1, start + 16).map((line) => {
      const [name, ...numbers] = line.trim().split(/\s+/);
      const row = columns.map((column, i) => [column, Number(numbers[i])]);
      return [name, Object.fromEntries(row)];
    }),
  );
}

// Formulas with a canary in a letter run, one of each kind that is left out,
// and one that two files share.
const SHARED = `\\frac{\\text{${CANARY}}}{b} + \\sqrt{x^{2}}`;
const FIRST = `# Notes

Shared $${SHARED}$, a sum $\\sum_{i=1}^{n} \\alpha_i \\text{${CANARY}}$.

$$
f(x) = \\begin{cases} \\text{${CANARY}} & x > 0 \\\\ \\left( \\beta \\right)^2 \\end{cases}
$$

Unknown $\\${CANARY} + x$, empty $$ $$, integral $\\int_0^1 \\gamma(t)\\,dt$.

KaTeX writes these to the console: $\\message{${CANARY}}x$, $\\show\\${CANARY} y$.
`;
const SECOND = `Again $${SHARED}$ and $\\lim_{n \\to \\infty} \\frac{1}{n} = 0$.

Also $\\vec{v} \\cdot \\vec{w} \\le \\lVert v \\rVert \\, \\lVert w \\rVert$.

Long $${"x+".repeat(501)}\\text{${CANARY}}$.
`;

const before = gitStatus();
const scratch = mkdtempSync(join(tmpdir(), "katex-eval-notes-"));
try {
  const notes = join(scratch, "notes");
  mkdirSync(join(notes, `${CANARY}-folder`), { recursive: true });
  mkdirSync(join(notes, "clean"));
  writeFileSync(join(notes, `${CANARY}-folder`, `${CANARY}.md`), FIRST);
  writeFileSync(join(notes, "clean", `${CANARY}.md`), SECOND);
  // Not UTF-8: a lone continuation byte.
  writeFileSync(
    join(notes, "clean", "broken.md"),
    Buffer.concat([
      Buffer.from(`$${CANARY} `),
      Buffer.from([0x80]),
      Buffer.from("$\n"),
    ]),
  );
  const listing = () => readdirSync(scratch, { recursive: true }).sort();
  const written = listing();
  // This run takes no report: the variable of notes.mjs is ignored.
  const env = {
    KATEX_NOTES_DIR: notes,
    KATEX_NOTES_REPORT: join(scratch, "report.txt"),
  };

  assert.match(expectStatus(run({}), 0), /skipped/);

  // The real evaluation.
  const full = expectStatus(run(env), 0);
  assert.match(full, /2 Markdown files read, 1 not UTF-8, 0 unreadable/);
  assert.match(
    full,
    /^formulas: 12 occurrences \(1 empty, 1 too long, 1 repeated, 1 rejected by KaTeX left out\), 8 kept$/m,
  );
  assert.match(full, /^safety \(all must be 0\): invalid 0, panics 0$/m);
  assert.doesNotMatch(full, /TEST SWITCH/);
  const rows = table(full);
  const total = rows.get("total");
  rows.delete("total");
  assert.equal(rows.size, 14);
  for (const [column, value] of Object.entries(total)) {
    const sum = [...rows.values()].reduce((n, row) => n + row[column], 0);
    assert.equal(sum, value, column);
  }
  assert.ok(total.cases > 0 && total.hit1 > 0 && total.saved > 0);
  assert.match(full, new RegExp(`^cases: ${total.cases}$`, "m"));
  const [, formulas, chars, keys] =
    /^simulation: (\d+) test formulas, (\d+) characters, (\d+) keys, 0 malformed$/m.exec(
      full,
    );
  assert.ok(Number(formulas) > 0 && Number(keys) > 0);
  assert.ok(Number(keys) < Number(chars));

  // One folder.
  assert.match(
    expectStatus(run(env, ["--folder", "clean"]), 0),
    /^formulas: 4 occurrences \(0 empty, 1 too long, 0 repeated, 0 rejected by KaTeX left out\), 3 kept$/m,
  );
  assert.match(
    expectStatus(run(env, ["--folder", `${CANARY}-absent`]), 1),
    /no Markdown files in the folder/,
  );
  assert.match(expectStatus(run(env, [`--${CANARY}`]), 1), /^usage: /m);

  // A step that panics and quotes its input.
  for (const step of STEPS) {
    const crashed = expectStatus(
      run({ ...env, KATEX_NOTES_TEST_CRASH: step }),
      1,
    );
    assert.match(
      crashed,
      new RegExp(`^evaluation failed in step ${step} \\(exit status 101,`, "m"),
    );
    assert.match(crashed, /^panic at row 1$/m);
    assert.match(crashed, /^TEST SWITCH SET/m);
    assert.doesNotMatch(crashed, /^safety/m);
  }

  // Forged lines: a step that quotes its input in every string it writes.
  const forged = (forge, status) =>
    expectStatus(run({ ...env, KATEX_NOTES_TEST_FORGE: forge }), status);
  const valid = forged("valid", 0);
  assert.match(valid, /^safety \(all must be 0\): invalid 0, panics 0$/m);
  assert.match(valid, /^TEST SWITCH SET/m);
  assert.equal(table(valid).get("total").unclosable, 1);
  // An edit that KaTeX refuses, and quotes in its error.
  const invalid = forged("invalid", 1);
  assert.match(invalid, /^safety \(all must be 0\): invalid 1, panics 0$/m);
  assert.equal(table(invalid).get("P0").invalid, 1);
  // A malformed line, a value of the wrong type or a line that is no row.
  for (const mode of ["malformed", "type", "extra"]) {
    for (const step of STEPS) {
      const output = forged(`${mode}:${step}`, 1);
      assert.match(
        output,
        new RegExp(`^evaluation failed in step ${step} \\(exit status 0,`, "m"),
        `${mode}:${step}`,
      );
      assert.doesNotMatch(output, /^safety/m);
    }
  }

  // Errors that nothing catches.
  for (const raise of [
    `throw new Error("${CANARY}")`,
    `Promise.reject(new Error("${CANARY}"))`,
  ]) {
    const preload = `data:text/javascript,setImmediate(()=>{${raise}})`;
    const result = run({}, [], ["--import", preload]);
    assert.match(expectStatus(result, 1), /^eval notes run failed: Error$/m);
  }

  // An error whose name and code are taken from the input.
  const named = `throw { name: "${CANARY}", code: "${CANARY.toUpperCase()}" }`;
  const preload = `data:text/javascript,setImmediate(()=>{${named}})`;
  assert.match(
    expectStatus(run({}, [], ["--import", preload]), 1),
    /^eval notes run failed: Error$/m,
  );

  // A missing folder: the message of the file system error holds its path.
  const missing = expectStatus(
    run({ KATEX_NOTES_DIR: join(scratch, CANARY) }),
    1,
  );
  assert.match(missing, /eval notes run failed: Error ENOENT/);

  assert.deepEqual(listing(), written, "a file was written");
} finally {
  rmSync(scratch, { recursive: true, force: true });
}
assert.equal(gitStatus(), before, "git status changed");
process.stdout.write("eval notes self-test passed\n");
