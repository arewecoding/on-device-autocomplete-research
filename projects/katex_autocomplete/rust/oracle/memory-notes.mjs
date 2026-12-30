// The memory run: how often the formula memory would have offered a formula of
// a folder of private Markdown notes. Run by the owner of the notes only. See
// docs/rust-memory-design.md, section 12.8.
// Usage: node rust/oracle/memory-notes.mjs [--folder NAME], with
// KATEX_NOTES_DIR set. Not through `npm run`, whose banner would print the
// folder name.
//
// Privacy: the output holds integers and closed ids only. Nothing read from the
// notes (formulas, file or folder names, error messages) may reach stdout or
// stderr, and no file is written.
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { extract, markdownFiles } from "./notes-extract.mjs";

for (const method of ["log", "info", "warn", "error", "debug", "trace"]) {
  console[method] = () => {};
}

const out = (text) => process.stdout.write(`${text}\n`);

/** An error as its type and system code. A message can quote input. */
function errorType(error) {
  const safe = (text, pattern) => (pattern.test(text ?? "") ? text : undefined);
  const name = safe(error?.name, /^[A-Za-z]{1,40}$/) ?? "Error";
  const code = safe(error?.code, /^[A-Z_]{1,40}$/);
  return code ? `${name} ${code}` : name;
}

function fail(error) {
  process.stderr.write(`memory run failed: ${errorType(error)}\n`);
  process.exit(1);
}
process.on("uncaughtException", fail);
process.on("unhandledRejection", fail);

/** A failure whose text is written here, so it is safe to print. */
class Refusal {
  constructor(text) {
    this.text = text;
  }
}

const here = dirname(fileURLToPath(import.meta.url));
const rustDirectory = join(here, "..");

// The names of the lines of examples/memory_eval.rs. Nothing else is read.
const VARIANTS = ["formula-out", "file-out"];
const MODES = ["inline", "display"];
const TRIGGERS = ["automatic", "invoked"];
const TYPED = [2, 4, 8, 12, 20];
const SAFETY = ["unsafe_check", "unsafe_key", "unsafe_preselect", "panics"];
const COUNTS = [
  "occurrences",
  "empty",
  "spellings",
  "keys",
  "keys_without_braces",
  "seen_once",
  "ceiling_formula_out",
  "ceiling_file_out",
  "stored",
  "ingest_added",
  "ingest_too_long",
  "ingest_too_short",
  "ingest_comment",
  "ingest_definition",
  "ingest_over_capacity",
  "completions",
  "errors",
  ...SAFETY,
  "ingest_us",
  "p50_us",
  "p90_us",
  "p99_us",
  "max_us",
];

// Stands in for an evaluation that panics and quotes its input. For the
// self-test.
const CRASHING_CHILD = `
  let input = "";
  process.stdin.on("data", (chunk) => (input += chunk));
  process.stdin.on("end", () => {
    process.stdout.write(input);
    process.stderr.write("panic at row 1\\n" + input);
    process.exitCode = 101;
  });
`;

// Stands in for an evaluation whose output quotes its input wherever a line has
// a name or a number. KATEX_NOTES_TEST_FORGE says what else it does. For the
// self-test.
const FORGING_CHILD = `
  let input = "";
  process.stdin.on("data", (chunk) => (input += chunk));
  process.stdin.on("end", () => {
    const [counts, cells] = JSON.parse(process.argv[1]);
    const forge = process.env.KATEX_NOTES_TEST_FORGE;
    const quoted = JSON.parse(input.split("\\n")[0]).source;
    const lines = [
      input,
      quoted,
      "count " + quoted + " 1",
      "count keys " + quoted,
      "count stored 1 " + quoted,
      "cell " + quoted + " inline automatic 2 0 0 0 0 0 0 0",
      "cell file-out inline automatic 2 " + quoted,
    ];
    for (const name of counts) {
      lines.push("count " + name + " " + (name === forge ? 1 : 0));
    }
    for (const cell of forge === "partial" ? cells.slice(1) : cells) {
      lines.push("cell " + cell + " 0 0 0 0 0 0 0");
    }
    process.stdout.write(lines.join("\\n") + "\\n");
    process.stderr.write(input);
  });
`;

const cellNames = () =>
  VARIANTS.flatMap((variant) =>
    MODES.flatMap((mode) =>
      TRIGGERS.flatMap((trigger) =>
        TYPED.map((k) => `${variant} ${mode} ${trigger} ${k}`),
      ),
    ),
  );

/**
 * Pipes rows to examples/memory_eval.rs. Returns its counts and cells, or null
 * for them if it failed or a line is missing or given twice.
 */
function evaluate(rows) {
  const crash = process.env.KATEX_NOTES_TEST_CRASH === "1";
  const standIn = crash
    ? CRASHING_CHILD
    : process.env.KATEX_NOTES_TEST_FORGE && FORGING_CHILD;
  const [command, args] = standIn
    ? [process.execPath, ["-e", standIn, JSON.stringify([COUNTS, cellNames()])]]
    : [
        "cargo",
        [
          ..."run --release --quiet --locked".split(" "),
          ..."-p katex-complete-memory --example memory_eval".split(" "),
        ],
      ];
  const child = spawnSync(command, args, {
    cwd: rustDirectory,
    input: rows.map((row) => `${JSON.stringify(row)}\n`).join(""),
    encoding: "utf8",
    maxBuffer: 1 << 29,
    // stderr is captured and dropped: a panic message can quote a row.
    stdio: ["pipe", "pipe", "pipe"],
  });
  if (child.error || child.status !== 0) {
    // Only the number is taken: the rest of stderr can quote a row.
    const at = /^panic at row (\d{1,12})\r?$/m.exec(child.stderr ?? "")?.[1];
    const panic = at === undefined ? null : Number(at);
    return { status: child.status, result: null, panic };
  }
  const counts = new Map();
  const cells = new Map();
  let twice = false;
  const put = (map, name, value) => {
    twice ||= map.has(name);
    map.set(name, value);
  };
  for (const line of child.stdout.split("\n")) {
    const count = /^count ([a-z0-9_]+) (\d{1,15})\r?$/.exec(line);
    if (count && COUNTS.includes(count[1])) {
      put(counts, count[1], Number(count[2]));
      continue;
    }
    const cell =
      /^cell (formula-out|file-out) (inline|display) (automatic|invoked) (2|4|8|12|20)((?: \d{1,15}){7})\r?$/.exec(
        line,
      );
    if (cell) {
      const [, variant, mode, trigger, k, numbers] = cell;
      put(
        cells,
        `${variant} ${mode} ${trigger} ${k}`,
        numbers.trim().split(" ").map(Number),
      );
    }
  }
  const complete =
    !twice && counts.size === COUNTS.length && cells.size === cellNames().length;
  return { status: child.status, result: complete ? { counts, cells } : null };
}

function parseArguments(args) {
  if (args.length === 0) return null;
  if (args.length === 2 && args[0] === "--folder") return args[1];
  throw new Refusal("usage: node rust/oracle/memory-notes.mjs [--folder NAME]");
}

/** The formulas of the folder, those of one file together. */
function readNotes(root, filter) {
  const { files, unreadable } = markdownFiles(root);
  if (filter !== null && !files.some((file) => file.folder === filter)) {
    throw new Refusal("no Markdown files in the folder given to --folder");
  }
  const decoder = new TextDecoder("utf-8", { fatal: true });
  const notes = { rows: [], read: 0, notUtf8: 0, unreadable };
  for (const file of files) {
    if (filter !== null && file.folder !== filter) continue;
    let bytes;
    try {
      bytes = readFileSync(file.path);
    } catch {
      notes.unreadable += 1;
      continue;
    }
    let text;
    try {
      text = decoder.decode(bytes);
    } catch {
      notes.notUtf8 += 1;
      continue;
    }
    notes.read += 1;
    for (const { source, display } of extract(text)) {
      notes.rows.push({ file: notes.read, source, display });
    }
  }
  return notes;
}

function print(counts, cells) {
  const n = (name) => counts.get(name);
  out(
    `formulas: ${n("occurrences")} occurrences (${n("empty")} empty left out), ` +
      `${n("spellings")} distinct spellings, ${n("keys")} distinct keys`,
  );
  out(
    `dropping braces around a single token would merge ${n("keys") - n("keys_without_braces")} more keys`,
  );
  out(
    `memory: ${n("stored")} stored; ingest, per formula and file: ` +
      ["added", "too_long", "too_short", "comment", "definition"]
        .concat("over_capacity")
        .map((name) => `${name} ${n(`ingest_${name}`)}`)
        .join(", "),
  );
  out(
    `ceilings, in occurrences: formula-out ${n("ceiling_formula_out")} ` +
      `(${n("seen_once")} seen once), file-out ${n("ceiling_file_out")}`,
  );
  const columns = [
    "eligible",
    "candidate",
    "hit first",
    "hit in 3",
    "wrong only",
    "saved first",
    "saved in 3",
  ];
  const row = (values) => values.map((v) => String(v).padStart(12)).join("");
  for (const variant of VARIANTS) {
    for (const mode of MODES) {
      for (const trigger of TRIGGERS) {
        out(`\n== ${variant}, ${mode}, ${trigger}`);
        out(`     k${row(columns)}`);
        for (const k of TYPED) {
          const cell = cells.get(`${variant} ${mode} ${trigger} ${k}`);
          out(`${String(k).padStart(6)}${row(cell)}`);
        }
      }
    }
  }
  out(
    `\ntime: ingest ${n("ingest_us")} us; ${n("completions")} completions, ` +
      `${n("errors")} errors, p50 ${n("p50_us")} us, p90 ${n("p90_us")} us, ` +
      `p99 ${n("p99_us")} us, max ${n("max_us")} us`,
  );
  out(
    `safety (all must be 0): ${SAFETY.map((name) => `${name} ${n(name)}`).join(", ")}`,
  );
}

function main() {
  const root = process.env.KATEX_NOTES_DIR;
  if (!root) {
    out("memory run skipped: KATEX_NOTES_DIR is not set");
    return;
  }
  const filter = parseArguments(process.argv.slice(2));
  // A switch left set in a shell must not pass for a real run. Its name and
  // value are not printed.
  if (
    Object.keys(process.env).some((name) =>
      name.toUpperCase().startsWith("KATEX_NOTES_TEST_"),
    )
  ) {
    out("TEST SWITCH SET (KATEX_NOTES_TEST_*): this is not a real run");
  }
  const notes = readNotes(resolve(root), filter);
  out(
    `notes: ${notes.read} Markdown files read, ${notes.notUtf8} not UTF-8, ${notes.unreadable} unreadable`,
  );
  out(`folder filter: ${filter === null ? "none" : "one folder"}`);
  if (notes.rows.length === 0) {
    out("no formulas: nothing to evaluate");
    process.exitCode = 1;
    return;
  }
  const { status, result, panic } = evaluate(notes.rows);
  if (result === null) {
    const shown = Number.isInteger(status) ? status : "none";
    out(`evaluation failed (exit status ${shown}, its output is dropped)`);
    if (Number.isInteger(panic)) out(`panic at row ${panic}`);
    out(
      "to see whether it builds: cargo build --release -p katex-complete-memory --example memory_eval",
    );
    process.exitCode = 1;
    return;
  }
  print(result.counts, result.cells);
  if (SAFETY.some((name) => result.counts.get(name) !== 0)) {
    process.exitCode = 1;
  }
}

try {
  main();
} catch (error) {
  if (!(error instanceof Refusal)) fail(error);
  process.stderr.write(`${error.text}\n`);
  process.exitCode = 1;
}
