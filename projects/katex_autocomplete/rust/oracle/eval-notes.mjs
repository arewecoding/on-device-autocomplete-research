// The evaluation notes run: the engine on prefix cases cut from the formulas of
// a folder of private Markdown notes, and the typing simulation. Run by the
// owner of the notes only. See docs/rust-release-design.md, section 9.
// Usage: node rust/oracle/eval-notes.mjs [--folder NAME], with KATEX_NOTES_DIR
// set. Not through `npm run`, whose banner would print the folder name.
//
// Privacy: the output holds integers under closed names only. Nothing read from
// the notes (formulas, file or folder names, error messages) may reach stdout
// or stderr, and no file is written: the formulas and everything cut from them
// go through pipes.
import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { constants } from "node:os";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import katex from "katex";

import { extract, markdownFiles } from "./notes-extract.mjs";

for (const method of ["log", "info", "warn", "error", "debug", "trace"]) {
  console[method] = () => {};
}

const out = (text) => process.stdout.write(`${text}\n`);

const ERROR_NAMES = [
  ..."Error TypeError RangeError SyntaxError ReferenceError".split(" "),
  "ParseError",
];

/**
 * An error as its type and system code, each from a closed list: a message, and
 * even a name or a code, can quote input.
 */
function errorType(error) {
  const name = ERROR_NAMES.includes(error?.name) ? error.name : "Error";
  const { code } = error ?? {};
  return Object.hasOwn(constants.errno, code) ? `${name} ${code}` : name;
}

function fail(error) {
  process.stderr.write(`eval notes run failed: ${errorType(error)}\n`);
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

/** A step of katex-eval that failed. Holds integers and a closed name only. */
class Failed {
  constructor(step, status = 0, panic = null) {
    Object.assign(this, { step, status, panic });
  }
}

const here = dirname(fileURLToPath(import.meta.url));
const rustDirectory = join(here, "..");

/** Longer formulas are left out, as from the evaluation set (section 4.2). */
const MAX_BYTES = 1000;

// The classes of katex-eval (section 4.3). A case of another name fails the run.
const CLASSES = [
  ..."P0 P1 P2 P3 ENV0 ENV1 ENV2 END CLOSE".split(" "),
  ..."NOCLOSE SCRIPT DELIM CMD CHAR".split(" "),
];

// The columns of the table, and the field of a scored case that each counts.
const FLAGS = [
  ["offered", "offered"],
  ["hit1", "hit1"],
  ["hit5", "hit5"],
  ["structure1", "structure1"],
  ["useful1", "useful1"],
  ["falseClose", "falseClose1"],
  ["closeHit", "closeHit"],
  ["preselect", "preselect"],
  ["preWrong", "preselectWrong"],
  ["malformed", "malformed"],
];
const COLUMNS = [
  "cases",
  ...FLAGS.map(([column]) => column),
  "saved",
  "invalid",
  "unclosable",
];

// Stands in for a step of katex-eval. It quotes its input wherever its output
// has a string, and on stderr. argv: the step, the mode and the classes. The
// mode is `valid`, `invalid` (one edit that KaTeX refuses), `crash` (a panic
// that quotes), or one of `malformed`, `type` and `extra`. For the self-test.
const STAND_IN = `
  let input = "";
  process.stdin.on("data", (chunk) => (input += chunk));
  process.stdin.on("end", () => {
    const [step, mode, classes] = JSON.parse(process.argv[1]);
    const rows = input.split("\\n").filter(Boolean).map((l) => JSON.parse(l));
    const quoted = String(rows.find((row) => row.source)?.source ?? input);
    if (mode === "crash") {
      process.stdout.write(input);
      // A quoted row that looks like the guard's line, then the guard's line.
      process.stderr.write("panic at row 999\\n" + input + "\\npanic at row 1\\n");
      process.exitCode = 101;
      return;
    }
    const wrong = mode === "type" ? quoted : null;
    let lines = [];
    if (step === "cut") {
      lines = rows.map((row, i) => ({
        input: { id: quoted + i, prefix: row.source, display: false },
        gold: { id: quoted + i, class: wrong ?? classes[i % classes.length] },
      }));
    } else if (step === "run") {
      lines = rows.map((row) => wrong ?? { id: row.id, candidates: [quoted] });
    } else if (step === "score") {
      const cases = rows.filter((row) => row.gold).map((row) => ({
        id: row.gold.id, class: row.gold.class, offered: true, hit1: true,
        hit5: true, structure1: false, useful1: false, falseClose1: false,
        closeHit: false, preselect: false, preselectWrong: false,
        malformed: false, saved: wrong ?? 3, target: quoted,
      }));
      const item = (text) => ({ id: cases[0].id, rank: 1, text, display: false });
      const validity = [item("a")];
      if (mode === "invalid") validity.push(item("\\\\" + "frac{" + quoted));
      lines = [{ producer: quoted, cases, validity, unclosable: [item(quoted)] }];
    } else {
      lines = [{ chars: wrong ?? 5, keys: 2, malformed: 0, ksr: quoted,
        formulas: [{ formula: quoted, unit: quoted }] }];
    }
    const text = lines.map((line) => JSON.stringify(line) + "\\n").join("");
    if (mode === "malformed") process.stdout.write('{"a":"' + quoted);
    else process.stdout.write(mode === "extra" ? "forged " + quoted + "\\n" + text : text);
    process.stderr.write(input);
  });
`;

/** The command of a step: katex-eval, or the stand-in if a switch says so. */
function command(step, args) {
  const crash = process.env.KATEX_NOTES_TEST_CRASH;
  const forge = process.env.KATEX_NOTES_TEST_FORGE;
  if (!crash && !forge) {
    const cargo = "run --release --quiet --locked -p katex-complete-eval --";
    return ["cargo", [...cargo.split(" "), ...args]];
  }
  // `mode` or `mode:step`; the other steps then answer as they should.
  const [mode, only] = (forge ?? "valid").split(":");
  let own = only === undefined || only === step ? mode : "valid";
  if (mode === "invalid") own = mode;
  if (crash === step) own = "crash";
  return [
    process.execPath,
    ["-e", STAND_IN, JSON.stringify([step, own, CLASSES])],
  ];
}

const jsonLines = (rows) =>
  rows.map((row) => `${JSON.stringify(row)}\n`).join("");

/**
 * Pipes `input` to a subcommand of katex-eval and returns its stdout as parsed
 * lines. Its stderr is dropped, except the row number of a panic.
 */
function katexEval(step, args, input) {
  const [program, programArgs] = command(step, [step, ...args, "--stdin"]);
  const child = spawnSync(program, programArgs, {
    cwd: rustDirectory,
    input,
    encoding: "utf8",
    maxBuffer: 1 << 29,
    // stderr is captured and dropped: a message there can quote a row.
    stdio: ["pipe", "pipe", "pipe"],
  });
  if (child.error || child.status !== 0) {
    // Only the number is taken, and only from the last line, which is the
    // guard's own: the rest of stderr can quote a row.
    const last = (child.stderr ?? "").trimEnd().split("\n").at(-1);
    const at = /^panic at row (\d{1,12})$/.exec(last)?.[1];
    const panic = at === undefined ? null : Number(at);
    throw new Failed(step, child.status, panic);
  }
  return child.stdout
    .split("\n")
    .filter((line) => line.trim() !== "")
    .map((line) => {
      let value;
      try {
        value = JSON.parse(line);
      } catch {
        // The message of a parse error quotes the line.
        throw new Failed(step);
      }
      expect(step, isObject(value));
      return value;
    });
}

const isObject = (value) =>
  value !== null && typeof value === "object" && !Array.isArray(value);
const isCount = (value) => Number.isSafeInteger(value) && value >= 0;

function expect(step, condition) {
  if (!condition) throw new Failed(step);
}

/** Whether KaTeX renders the text under both strictness settings. */
function renders(source, displayMode) {
  return ["error", "warn"].every((strict) => {
    try {
      katex.renderToString(source, {
        displayMode,
        strict,
        throwOnError: true,
      });
      return true;
    } catch {
      return false;
    }
  });
}

/** The counts per class of the engine's answers to the prefix cases. */
function score(formulas) {
  const cut = katexEval("cut", [], jsonLines(formulas));
  const classOf = new Map();
  for (const { input, gold } of cut) {
    expect("cut", isObject(input) && isObject(gold));
    expect("cut", CLASSES.includes(gold.class));
    classOf.set(gold.id, gold.class);
  }
  const predictions = katexEval(
    "run",
    ["--producer", "engine"],
    jsonLines(cut.map((row) => row.input)),
  );
  const [result, ...rest] = katexEval(
    "score",
    [],
    jsonLines([...formulas, ...cut, ...predictions]),
  );
  const { cases, validity, unclosable } = result ?? {};
  expect("score", rest.length === 0);
  expect("score", [cases, validity, unclosable].every(Array.isArray));
  expect("score", cases.length === cut.length);

  const table = new Map(
    CLASSES.map((name) => [
      name,
      Object.fromEntries(COLUMNS.map((c) => [c, 0])),
    ]),
  );
  const rowOf = (item) => {
    const row = table.get(classOf.get(item?.id));
    expect("score", row !== undefined);
    return row;
  };
  for (const item of cases) {
    const row = rowOf(item);
    row.cases += 1;
    for (const [column, field] of FLAGS) {
      expect("score", typeof item[field] === "boolean");
      row[column] += Number(item[field]);
    }
    expect("score", item.saved === null || Number.isSafeInteger(item.saved));
    row.saved += Math.max(item.saved ?? 0, 0);
  }
  for (const item of validity) {
    expect("score", typeof item?.text === "string");
    const row = rowOf(item);
    row.invalid += Number(!renders(item.text, item.display === true));
  }
  for (const item of unclosable) rowOf(item).unclosable += 1;
  return table;
}

/** The counts of the typing simulation. */
function simulate(formulas) {
  const [result, ...rest] = katexEval("simulate", [], jsonLines(formulas));
  const { chars, keys, malformed, formulas: typed } = result ?? {};
  expect("simulate", rest.length === 0 && Array.isArray(typed));
  expect("simulate", [chars, keys, malformed].every(isCount));
  return { formulas: typed.length, chars, keys, malformed };
}

function parseArguments(args) {
  if (args.length === 0) return null;
  if (args.length === 2 && args[0] === "--folder") return args[1];
  throw new Refusal("usage: node rust/oracle/eval-notes.mjs [--folder NAME]");
}

/**
 * The formulas of the folder that KaTeX renders, each once, in the order of the
 * files. What is left out is counted.
 */
function readNotes(root, filter) {
  const { files, unreadable } = markdownFiles(root);
  if (filter !== null && !files.some((file) => file.folder === filter)) {
    throw new Refusal("no Markdown files in the folder given to --folder");
  }
  const decoder = new TextDecoder("utf-8", { fatal: true });
  const notes = {
    formulas: [],
    read: 0,
    notUtf8: 0,
    unreadable,
    occurrences: 0,
    empty: 0,
    tooLong: 0,
    repeated: 0,
    rejected: 0,
  };
  const seen = new Set();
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
    for (const found of extract(text)) {
      const source = found.source.trim();
      const { display } = found;
      const key = `${display} ${source}`;
      notes.occurrences += 1;
      if (source === "") notes.empty += 1;
      else if (Buffer.byteLength(source) > MAX_BYTES) notes.tooLong += 1;
      else if (seen.has(key)) notes.repeated += 1;
      else {
        seen.add(key);
        if (renders(source, display)) notes.formulas.push({ source, display });
        else notes.rejected += 1;
      }
    }
  }
  return notes;
}

/** Prints the table and returns the number of invalid candidates. */
function print(table, simulation) {
  const total = Object.fromEntries(COLUMNS.map((column) => [column, 0]));
  for (const row of table.values()) {
    for (const column of COLUMNS) total[column] += row[column];
  }
  const line = (label, values) =>
    out(label.padEnd(8) + values.map((v) => String(v).padStart(11)).join(""));
  out(`cases: ${total.cases}`);
  line("class", COLUMNS);
  for (const [name, row] of [...table, ["total", total]]) {
    line(
      name,
      COLUMNS.map((column) => row[column]),
    );
  }
  out(
    `simulation: ${simulation.formulas} test formulas, ${simulation.chars} characters, ` +
      `${simulation.keys} keys, ${simulation.malformed} malformed`,
  );
  // A panic ends its step and the run, which then prints no table.
  out(`safety (all must be 0): invalid ${total.invalid}, panics 0`);
  return total.invalid;
}

function main() {
  const root = process.env.KATEX_NOTES_DIR;
  if (!root) {
    out("eval notes run skipped: KATEX_NOTES_DIR is not set");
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
  out(
    `formulas: ${notes.occurrences} occurrences (${notes.empty} empty, ${notes.tooLong} too long, ` +
      `${notes.repeated} repeated, ${notes.rejected} rejected by KaTeX left out), ` +
      `${notes.formulas.length} kept`,
  );
  if (notes.formulas.length === 0) {
    out("no formulas: nothing to evaluate");
    process.exitCode = 1;
    return;
  }
  try {
    if (print(score(notes.formulas), simulate(notes.formulas)) !== 0) {
      process.exitCode = 1;
    }
  } catch (error) {
    if (!(error instanceof Failed)) throw error;
    const shown = Number.isInteger(error.status) ? error.status : "none";
    out(
      `evaluation failed in step ${error.step} (exit status ${shown}, its output is dropped)`,
    );
    if (Number.isInteger(error.panic)) out(`panic at row ${error.panic}`);
    out(
      "to see whether it builds: cargo build --release -p katex-complete-eval",
    );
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
