// Writes the labelled rows of rust/fixtures/check/, which the Rust checker is
// compared against. See rust/oracle/README.md for the row format.
// Usage: node rust/oracle/build-expectations.mjs [--check | --self-check]
import assert from "node:assert/strict";
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";

import { classify, label } from "./label.mjs";
import { composeFormulas, mutate, sample } from "./mutate.mjs";

const COMPOSED = 3000;
const COMPOSED_DEFINITIONS = 200;
const MUTATED_FORMULAS = 500;

const fixtures = new URL("../fixtures/", import.meta.url);
const directory = new URL("check/", fixtures);

const out = (text) => process.stdout.write(`${text}\n`);

/** The JSON lines of a file. Checkouts may have CRLF line endings. */
const readRows = (url) =>
  readFileSync(url, "utf8")
    .split(/\r?\n/)
    .filter((line) => line.trim() !== "")
    .map((line) => JSON.parse(line));

/** Every line of `rust/fixtures/grammar/*.jsonl`. */
function grammarFixtures() {
  const grammar = new URL("grammar/", fixtures);
  return readdirSync(grammar)
    .filter((name) => name.endsWith(".jsonl"))
    .sort()
    .flatMap((name) => readRows(new URL(name, grammar)));
}

/**
 * One row per (source, display), labelled under every setting some input asks
 * for. An input without `strict` asks for both.
 */
function labelRows(inputs) {
  const rows = new Map();
  for (const { source, display, kind, strict } of inputs) {
    const key = JSON.stringify([source, display]);
    if (!rows.has(key)) {
      rows.set(key, { source, display, kind, settings: new Set() });
    }
    const { settings } = rows.get(key);
    // Fixtures name the "warn" setting "default".
    if (strict !== "error") settings.add("warn");
    if (strict !== "default") settings.add("error");
  }
  return [...rows.values()].map(({ source, display, kind, settings }) => {
    const row = { source, display, kind };
    if (settings.size === 1) {
      // Without this, a missing `error` would read as "equal to warn".
      row.strict = settings.has("warn") ? "default" : "error";
    }
    for (const setting of ["warn", "error"]) {
      if (settings.has(setting)) {
        row[setting] = label(source, display, setting);
      }
    }
    if (JSON.stringify(row.error) === JSON.stringify(row.warn)) {
      delete row.error;
    }
    return row;
  });
}

/** The inputs of each committed stratum, by file name. */
function strata() {
  const corpus = readRows(new URL("corpus.jsonl", fixtures));
  // One entry per distinct source, in a mode it renders in.
  const bySource = new Map();
  for (const row of corpus) {
    bySource.set(row.source, [...(bySource.get(row.source) ?? []), row]);
  }
  const distinct = [...bySource.values()].map(
    (rows) => sample(rows, 1, (row) => [row.source, row.display])[0],
  );
  const { composed, definitions } = composeFormulas(
    [...bySource.keys()],
    COMPOSED,
    COMPOSED_DEFINITIONS,
  );
  const bySourceAndMode = (row) => [row.source, row.display];

  return {
    corpus: corpus.map(({ source, display }) => ({ source, display })),
    fixtures: grammarFixtures().map(({ source, display, strict }) => ({
      source,
      display,
      strict,
    })),
    composed,
    "composed-definitions": definitions,
    "mutants-corpus": mutate(
      sample(distinct, MUTATED_FORMULAS, bySourceAndMode),
    ),
    "mutants-composed": mutate(
      sample(composed, MUTATED_FORMULAS, bySourceAndMode),
    ),
  };
}

/** Fails unless the oracle agrees with the fixtures and the hand cases. */
function selfCheck() {
  const rows = grammarFixtures();
  const wrong = [];
  for (const [index, fixture] of rows.entries()) {
    const { source, display, valid, strict } = fixture;
    for (const setting of ["warn", "error"]) {
      if (
        strict !== undefined &&
        (strict === "default") !== (setting === "warn")
      ) {
        continue;
      }
      if ((label(source, display, setting)[0] === "ok") !== valid) {
        wrong.push(`fixture ${index} (${setting}): ${JSON.stringify(source)}`);
      }
    }
  }
  assert.deepEqual(wrong, [], "labels differ from the fixtures' `valid`");

  const warn = (source, macros, display = false) =>
    label(source, display, "warn", macros);
  const end = (source, extra) => [
    "eof",
    source.length,
    0,
    "end-in-argument",
    ...(extra ? [extra] : []),
  ];
  const cases = [
    // Scanned arguments: the brace KaTeX was still reading.
    ["\\frac{a\\foo", end("\\frac{a\\foo", { scan: 5 })],
    ["{a \\frac{b", end("{a \\frac{b", { scan: 8 })],
    ["\\text{a{b", end("\\text{a{b", { scan: 5 })],
    ["\\sqrt[3", end("\\sqrt[3", { scan: 5 })],
    // \url and \href read their first argument raw: `%` is no comment there,
    // unless an outer argument was scanned first.
    ["\\url{a%}\\frac{x", end("\\url{a%}\\frac{x", { scan: 13 })],
    ["\\href{a%b}{x", end("\\href{a%b}{x", { scan: 10 })],
    [
      "\\includegraphics{a%}\\frac{x",
      end("\\includegraphics{a%}\\frac{x", { scan: 25 }),
    ],
    ["\\frac{\\url{a%b}}{}", end("\\frac{\\url{a%b}}{}", { scan: 5 })],
    [
      "\\url{%}\\def\\a{x^1^2}\\a",
      ["token", 17, 1, "double-superscript", { def_end: 19 }],
    ],
    // A `[` argument can outlast the brace group around it.
    ["\\substack{a\\\\[x}", end("\\substack{a\\\\[x}", { scan: 13 })],
    // Raw text is not parsed, so its `[` is no argument.
    ["\\url{[}\\hat", end("\\url{[}\\hat")],
    // A plain group is parsed as it is read, so it has no `scan`.
    ["{a x", ["eof", 4, 0, "expected-brace"]],
    ["x^{a", ["eof", 4, 0, "expected-brace"]],
    ["x^}", ["token", 1, 1, "expected-script-group"]],
    ["a\\foo", ["token", 1, 4, "undefined-command"]],
    // Inside a definition body.
    [
      "\\def\\a{x^1^2}\\a",
      ["token", 10, 1, "double-superscript", { def_end: 12 }],
    ],
    [
      "\\newcommand{\\a}[1]{#1^1^2}\\a x",
      ["token", 23, 1, "double-superscript", { def_end: 25 }],
    ],
    ["\\def\\a{x}y^1^2", ["token", 12, 1, "double-superscript"]],
  ];
  for (const [source, expected] of cases) {
    assert.deepEqual(warn(source), expected, source);
  }

  // A position inside a host macro's body is foreign to the source.
  assert.deepEqual(warn("abc\\dbl", { "\\dbl": "x^1^2" }), [
    "foreign",
    null,
    null,
    "double-superscript",
  ]);
  assert.deepEqual(label("x%", false, "error"), [
    "none",
    null,
    null,
    "strict-comment-at-end",
  ]);
  assert.deepEqual(warn("x%"), ["ok"]);
  assert.equal(classify("something new"), "other");

  out(
    `self-check passed: ${rows.length} fixtures and ${cases.length + 4} hand cases`,
  );
}

/** Row, validity and position counts of one stratum under one setting. */
function summary(rows, setting) {
  const counts = {};
  for (const row of rows) {
    const record = row[setting] ?? (row.strict ? undefined : row.warn);
    if (record) {
      counts[record[0]] = (counts[record[0]] ?? 0) + 1;
      if (record[3] === "other") counts.other = (counts.other ?? 0) + 1;
      for (const key of Object.keys(record[4] ?? {})) {
        counts[key] = (counts[key] ?? 0) + 1;
      }
    }
  }
  return Object.entries(counts)
    .map(([key, count]) => `${key} ${count}`)
    .join(", ");
}

function build(check) {
  const stale = [];
  let total = 0;
  let bytes = 0;
  if (!check) mkdirSync(directory, { recursive: true });
  for (const [name, inputs] of Object.entries(strata())) {
    const rows = labelRows(inputs);
    const text = rows.map((row) => `${JSON.stringify(row)}\n`).join("");
    const file = new URL(`${name}.jsonl`, directory);
    total += rows.length;
    bytes += Buffer.byteLength(text);
    out(`${name}: ${rows.length} rows`);
    for (const setting of ["warn", "error"]) {
      out(`  ${setting}: ${summary(rows, setting)}`);
    }
    if (!check) {
      writeFileSync(file, text);
      continue;
    }
    let committed = "";
    try {
      committed = readFileSync(file, "utf8").replace(/\r\n/g, "\n");
    } catch (error) {
      if (error.code !== "ENOENT") throw error;
    }
    if (committed !== text) stale.push(`${name}.jsonl`);
  }
  out(`total: ${total} rows, ${bytes} bytes`);
  if (stale.length > 0) {
    process.stderr.write(
      `stale: ${stale.join(", ")}; run node rust/oracle/build-expectations.mjs\n`,
    );
    process.exitCode = 1;
  } else {
    out(check ? "the expectations are up to date" : "wrote the expectations");
  }
}

const [flag, ...rest] = process.argv.slice(2);
if (rest.length > 0 || ![undefined, "--check", "--self-check"].includes(flag)) {
  process.stderr.write(
    "usage: node rust/oracle/build-expectations.mjs [--check | --self-check]\n",
  );
  process.exit(1);
}
if (flag === "--self-check") {
  selfCheck();
} else {
  build(flag === "--check");
}
