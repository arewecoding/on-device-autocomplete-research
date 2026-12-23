// The canary test of notes.mjs: runs it on made-up notes in a temporary folder
// and fails if anything from them reaches its output, or if it changes the
// repository. It needs cargo, and not KATEX_NOTES_DIR.
// Usage: node rust/oracle/notes-selftest.mjs
import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmdirSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

const script = fileURLToPath(new URL("notes.mjs", import.meta.url));
const projectRoot = fileURLToPath(new URL("../../", import.meta.url));
const CANARY = "Zqxcanary";

const gitStatus = () =>
  execFileSync("git", ["status", "--porcelain", "--untracked-files=all"], {
    cwd: projectRoot,
    encoding: "utf8",
  });

/** Runs notes.mjs and fails if the canary is in its output. */
function run(env, args = [], { file = script, node = [] } = {}) {
  const clean = Object.fromEntries(
    Object.entries(process.env).filter(
      ([name]) => !name.toUpperCase().startsWith("KATEX_NOTES"),
    ),
  );
  const result = spawnSync(process.execPath, [...node, file, ...args], {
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
  return result;
}

/** The exit status, with the output, which is free of the canary. */
function expectStatus(result, status) {
  assert.equal(result.status, status, `${result.stdout}${result.stderr}`);
  return result.stdout + result.stderr;
}

// Nine formulas, then text that only looks like formulas.
const NOTES = `# Notes

Inline $\\text{${CANARY}} + 1$, shown \\(\\message{${CANARY}}\\) and undefined $\\${CANARY}$.

A disagreement, $\\TextOrMath{${CANARY}}{y}$, twice: $\\TextOrMath{${CANARY}}{y}$.

$$
\\begin{${CANARY}} x \\end{${CANARY}}
$$

\\[
\\genfrac!!{}{0}{${CANARY}}{b}
\\]

> A quote with a block:
> $$
> \\errmessage{${CANARY}}
> $$

Costs \\$5, code \`$not ${CANARY}$\`, and an empty one: $$ $$

\`\`\`tex
$$ \\TextOrMath{${CANARY}}{fenced} $$
\`\`\`

> ~~~
> $\\TextOrMath{${CANARY}}{quoted}$
> ~~~
`;

// Markdown that once made the extraction read code or prose as math and lose
// formulas. It holds 11 formulas; `h` and the text around it are prose.
const BLOCKS = `- \`\`\`sh
  echo $HOME/$USER
  \`\`\`

$a$ and

1. \`\`\`
   $code$
   \`\`\`

$b$

- > \`\`\`
  > $code$
  > \`\`\`

$c$

Adjacent $d$$e$ here.
> $$
> f
> $$
> and prose between
> $$
> g
> $$

h $$ prose
> $$
> i
> $$

so $$ j
k $$
> $$
> l
> $$

\\[
m
> 0
\\]
`;
const IN_BLOCKS = [..."abcdefgil", " j\nk ", "\nm\n> 0\n"];

// Over-strict rows that name the canary where a construct is read from.
const NAMES = `$\\def\\${CANARY}{\\TextOrMath{a}{b}}\\${CANARY}$

$\\def\\a#1{}\\a{\\begin{${CANARY}}}$
`;

const before = gitStatus();
const scratch = mkdtempSync(join(tmpdir(), "katex-notes-"));
// Junctions, which are removed by themselves before the folder they are in.
const links = [];
try {
  const notes = join(scratch, "notes");
  mkdirSync(join(notes, `${CANARY}-folder`), { recursive: true });
  mkdirSync(join(notes, "clean"));
  writeFileSync(join(notes, `${CANARY}-folder`, `${CANARY}.md`), NOTES);
  // Not UTF-8: a lone continuation byte.
  writeFileSync(
    join(notes, `${CANARY}-folder`, "broken.md"),
    Buffer.concat([
      Buffer.from(`$${CANARY} `),
      Buffer.from([0x80]),
      Buffer.from("$\n"),
    ]),
  );
  writeFileSync(
    join(notes, "clean", "clean.md"),
    `$\\frac{${CANARY}}{2}$ and $x^}$\r\n`,
  );
  const report = join(scratch, "report.txt");
  const env = { KATEX_NOTES_DIR: notes, KATEX_NOTES_REPORT: report };

  assert.match(expectStatus(run({}), 0), /skipped/);

  // The whole folder: the disagreement fails the criterion.
  const full = expectStatus(run(env), 1);
  assert.match(full, /2 Markdown files read, 1 not UTF-8, 0 unreadable/);
  assert.match(full, /^formulas: 11 \/ 10$/m);
  assert.match(full, /^excluded: empty 1 \/ 1, oracle-error 0 \/ 0$/m);
  for (const setting of ["warn", "error"]) {
    assert.match(
      full,
      new RegExp(
        `^  ${setting} over-strict, KaTeX ok, Rust [A-Za-z]+, \\\\TextOrMath: 2 / 1$`,
        "m",
      ),
    );
  }
  // rows, agree, over-strict, over-lenient, agreement, rejected, crashes
  assert.match(full, /^  unique +9 +8 +1 +0 +88\.88% +\d+ +1$/m);
  assert.match(full, /warn FAIL, error FAIL/);
  assert.ok(readFileSync(report, "utf8").includes(CANARY));

  // A checker that forges misses, with the canary as its `ErrorKind`. The
  // constructs are still catalog names, for commands and environments.
  const forged = expectStatus(
    run({ ...env, KATEX_NOTES_TEST_FORGE: CANARY }),
    1,
  );
  assert.match(forged, /Rust unknown, /);
  assert.match(forged, /KaTeX [a-z-]+, Rust accepted, \\begin: /);

  // The blocks: every formula is found and nothing else.
  const blocks = join(scratch, "blocks");
  mkdirSync(blocks);
  writeFileSync(join(blocks, "blocks.md"), BLOCKS);
  const extracted = expectStatus(
    run({
      KATEX_NOTES_DIR: blocks,
      KATEX_NOTES_REPORT: join(scratch, "blocks.txt"),
      KATEX_NOTES_TEST_FORGE: CANARY,
    }),
    1,
  );
  assert.match(extracted, /^formulas: 11 \/ 11$/m);
  // The forged report lists every formula once per setting.
  const listed = readFileSync(join(scratch, "blocks.txt"), "utf8")
    .split("\n")
    .filter((line) => line.startsWith('  "'))
    .map((line) => JSON.parse(line));
  assert.deepEqual(
    [...new Set(listed)].map((source) => source.trim()).sort(),
    IN_BLOCKS.map((source) => source.trim()).sort(),
  );

  const names = join(scratch, "names");
  mkdirSync(names);
  writeFileSync(join(names, "names.md"), NAMES);
  assert.match(
    expectStatus(run({ KATEX_NOTES_DIR: names }), 1),
    /over-strict, KaTeX ok, Rust [A-Za-z]+, \\TextOrMath: 1 \/ 1/,
  );

  // Nothing to measure is not a pass.
  const nothing = join(scratch, "nothing");
  mkdirSync(nothing);
  writeFileSync(join(nothing, "a.txt"), "$x$\n");
  assert.match(
    expectStatus(run({ KATEX_NOTES_DIR: nothing }), 1),
    /warn not evaluated \(no rows\), error not evaluated \(no rows\)/,
  );

  // One folder, without the disagreement, passes.
  const one = expectStatus(run(env, ["--folder", "clean"]), 0);
  assert.match(one, /^formulas: 2 \/ 2$/m);
  assert.match(one, /warn pass, error pass/);
  expectStatus(run(env, ["--folder", `${CANARY}-absent`]), 1);

  // A checker that panics and quotes its input.
  rmSync(report);
  const crashed = expectStatus(run({ ...env, KATEX_NOTES_TEST_CRASH: "1" }), 1);
  assert.match(crashed, /^checker crashes: 1 \(exit status 101,/m);
  // The row is named, and its formula goes to the report only.
  assert.match(crashed, /^panic at row 1$/m);
  assert.match(readFileSync(report, "utf8"), /^panic at row 1, display /m);

  // An oracle whose error quotes a formula.
  const thrown = expectStatus(
    run({ ...env, KATEX_NOTES_TEST_ORACLE_ERROR: "1" }),
    1,
  );
  assert.match(thrown, /oracle-error [1-9]/);

  // Errors that nothing catches.
  for (const raise of [
    `throw new Error("${CANARY}")`,
    `Promise.reject(new Error("${CANARY}"))`,
  ]) {
    const preload = `data:text/javascript,setImmediate(()=>{${raise}})`;
    const result = run(env, [], { node: ["--import", preload] });
    assert.match(expectStatus(result, 1), /^notes run failed: Error$/m);
  }

  // One over-lenient row fails the criterion at any agreement.
  const many = join(scratch, "many");
  mkdirSync(many);
  const formulas = Array.from({ length: 250 }, (_, i) => `$x_{${i}}$`);
  writeFileSync(join(many, "many.md"), [...formulas, "$x^}$", ""].join("\n"));
  const lenient = expectStatus(
    run({ KATEX_NOTES_DIR: many, KATEX_NOTES_TEST_FORGE: "one-lenient" }),
    1,
  );
  assert.match(lenient, /^  unique +251 +250 +0 +1 +99\.60% /m);
  assert.match(lenient, /warn FAIL, error FAIL/);

  // A report inside the repository is refused.
  const inside = join(projectRoot, "notes-selftest-report.txt");
  const refused = expectStatus(run({ ...env, KATEX_NOTES_REPORT: inside }), 1);
  assert.match(refused, /refusing/);
  assert.ok(!existsSync(inside));

  // So is one that could overwrite a note, or that is spelled as a UNC path.
  const note = join(notes, "clean", "clean.md");
  const untouched = readFileSync(note, "utf8");
  const other = join(scratch, "other.md");
  writeFileSync(other, "$x$\n");
  for (const [path, reason] of [
    [note, /inside KATEX_NOTES_DIR/],
    [join(notes, "new.txt"), /inside KATEX_NOTES_DIR/],
    [other, /not a report/],
    ["\\\\localhost\\share\\report.txt", /UNC or device/],
    ["//localhost/share/report.txt", /UNC or device/],
  ]) {
    const result = run({ ...env, KATEX_NOTES_REPORT: path });
    assert.match(expectStatus(result, 1), reason);
  }
  assert.equal(readFileSync(note, "utf8"), untouched);
  assert.equal(readFileSync(other, "utf8"), "$x$\n");

  // A report in a folder that does not exist is refused before the run.
  const nowhere = join(scratch, `${CANARY}-nodir`, "report.txt");
  const early = expectStatus(run({ ...env, KATEX_NOTES_REPORT: nowhere }), 1);
  assert.match(early, /does not exist; refusing/);
  assert.doesNotMatch(early, /criterion/);

  // Links and other worktrees, against a copy of the script in a repository of
  // its own, so that nothing here ever points into this one.
  const repository = join(scratch, "repository");
  mkdirSync(join(repository, "rust", "oracle"), { recursive: true });
  execFileSync("git", ["init", "--quiet"], { cwd: repository });
  const copy = join(repository, "rust", "oracle", "notes.mjs");
  copyFileSync(script, copy);
  // To git, a folder whose `.git` names the same directory is a worktree.
  const worktree = join(scratch, "worktree");
  mkdirSync(worktree);
  writeFileSync(
    join(worktree, ".git"),
    `gitdir: ${join(repository, ".git").replaceAll("\\", "/")}\n`,
  );
  const link = (name, target) => {
    const path = join(scratch, name);
    symlinkSync(target, path, "junction");
    links.push(path);
    return path;
  };
  const gone = join(scratch, "gone");
  mkdirSync(gone);
  const dangling = link("dangling", gone);
  rmdirSync(gone);
  for (const [folder, reason] of [
    [repository, /inside the repository/],
    [link("linked", repository), /inside the repository/],
    [worktree, /inside the repository/],
    [dangling, /cannot be resolved/],
  ]) {
    const path = join(folder, "report.txt");
    const result = run({ ...env, KATEX_NOTES_REPORT: path }, [], {
      file: copy,
    });
    assert.match(expectStatus(result, 1), reason);
  }

  // A missing folder: the message of the file system error holds its path.
  const missing = expectStatus(
    run({ KATEX_NOTES_DIR: join(scratch, CANARY) }),
    1,
  );
  assert.match(missing, /notes run failed: Error ENOENT/);
} finally {
  for (const path of links) rmSync(path, { force: true });
  rmSync(scratch, { recursive: true, force: true });
}
assert.equal(gitStatus(), before, "git status changed");
process.stdout.write("notes self-test passed\n");
