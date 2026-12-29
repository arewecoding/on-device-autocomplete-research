// Parity of the native library and the built WASM package: the same requests go
// to rust/crates/katex-complete-wasm/examples/parity.rs and to the .wasm, and
// the answers must be equal strings.
// Design: docs/rust-wasm-design.md, section 9. Run `npm run wasm:parity`, which
// builds the .wasm and the package first. Runs from any folder.

import { spawnSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const root = resolve(dirname(fileURLToPath(import.meta.url)), "..");
const packageDir = join(root, "packages", "katex-complete-wasm");

/** Every how many rows of the corpus are asked. */
const STRIDE = 8;
/** Where in a source the cursor is, as a fraction of its UTF-16 length. */
const CUT = 0.6;
/** U+1D465 is two UTF-16 units, so every later position shifts by two. */
const ASTRAL = "\\text{\u{1d465}} ";
const MAX_SHOWN = 5;
const CALLS = ["check", "analyze", "complete"];

const DEFAULT = {};
const ERROR = { strictness: "error" };
const REFUSE = { definitions: "refuse" };
const MACROS = [
  { name: "\\RR", expansion: "\\mathbb{R}" },
  { name: "\\pair", expansion: "\\left(#1,#2\\right)" },
];

function fail(message) {
  console.error(`wasm-parity: ${message}`);
  process.exit(1);
}

function jsonLines(path) {
  return readFileSync(join(root, "rust", "fixtures", path), "utf8")
    .split("\n")
    .filter((line) => line.trim() !== "")
    .map((line) => JSON.parse(line));
}

const cases = [];
const groups = new Map();

function add(group, options, call, request) {
  cases.push({ group, options, call, request });
  groups.set(group, (groups.get(group) ?? 0) + 1);
}

/** `check`, `analyze` and `complete` of one source and selection. */
function addCalls(group, options, source, selection, extra = {}) {
  const { trigger, maxCandidates, ...common } = extra;
  add(group, options, "check", { source, ...common });
  add(group, options, "analyze", { source, cursor: selection.end, ...common });
  add(group, options, "complete", {
    source,
    selection,
    ...common,
    ...(trigger === undefined ? {} : { trigger }),
    ...(maxCandidates === undefined ? {} : { maxCandidates }),
  });
}

function cursorAt(position) {
  return { start: position, end: position };
}

/** The cursor at `CUT` of the source; it may fall inside a surrogate pair. */
function cut(source) {
  return cursorAt(Math.floor(source.length * CUT));
}

const rows = jsonLines("corpus.jsonl");
const corpus = rows.filter((_, index) => index % STRIDE === 0);
for (const { source, display } of corpus) {
  const mode = display ? "display" : "inline";
  const astral = ASTRAL + source;
  for (const options of [DEFAULT, ERROR]) {
    const strictness = options.strictness ?? "default";
    addCalls(`corpus, ${strictness}`, options, source, cut(source), { mode });
    addCalls(`astral, ${strictness}`, options, astral, cut(astral), { mode });
  }
  addCalls("definitions refused", REFUSE, source, cut(source), { mode });
  const macro = `\\RR ${source}`;
  addCalls("request macros", DEFAULT, macro, cut(macro), {
    mode,
    macros: MACROS,
  });
}

// The corpus's catalog rows alternate inline and display, so an even stride
// takes few display rows, and only a few of the rows it takes define anything.
const unsampled = rows.filter((_, index) => index % STRIDE !== 0);
const DEFINES =
  /\\(def|gdef|edef|xdef|let|futurelet|newcommand|renewcommand|providecommand)(?![a-zA-Z])/;
for (const { source } of unsampled
  .filter((row) => row.display)
  .filter((_, index) => index % STRIDE === 0)) {
  addCalls("more display rows", DEFAULT, source, cut(source), {
    mode: "display",
  });
}
for (const { source, display } of unsampled) {
  if (!DEFINES.test(source)) continue;
  const mode = display ? "display" : "inline";
  addCalls("more definitions refused", REFUSE, source, cut(source), { mode });
}

// What the corpus lacks: definitions, a cursor between the halves of a
// surrogate pair, UTF-8 positions and both kinds of refusal.
for (const source of [
  "\\def\\a{b}\\a",
  "\\newcommand{\\b}{c}\\b",
  "\\gdef\\c#1{#1}\\c2",
]) {
  for (const options of [DEFAULT, REFUSE, { ...ERROR, ...REFUSE }]) {
    addCalls("extra", options, source, cursorAt(source.length));
  }
}
// A macro with parameters, from the request and from the engine options.
const expanded = "\\pair{a}{\\RR} \\pa";
addCalls("extra", DEFAULT, expanded, cursorAt(expanded.length), {
  macros: MACROS,
});
addCalls("extra", { macros: MACROS }, expanded, cursorAt(expanded.length));
const pair = "\\text{\u{1d465}}\\al";
addCalls("extra", DEFAULT, pair, cursorAt(7));
addCalls("extra", DEFAULT, pair, cursorAt(14), { encoding: "utf8" });
addCalls("extra", DEFAULT, "x", cursorAt(1), {
  macros: [{ name: "RR", expansion: "x" }],
});
add("extra", { macros: [{ name: "RR", expansion: "x" }] }, "check", {
  source: "x",
});
add("extra", DEFAULT, "complete", {
  source: "\\al",
  selection: cursorAt(3),
  maxCandidates: 4294967296,
});
// Other refusals, so that more than one of serde's messages is compared.
add("extra", DEFAULT, "check", { source: "x", nope: 1 });
add("extra", DEFAULT, "check", { source: 1 });
add("extra", DEFAULT, "analyze", { source: "x", cursor: -1 });
add("extra", DEFAULT, "check", { source: "x", mode: "block" });
add("extra", { nope: 1 }, "check", { source: "x" });

// The marker is the cursor; two of them are the ends of a selection.
for (const row of jsonLines("complete/ranking.jsonl")) {
  const parts = row.input.split("\u2038");
  const source = parts.join("");
  const start = parts[0].length;
  const end = parts.length > 2 ? start + parts[1].length : start;
  for (const options of [DEFAULT, ERROR]) {
    addCalls(
      "ranking",
      options,
      source,
      { start, end },
      {
        ...(row.mode === undefined ? {} : { mode: row.mode }),
        ...(row.trigger === undefined ? {} : { trigger: row.trigger }),
        ...(row.macros === undefined ? {} : { macros: row.macros }),
      },
    );
  }
}

/** One line `ok <json>` or `err <json>` for each case, from the native side. */
function native() {
  const input = cases
    .map(({ options, call, request }) =>
      JSON.stringify({
        options: JSON.stringify(options),
        call,
        request: JSON.stringify(request),
      }),
    )
    .join("\n");
  const run = spawnSync(
    "cargo",
    [
      "run",
      "--release",
      "--locked",
      "--quiet",
      "--example",
      "parity",
      "-p",
      "katex-complete-wasm",
    ],
    {
      cwd: join(root, "rust"),
      input: `${input}\n`,
      encoding: "utf8",
      maxBuffer: 256 * 1024 * 1024,
      stdio: ["pipe", "pipe", "inherit"],
    },
  );
  if (run.error !== undefined || run.status !== 0) {
    const why =
      run.error?.code === "ENOENT"
        ? "cargo is not on PATH; install Rust from https://rustup.rs"
        : (run.error?.message ?? run.signal ?? `exit status ${run.status}`);
    fail(`the native example failed: ${why}`);
  }
  const lines = run.stdout.split("\n").slice(0, -1);
  if (lines.length !== cases.length) {
    fail(`${cases.length} requests, but ${lines.length} native answers`);
  }
  return lines;
}

async function load(path) {
  try {
    return await import(pathToFileURL(join(packageDir, path)).href);
  } catch (cause) {
    return fail(`cannot load ${path}; run npm run wasm:parity (${cause})`);
  }
}

/**
 * Asks the built `.wasm` twice: through the glue, whose strings must be the
 * native ones, and through the package, whose values must be what those strings
 * say.
 */
async function wasm() {
  const { createEngine, KatexError } = await load("dist/index.js");
  const { initNode } = await load("dist/node.js");
  await initNode();
  // The same module instance as the package's, so it is loaded already.
  const { WasmEngine } = await load("wasm/katex_complete.js");

  const engines = new Map();
  function engineFor(key, build) {
    let engine = engines.get(key);
    if (engine === undefined) {
      try {
        engine = { built: build() };
      } catch (error) {
        engine = { error };
      }
      engines.set(key, engine);
    }
    if (engine.built === undefined) throw engine.error;
    return engine.built;
  }

  return ({ options, call, request }) => {
    const text = JSON.stringify(options);
    let glue;
    try {
      const engine = engineFor(`glue ${text}`, () => new WasmEngine(text));
      glue = `ok ${engine[call](JSON.stringify(request))}`;
    } catch (thrown) {
      if (typeof thrown !== "string") throw thrown;
      glue = `err ${thrown}`;
    }
    let wrapped;
    try {
      const engine = engineFor(`package ${text}`, () => createEngine(options));
      wrapped = `ok ${JSON.stringify(engine[call](request))}`;
    } catch (error) {
      if (!(error instanceof KatexError) || error.code === "crashed") {
        throw error;
      }
      const { code, message } = error;
      wrapped = `err ${JSON.stringify({ code, message })}`;
    }
    return { glue, wrapped };
  };
}

/** The native line as the package's parsed value would be written again. */
function rewritten(line) {
  const space = line.indexOf(" ");
  const value = JSON.parse(line.slice(space + 1));
  return `${line.slice(0, space)} ${JSON.stringify(value)}`;
}

function describe({ group, call, request, options }) {
  return (
    `${group}: ${call} ${JSON.stringify(request)} ` +
    `with options ${JSON.stringify(options)}`
  );
}

/** The two strings from just before the first character that differs. */
function excerpt(expected, found) {
  let at = 0;
  while (at < expected.length && expected[at] === found[at]) at += 1;
  const from = Math.max(0, at - 60);
  // `toWellFormed` for the half of a surrogate pair that a cut leaves.
  return [expected, found].map((text) =>
    text.slice(from, at + 100).toWellFormed(),
  );
}

const started = performance.now();
console.log("wasm-parity: building and running the native example");
const expected = native();
const ask = await wasm();

const differences = [];
let refusals = 0;
cases.forEach((one, index) => {
  const line = expected[index];
  if (line.startsWith("err ")) refusals += 1;
  let answers;
  try {
    answers = ask(one);
  } catch (error) {
    // A trap: the instance cannot be used again, so this ends the run.
    console.error(error);
    fail(`the .wasm threw on ${describe(one)}`);
  }
  const { glue, wrapped } = answers;
  if (glue !== line) {
    differences.push({ one, side: "glue", pair: excerpt(line, glue) });
  } else if (wrapped !== rewritten(line)) {
    const pair = excerpt(rewritten(line), wrapped);
    differences.push({ one, side: "package", pair });
  }
});

for (const [group, count] of groups) console.log(`  ${group}: ${count}`);
const seconds = ((performance.now() - started) / 1000).toFixed(1);
console.log(
  `wasm-parity: ${cases.length} requests compared (${refusals} of them ` +
    `refusals), ${differences.length} differences, in ${seconds} s`,
);
for (const { one, side, pair } of differences.slice(0, MAX_SHOWN)) {
  console.error(
    `\n${describe(one)}\n` +
      `  native:  ${pair[0]}\n  ${`${side}:`.padEnd(9)}${pair[1]}`,
  );
}
if (differences.length > 0) {
  const counts = new Map();
  for (const { one } of differences) {
    counts.set(one.group, (counts.get(one.group) ?? 0) + 1);
  }
  const perGroup = [...counts].map(([group, n]) => `${group}: ${n}`);
  console.error(
    `\nwasm-parity: showed ${Math.min(MAX_SHOWN, differences.length)} of ` +
      `${differences.length} differences (${perGroup.join("; ")})`,
  );
  process.exitCode = 1;
}
