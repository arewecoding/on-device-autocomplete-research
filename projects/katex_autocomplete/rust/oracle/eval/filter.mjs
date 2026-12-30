// Filters harvested formulas into formulas.jsonl
// (docs/rust-release-design.md, section 4.2).
// Usage: node rust/oracle/eval/filter.mjs [--out FILE] [--counts FILE] [FILE...]
//        node rust/oracle/eval/filter.mjs --stamp KEYS [--out FILE] FILE
// Reads harvest.py rows (stdin without a FILE), keeps what KaTeX renders under
// both strictness settings, and counts every rejection under its first reason.
// A harvested row that asks for trust is rejected: without it KaTeX draws an
// error in place of the command instead of failing.
// A row with an id (the seed formulas) keeps it; others get <origin>-NNNN.
// --stamp copies the final unit and split of `katex-eval cut --keys` into the
// rows, which only the Rust code computes (near-duplicates share a unit).
import { readFileSync, writeFileSync } from "node:fs";
import { pathToFileURL } from "node:url";

import katex from "katex";

import { parseStrict, SETTINGS } from "../strict.mjs";

const STRICT = SETTINGS.map(
  (setting) => parseStrict([`--strict=${setting}`]).strict,
);

/** Why a row is rejected, in the order the checks run. */
export const REASONS = [
  "escape-swallowed",
  "control-character",
  "katex",
  "too-few-tokens",
  "no-control-word",
  "too-long",
  "duplicate",
  "needs-trust",
];

// KaTeX's tokens: space, comment, \verb, control word, control symbol, then one
// character with its combining marks.
const TOKEN =
  /([ \r\n\t]+)|(%[^\n]*\n?)|(\\verb\*?([^a-zA-Z*\s]).*?\4|\\[a-zA-Z@]+|\\[\s\S]|[\s\S][\u0300-\u036f]*)/gu;

/** The tokens of a formula, spaces and comments left out. */
export function tokens(source) {
  return [...source.matchAll(TOKEN)].flatMap((match) =>
    match[3] === undefined ? [] : [match[3]],
  );
}

function renders(source, displayMode) {
  // KaTeX warns and prints (\message) through the console.
  const { log, warn, error } = console;
  console.log = console.warn = console.error = () => {};
  try {
    for (const strict of STRICT) {
      katex.renderToString(source, {
        displayMode,
        strict,
        throwOnError: true,
        trust: false,
      });
    }
    return true;
  } catch {
    return false;
  } finally {
    Object.assign(console, { log, warn, error });
  }
}

/** Whether a formula that renders holds a command that needs trust. */
function needsTrust(source, displayMode) {
  let asked = false;
  // KaTeX prints (\message) through the console.
  const { log, warn, error } = console;
  console.log = console.warn = console.error = () => {};
  try {
    katex.renderToString(source, {
      displayMode,
      strict: "ignore",
      trust: () => {
        asked = true;
        return false;
      },
    });
  } finally {
    Object.assign(console, { log, warn, error });
  }
  return asked;
}

/** The kept rows, and the number rejected for each reason. */
export function filterRows(rows) {
  const rejected = Object.fromEntries(REASONS.map((reason) => [reason, 0]));
  const seen = new Set();
  const numbers = new Map();
  const kept = [];
  for (const row of rows) {
    let { source } = row;
    let wrapped = false;
    const reject = (reason) => {
      rejected[reason] += 1;
    };
    // harvest.py saw a "\t", "\n" or the like eat the start of a command.
    if (row.swallowed) {
      reject("escape-swallowed");
      continue;
    }
    // A form feed here is a "\f" that a string without r"" swallowed.
    if (/[\u0000-\u0008\u000b-\u001f\u007f]/.test(source)) {
      reject("control-character");
      continue;
    }
    if (!renders(source, row.display)) {
      const aligned = `\\begin{aligned}\n${source}\n\\end{aligned}`;
      if (!row.wrap || !renders(aligned, row.display)) {
        reject("katex");
        continue;
      }
      source = aligned;
      wrapped = true;
    }
    const all = tokens(source);
    const key = all.join("\u001f");
    if (all.length < 3) {
      reject("too-few-tokens");
    } else if (!all.some((token) => /^\\[a-zA-Z@]/.test(token))) {
      reject("no-control-word");
    } else if (Buffer.byteLength(source) > 1000) {
      reject("too-long");
    } else if (seen.has(key)) {
      reject("duplicate");
    } else {
      seen.add(key);
      let { id } = row;
      if (!id) {
        const number = (numbers.get(row.origin) ?? 0) + 1;
        numbers.set(row.origin, number);
        id = `${row.origin}-${String(number).padStart(4, "0")}`;
      }
      const { display, origin, path, object, unit } = row;
      // Checked after the id, so that the other rows keep theirs. The seed
      // formulas hold such commands on purpose.
      if (origin !== "invented" && needsTrust(source, display)) {
        reject("needs-trust");
        continue;
      }
      kept.push({
        id,
        source,
        display,
        origin,
        path,
        object,
        unit,
        ...(wrapped && { wrapped }),
      });
    }
  }
  return { kept, rejected };
}

/** The rows with the unit and split of their `keys.jsonl` row. */
export function stampRows(rows, keys) {
  const byId = new Map(keys.map((key) => [key.formula, key]));
  return rows.map((row) => {
    const key = byId.get(row.id);
    if (!key) throw new Error(`no key for ${row.id}`);
    return { ...row, unit: key.unit, split: key.split };
  });
}

function parse(text) {
  return text
    .replace(/^\uFEFF/, "")
    .split(/\r?\n/)
    .filter((line) => line.trim() !== "")
    .map((line) => JSON.parse(line));
}

const lines = (rows) => rows.map((row) => `${JSON.stringify(row)}\n`).join("");

function main(args) {
  const options = {};
  const files = [];
  for (let index = 0; index < args.length; index += 1) {
    const argument = args[index];
    if (["--out", "--counts", "--stamp"].includes(argument)) {
      options[argument.slice(2)] = args[(index += 1)];
      if (!options[argument.slice(2)]) throw new Error(`${argument}: no file`);
    } else if (argument.startsWith("--")) {
      throw new Error(`unknown flag ${argument}`);
    } else {
      files.push(argument);
    }
  }
  const read = (file) => parse(readFileSync(file, "utf8"));
  const rows = files.length > 0 ? files.flatMap(read) : read(0);
  const write = (text) => {
    if (options.out) writeFileSync(options.out, text);
    else process.stdout.write(text);
  };
  if (options.stamp) {
    write(lines(stampRows(rows, read(options.stamp))));
    return;
  }
  const { kept, rejected } = filterRows(rows);
  write(lines(kept));
  const counts = `${JSON.stringify({
    katex: katex.version,
    read: rows.length,
    kept: kept.length,
    wrapped: kept.filter((row) => row.wrapped).length,
    rejected,
  })}\n`;
  if (options.counts) writeFileSync(options.counts, counts);
  else process.stderr.write(counts);
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  try {
    main(process.argv.slice(2));
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}
