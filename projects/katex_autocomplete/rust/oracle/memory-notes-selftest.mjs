// The canary test of memory-notes.mjs: runs it on made-up notes in a temporary
// folder and fails if anything from them reaches its output, or if it writes a
// file. It needs cargo, and not KATEX_NOTES_DIR.
// Usage: node rust/oracle/memory-notes-selftest.mjs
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

const script = fileURLToPath(new URL("memory-notes.mjs", import.meta.url));
const projectRoot = fileURLToPath(new URL("../../", import.meta.url));
const CANARY = "Zqxcanary";

const gitStatus = () =>
  execFileSync("git", ["status", "--porcelain", "--untracked-files=all"], {
    cwd: projectRoot,
    encoding: "utf8",
  });

// Every line that memory-notes.mjs may print: fixed text and digits. A line
// that quotes anything of the notes matches none, canary or not.
const STDOUT_LINES = [
  /^$/,
  /^memory run skipped: KATEX_NOTES_DIR is not set$/,
  /^TEST SWITCH SET \(KATEX_NOTES_TEST_\*\): this is not a real run$/,
  /^notes: \d+ Markdown files read, \d+ not UTF-8, \d+ unreadable$/,
  /^folder filter: (none|one folder)$/,
  /^no formulas: nothing to evaluate$/,
  /^evaluation failed \(exit status (\d+|none), its output is dropped\)$/,
  /^panic at row \d+$/,
  /^to see whether it builds: cargo build --release -p katex-complete-memory --example memory_eval$/,
  /^formulas: \d+ occurrences \(\d+ empty left out\), \d+ distinct spellings, \d+ distinct keys$/,
  /^dropping braces around a single token would merge \d+ more keys$/,
  /^memory: \d+ stored; ingest, per formula and file: added \d+, too_long \d+, too_short \d+, comment \d+, definition \d+, over_capacity \d+$/,
  /^ceilings, in occurrences: formula-out \d+ \(\d+ seen once\), file-out \d+$/,
  /^== (formula-out|file-out), (inline|display), (automatic|invoked)$/,
  /^ +k +eligible +candidate +hit first +hit in 3 +wrong only +saved first +saved in 3$/,
  /^ +(2|4|8|12|20)( +\d+){7}$/,
  /^time: ingest \d+ us; \d+ completions, \d+ errors, p50 \d+ us, p90 \d+ us, p99 \d+ us, max \d+ us$/,
  /^safety \(all must be 0\): unsafe_check \d+, unsafe_key \d+, unsafe_preselect \d+, panics \d+$/,
];
const STDERR_LINES = [
  /^$/,
  /^memory run failed: [A-Za-z]+( [A-Z_]+)?$/,
  /^usage: node rust\/oracle\/memory-notes\.mjs \[--folder NAME\]$/,
  /^no Markdown files in the folder given to --folder$/,
];

/** Runs memory-notes.mjs and fails on any output that is not a fixed line. */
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

/** The seven numbers of each row of one table of the output, by `k`. */
function table(output, title) {
  const lines = output.split("\n");
  const start = lines.indexOf(`== ${title}`);
  assert.ok(start >= 0, `no table ${title}`);
  return new Map(
    lines.slice(start + 2, start + 7).map((line) => {
      const [k, ...numbers] = line.trim().split(/\s+/).map(Number);
      return [k, numbers];
    }),
  );
}

// One formula in both files, one in two spellings that differ by a brace, one
// in one file only, and one of each kind that is not kept.
const SHARED = `\\text{${CANARY}} + a^2 = b`;
const FIRST = `# Notes

Shared $${SHARED}$, alone $\\mathrm{${CANARY}} - c = d$.

$$
\\int_0^1 x^{2} \\, dx = \\frac{1}{3}
$$

Short $x^2$, a comment $a + b + c + d % ${CANARY}$,
a definition $\\def\\${CANARY}{1} x + y + z$, unknown $\\${CANARY} + x + y + z$.
`;
const SECOND = `Again $${SHARED}$ and $$ $$

$$
\\int_0^1 x^2 \\, dx = \\frac{1}{3}
$$

Long $${"x+".repeat(1001)}y$.
`;

const before = gitStatus();
const scratch = mkdtempSync(join(tmpdir(), "katex-memory-notes-"));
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
    /^formulas: 10 occurrences \(1 empty left out\), 9 distinct spellings, 9 distinct keys$/m,
  );
  assert.match(full, /would merge 1 more keys$/m);
  assert.match(
    full,
    /^memory: 5 stored; ingest, per formula and file: added 5, too_long 1, too_short 1, comment 1, definition 1, over_capacity 0$/m,
  );
  assert.match(
    full,
    /^ceilings, in occurrences: formula-out 2 \(8 seen once\), file-out 2$/m,
  );
  assert.match(
    full,
    /^safety \(all must be 0\): unsafe_check 0, unsafe_key 0, unsafe_preselect 0, panics 0$/m,
  );
  assert.match(full, /, 0 errors, p50 \d+ us/);
  assert.doesNotMatch(full, /TEST SWITCH/);
  // Both variants find the shared formula once enough of it is typed: hiding
  // its file or one occurrence leaves the other. Nothing else can be found.
  for (const variant of ["formula-out", "file-out"]) {
    for (const trigger of ["automatic", "invoked"]) {
      const rows = table(full, `${variant}, inline, ${trigger}`);
      for (const k of [8, 12, 20]) {
        const [eligible, candidate, first, three, , saved] = rows.get(k);
        assert.ok(eligible >= candidate && candidate >= three);
        assert.deepEqual([first, three], [2, 2], `${variant} ${trigger} ${k}`);
        assert.equal(saved, 2 * (SHARED.length - k));
      }
    }
  }

  // One folder: nothing is in another file, so nothing can be found there.
  const one = expectStatus(run(env, ["--folder", "clean"]), 0);
  assert.match(one, /1 Markdown files read, 1 not UTF-8/);
  assert.match(one, /formula-out 0 \(3 seen once\), file-out 0$/m);
  assert.match(
    expectStatus(run(env, ["--folder", `${CANARY}-absent`]), 1),
    /no Markdown files in the folder/,
  );
  assert.match(expectStatus(run(env, [`--${CANARY}`]), 1), /^usage: /m);

  // An evaluation that panics and quotes its input.
  const crashed = expectStatus(run({ ...env, KATEX_NOTES_TEST_CRASH: "1" }), 1);
  assert.match(crashed, /^evaluation failed \(exit status 101,/m);
  assert.match(crashed, /^panic at row 1$/m);
  assert.match(crashed, /^TEST SWITCH SET/m);

  // The panic hook of the example itself, which the run above stands in for.
  // The line is counted with the empty formulas before it.
  const rows = ["a^2 + b^2", "  ", `\\text{${CANARY}} + c`].map((source) =>
    JSON.stringify({ file: 1, source, display: false }),
  );
  const panicked = spawnSync(
    "cargo",
    [
      ..."run --release --quiet --locked".split(" "),
      ..."-p katex-complete-memory --example memory_eval".split(" "),
    ],
    {
      cwd: join(projectRoot, "rust"),
      env: { ...process.env, KATEX_NOTES_TEST_PANIC: "3" },
      input: `${rows.join("\n")}\n`,
      encoding: "utf8",
    },
  );
  assert.deepEqual(
    [panicked.status, panicked.stdout, panicked.stderr],
    [101, "", "panic at row 3\n"],
  );

  // Forged lines: only the fixed names with integers are read.
  const forged = (forge, status) =>
    expectStatus(run({ ...env, KATEX_NOTES_TEST_FORGE: forge }), status);
  const nothing = forged("nothing", 0);
  assert.match(nothing, /^memory: 0 stored;/m);
  assert.match(nothing, /^TEST SWITCH SET/m);
  for (const counter of [
    "unsafe_check",
    "unsafe_key",
    "unsafe_preselect",
    "panics",
  ]) {
    assert.match(forged(counter, 1), new RegExp(`${counter} 1`));
  }
  assert.match(forged("partial", 1), /^evaluation failed \(exit status 0,/m);

  // Errors that nothing catches.
  for (const raise of [
    `throw new Error("${CANARY}")`,
    `Promise.reject(new Error("${CANARY}"))`,
  ]) {
    const preload = `data:text/javascript,setImmediate(()=>{${raise}})`;
    const result = run({}, [], ["--import", preload]);
    assert.match(expectStatus(result, 1), /^memory run failed: Error$/m);
  }

  // A missing folder: the message of the file system error holds its path.
  const missing = expectStatus(
    run({ KATEX_NOTES_DIR: join(scratch, CANARY) }),
    1,
  );
  assert.match(missing, /memory run failed: Error ENOENT/);

  assert.deepEqual(listing(), written, "a file was written");
} finally {
  rmSync(scratch, { recursive: true, force: true });
}
assert.equal(gitStatus(), before, "git status changed");
process.stdout.write("memory notes self-test passed\n");
