// The notes run: how well check() agrees with KaTeX on the formulas of a folder
// of private Markdown notes. See rust/oracle/README.md and
// docs/rust-checker-design.md, section 4.5.
// Usage: node rust/oracle/notes.mjs [--folder NAME]
// Not through plain `npm run`, whose banner would print the folder name.
//
// Privacy: the output holds counts and closed ids only. Nothing read from the
// notes (formulas, file or folder names, error messages) may reach stdout or
// stderr. Formulas go only into the file named by KATEX_NOTES_REPORT.
import { execFileSync, spawnSync } from "node:child_process";
import {
  lstatSync,
  readdirSync,
  readFileSync,
  realpathSync,
  statSync,
  writeFileSync,
} from "node:fs";
import { dirname, isAbsolute, join, relative, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";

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
  process.stderr.write(`notes run failed: ${errorType(error)}\n`);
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
const projectRoot = resolve(here, "../..");
const rustDirectory = join(projectRoot, "rust");

const SETTINGS = ["warn", "error"];
/** Validity agreement must be at least this many per thousand. */
const PASS_PER_MILLE = 995;
/** The first line of a report, by which an earlier one may be overwritten. */
const REPORT_HEADER = "katex notes report";
/** A miss in a longer formula gets the construct "other". */
const MAX_PROBED_TOKENS = 600;

// ---------------------------------------------------------------- Extraction

/** Any list markers that may stand before a fence or a quote marker. */
const LIST = String.raw`(?:(?:[-*+]|\d{1,9}[.)])[ \t]+)*`;
const QUOTE_PREFIX = new RegExp(String.raw`^[ \t]*${LIST}(?:>[ \t]?)+`);
const FENCE_OPENER = new RegExp(
  String.raw`^[ \t]*${LIST}(?:(\`{3,})[^\`]*|(~{3,}).*)$`,
);

/**
 * The display formula open after `line`, given the one open before it. One
 * `holds` if its opener starts or ends its line: only then is a later `>` math.
 * A `$$` in the middle of a line may well be prose.
 */
function displayAfter(line, open) {
  let from = 0;
  if (open !== null) {
    const end = findCloser(line, 0, line.length, open.closer);
    if (end < 0) return open;
    from = end + 2;
  }
  const rest = line.slice(from);
  let next = null;
  formulasIn(rest, [], (index, closer) => {
    const holds =
      (from === 0 && rest.slice(0, index).trim() === "") ||
      rest.slice(index + 2).trim() === "";
    if (next === null || (holds && !next.holds)) next = { closer, holds };
  });
  return next;
}

/**
 * The text of a Markdown file as segments that formulas cannot cross: fenced
 * code blocks are removed, and block quote markers are stripped.
 */
function segments(text) {
  const result = [];
  let lines = [];
  let depth = 0;
  let fence = null;
  // Inside a display formula, a leading `>` is math, not a quote marker.
  let display = null;
  const flush = () => {
    if (lines.length > 0) result.push(lines.join("\n"));
    lines = [];
    display = null;
  };
  for (const raw of text.split("\n")) {
    let line = raw;
    let quoted = 0;
    if (!display?.holds) {
      const prefix = QUOTE_PREFIX.exec(raw)?.[0] ?? "";
      quoted = prefix.split(">").length - 1;
      line = raw.slice(prefix.length);
    } else if (depth > 0) {
      let left = depth;
      while (left > 0 && /^[ \t]*>/.test(line)) {
        line = line.replace(/^[ \t]*>[ \t]?/, "");
        left -= 1;
      }
      quoted = depth - left;
    }
    if (quoted !== depth) {
      flush();
      // A fence inside a quote ends with the quote.
      if (fence && quoted < depth) fence = null;
      depth = quoted;
    }
    if (fence) {
      const close = /^[ \t]*(`+|~+)[ \t]*$/.exec(line)?.[1];
      if (close && close[0] === fence[0] && close.length >= fence.length) {
        fence = null;
      }
      continue;
    }
    const open = FENCE_OPENER.exec(line);
    if (open) {
      flush();
      fence = open[1] ?? open[2];
      continue;
    }
    lines.push(line);
    // A blank line ends the guess, so that a stray `$$` hides no quote.
    display = line.trim() === "" ? null : displayAfter(line, display);
  }
  flush();
  return result;
}

/**
 * The offset of `closer` from `from`, or -1. Escape pairs are skipped, and a
 * closer inside braces counts only if none is outside them.
 */
function findCloser(text, from, limit, closer, accept = () => true) {
  let depth = 0;
  let inBraces = -1;
  for (let i = from; i < limit; i += 1) {
    if (text.startsWith(closer, i) && accept(i)) {
      if (depth <= 0) return i;
      if (inBraces < 0) inBraces = i;
    }
    if (text[i] === "\\") i += 1;
    else if (text[i] === "{") depth += 1;
    else if (text[i] === "}") depth -= 1;
  }
  return inBraces;
}

/**
 * The formulas of one segment, as `{ source, display }`. A display opener
 * without a closer goes to `unclosed`, with the closer it waits for.
 */
function formulasIn(text, found, unclosed = () => {}) {
  const blank = /\n[ \t]*(?=\n)/g;
  let paragraph = -1;
  /** Where the paragraph that holds `i` ends. */
  const paragraphEnd = (i) => {
    if (paragraph < i) {
      blank.lastIndex = i;
      paragraph = blank.exec(text)?.index ?? text.length;
    }
    return paragraph;
  };
  const take = (start, end, display) =>
    found.push({ source: text.slice(start, end), display });
  let i = 0;
  while (i < text.length) {
    const c = text[i];
    if (c === "\\") {
      const next = text[i + 1];
      if (next === "(" || next === "[") {
        const display = next === "[";
        const end = findCloser(
          text,
          i + 2,
          display ? text.length : paragraphEnd(i),
          display ? "\\]" : "\\)",
        );
        if (end >= 0) {
          take(i + 2, end, display);
          i = end + 2;
          continue;
        }
        if (display) unclosed(i, "\\]");
      }
      i += 2;
    } else if (c === "`") {
      const run = /`+/y;
      run.lastIndex = i;
      const ticks = run.exec(text)[0];
      const closer = new RegExp(`(?<!\`)${ticks}(?!\`)`, "g");
      closer.lastIndex = i + ticks.length;
      const match = closer.exec(text);
      const closed = match && match.index < paragraphEnd(i);
      i = (closed ? match.index : i) + ticks.length;
    } else if (c !== "$") {
      i += 1;
    } else if (text[i + 1] === "$") {
      const end = findCloser(text, i + 2, text.length, "$$");
      if (end >= 0) take(i + 2, end, true);
      else unclosed(i, "$$");
      i = end >= 0 ? end + 2 : i + 2;
    } else {
      let end = -1;
      if (/\S/.test(text[i + 1] ?? "")) {
        end = findCloser(text, i + 1, paragraphEnd(i), "$");
        // The first `$` found has to qualify, or the opener is a dollar sign.
        if (
          end >= 0 &&
          (/\s/.test(text[end - 1]) || /[0-9]/.test(text[end + 1] ?? ""))
        ) {
          end = -1;
        }
      }
      if (end >= 0) take(i + 1, end, false);
      i = end >= 0 ? end + 1 : i + 1;
    }
  }
}

function extract(markdown) {
  const found = [];
  for (const segment of segments(markdown.replace(/\r\n?/g, "\n"))) {
    formulasIn(segment, found);
  }
  return found;
}

/** The Markdown files under `root`, with the top-level folder of each. */
function markdownFiles(root) {
  const files = [];
  let unreadable = 0;
  const walk = (directory, folder) => {
    let entries;
    try {
      entries = readdirSync(directory, { withFileTypes: true });
    } catch (error) {
      if (folder === null) throw error;
      unreadable += 1;
      return;
    }
    entries.sort((a, b) => (a.name < b.name ? -1 : 1));
    for (const entry of entries) {
      const path = join(directory, entry.name);
      if (entry.isDirectory()) {
        walk(path, folder ?? entry.name);
      } else if (entry.isFile() && /\.md$/i.test(entry.name)) {
        files.push({ path, folder: folder ?? "." });
      }
    }
  };
  walk(root, null);
  return { files, unreadable };
}

// ---------------------------------------------------------------- Report file

/** `path` with the links of its existing part resolved. */
function realPath(path) {
  try {
    return realpathSync.native(path);
  } catch {
    // A link to nothing could lead anywhere.
    let dangling = false;
    try {
      dangling = lstatSync(path).isSymbolicLink();
    } catch {
      // It does not exist.
    }
    if (dangling || dirname(path) === path) {
      throw new Refusal("KATEX_NOTES_REPORT cannot be resolved");
    }
    return join(realPath(dirname(path)), relative(dirname(path), path));
  }
}

/** The git directory that all worktrees of the repository of `cwd` share. */
function gitDirectory(cwd) {
  try {
    const text = execFileSync("git", ["rev-parse", "--git-common-dir"], {
      cwd,
      encoding: "utf8",
      stdio: ["ignore", "pipe", "ignore"],
    });
    return realpathSync.native(resolve(cwd, text.trim()));
  } catch {
    return null;
  }
}

/** Whether `directory` or one above it is `root`, by file identity. */
function isWithin(directory, root) {
  const identity = (path) => {
    try {
      const { dev, ino } = statSync(path, { bigint: true });
      return `${dev} ${ino}`;
    } catch {
      return null;
    }
  };
  const wanted = identity(root);
  if (wanted === null) return false;
  for (let path = directory; ; path = dirname(path)) {
    if (identity(path) === wanted) return true;
    if (dirname(path) === path) return false;
  }
}

/** Whether there is nothing at `path`, or a report of an earlier run. */
function mayOverwrite(path) {
  try {
    return readFileSync(path, "utf8").startsWith(`${REPORT_HEADER}\n`);
  } catch (error) {
    return error.code === "ENOENT";
  }
}

/**
 * The report path, or a refusal if writing it could put formulas into this
 * repository or destroy a note.
 */
function reportPath(value, notes) {
  // A network or device path can name a local folder in another way.
  const plain = (path) => {
    if (/^[\\/]{2}/.test(path)) {
      throw new Refusal("KATEX_NOTES_REPORT is a UNC or device path; refusing");
    }
  };
  plain(value);
  const path = realPath(resolve(value));
  plain(path);
  let directory = dirname(path);
  while (dirname(directory) !== directory) {
    try {
      if (statSync(directory).isDirectory()) break;
    } catch {
      // Look further up.
    }
    directory = dirname(directory);
  }
  const inside = (root) => {
    const rest = relative(root, path);
    return rest !== ".." && !rest.startsWith(`..${sep}`) && !isAbsolute(rest);
  };
  const own = gitDirectory(projectRoot);
  // Without git, the repository root is the nearest folder with `.git`.
  let root = projectRoot;
  while (dirname(root) !== root) {
    try {
      lstatSync(join(root, ".git"));
      break;
    } catch {
      root = dirname(root);
    }
  }
  if (dirname(root) === root) root = projectRoot;
  if (
    inside(realpathSync.native(root)) ||
    (own !== null && gitDirectory(directory) === own)
  ) {
    throw new Refusal(
      "KATEX_NOTES_REPORT resolves inside the repository; refusing",
    );
  }
  if (isWithin(directory, notes)) {
    throw new Refusal(
      "KATEX_NOTES_REPORT resolves inside KATEX_NOTES_DIR; refusing",
    );
  }
  // Writing there would fail only after the whole run.
  if (directory !== dirname(path)) {
    throw new Refusal(
      "KATEX_NOTES_REPORT is in a folder that does not exist; refusing",
    );
  }
  if (!mayOverwrite(path)) {
    throw new Refusal(
      "KATEX_NOTES_REPORT names a file that is not a report; refusing",
    );
  }
  return path;
}

// ---------------------------------------------------------------- The checker

/** The names of `ErrorKind`, so that no other text of the child is printed. */
function errorKinds() {
  const types = readFileSync(
    join(rustDirectory, "crates/katex-complete/src/grammar/types.rs"),
    "utf8",
  );
  const body = /pub enum ErrorKind \{([^}]*)\}/.exec(types)?.[1] ?? "";
  return new Set(body.match(/^\s*[A-Z][A-Za-z]*(?=,)/gm)?.map((s) => s.trim()));
}

// Stands in for a checker that panics and quotes its input. For the self-test.
const CRASHING_CHILD = `
  let input = "";
  process.stdin.on("data", (chunk) => (input += chunk));
  process.stdin.on("end", () => {
    process.stdout.write(input);
    process.stderr.write("panic at row 1\\n" + input);
    process.exitCode = 101;
  });
`;

// Stands in for a checker whose output quotes its input wherever that of
// check.rs has an id: every row is a miss. For the self-test.
const FORGING_CHILD = `
  let input = "";
  process.stdin.on("data", (chunk) => (input += chunk));
  process.stdin.on("end", () => {
    const rows = input.split("\\n").filter(Boolean).map((line) => JSON.parse(line));
    const one = process.env.KATEX_NOTES_TEST_FORGE === "one-lenient";
    for (const setting of ["warn", "error"]) {
      let agree = 0;
      const refused = rows.findIndex((row) => (row[setting] || row.warn)[0] !== "ok");
      rows.forEach((row, i) => {
        const [kind] = row[setting] || row.warn;
        if (one && i !== refused) {
          agree += 1;
          return;
        }
        const miss = kind === "ok"
          ? "over-strict, KaTeX ok, Rust " + process.env.KATEX_NOTES_TEST_FORGE
          : "over-lenient, KaTeX x, Rust accepted";
        console.log("row " + (i + 1) + " " + setting + ": " + miss);
      });
      console.log("  stdin " + rows.length + " " + agree + " 0 0 0%");
    }
  });
`;

/**
 * Pipes rows to examples/check.rs. Returns its misses by row and setting, or
 * null if it did not check every row, with the row it panicked at if it did.
 */
function runChecker(rows, kinds) {
  const crash = process.env.KATEX_NOTES_TEST_CRASH === "1";
  const standIn = crash
    ? CRASHING_CHILD
    : process.env.KATEX_NOTES_TEST_FORGE && FORGING_CHILD;
  const [command, args] = standIn
    ? [process.execPath, ["-e", standIn]]
    : ["cargo", ["run", "--release", "--quiet", "--example", "check"]];
  const child = spawnSync(command, args, {
    cwd: rustDirectory,
    input: rows.map((row) => `${JSON.stringify(row)}\n`).join(""),
    encoding: "utf8",
    maxBuffer: 1 << 29,
    // stderr is captured and dropped: a panic message can quote a row.
    stdio: ["pipe", "pipe", "pipe"],
  });
  const misses = new Map();
  if (child.error || child.status !== 0) {
    // Only the number is taken: the rest of stderr can quote a row.
    const at = /^panic at row (\d+)\r?$/m.exec(child.stderr ?? "")?.[1];
    const panic = at === undefined ? null : Number(at);
    return { status: child.status, misses: null, panic };
  }
  const line =
    /^row (\d+) (warn|error): (over-strict|over-lenient), KaTeX [a-z0-9-]+, Rust ([A-Za-z]+|accepted)\r?$/gm;
  for (const [, row, setting, direction, kind] of child.stdout.matchAll(line)) {
    misses.set(`${Number(row) - 1} ${setting}`, {
      direction,
      kind: kind === "accepted" || kinds.has(kind) ? kind : "unknown",
    });
  }
  // The report holds one `stdin` validity line per setting.
  const totals = [
    ...child.stdout.matchAll(
      /^ {2}stdin +(\d+) +(\d+) +\d+ +\d+ +[\d.]+%\r?$/gm,
    ),
  ];
  const complete =
    totals.length === SETTINGS.length &&
    totals.every(([, count, agree], index) => {
      const setting = SETTINGS[index];
      const missed = rows.filter((_, i) => misses.has(`${i} ${setting}`));
      return (
        Number(count) === rows.length &&
        Number(count) - Number(agree) === missed.length
      );
    });
  return { status: child.status, misses: complete ? misses : null };
}

// ---------------------------------------------------------------- Constructs

/** The closed sets of command and environment names. */
function catalogNames() {
  const data = join(projectRoot, "packages/katex-language-profile/data");
  const read = (name) => JSON.parse(readFileSync(join(data, name), "utf8"));
  const catalog = read("katex-catalog.json");
  const grammar = read("katex-grammar.json");
  const entries = [...catalog.entries, ...catalog.excluded];
  const environments = new Set(grammar.environments.map((e) => e.name));
  const commands = new Set(
    [...entries, ...grammar.commands]
      .map((e) => e.name)
      .filter((name) => name.startsWith("\\")),
  );
  for (const name of ["\\begin", "\\end"]) commands.add(name);
  return { commands, environments };
}

/**
 * The command or environment at token `index` or, failing that, the nearest
 * one before it.
 */
function constructAt(tokens, index, names) {
  for (let i = index; i >= 0; i -= 1) {
    const { text } = tokens[i];
    if (text === "\\begin" || text === "\\end") {
      let name = "";
      for (let j = i + 2; j < tokens.length && tokens[j].text !== "}"; j += 1) {
        name += tokens[j].text;
      }
      return names.environments.has(name) ? `environment ${name}` : text;
    }
    if (names.commands.has(text)) return text;
  }
  return "other";
}

/**
 * Sets `construct` and `offset` of each miss. KaTeX's position anchors an
 * over-lenient one. The checker prints no span, so an over-strict one is
 * anchored at the token from which every longer prefix gives its `ErrorKind`.
 */
function attribute(misses, rows, tokenize, kinds) {
  const names = catalogNames();
  const probes = [];
  const lexed = misses.map((miss) => {
    const { source } = rows[miss.row];
    let tokens = [];
    try {
      tokens = tokenize(source);
    } catch {
      // The construct stays "other".
    }
    if (tokens.length > MAX_PROBED_TOKENS) tokens = [];
    miss.construct = "other";
    miss.offset = null;
    if (miss.direction === "over-strict") {
      miss.first = probes.length;
      for (const { end } of tokens) {
        probes.push({
          source: source.slice(0, end),
          display: rows[miss.row].display,
          warn: ["ok"],
          error: ["ok"],
        });
      }
    }
    return tokens;
  });
  const probed = probes.length > 0 ? runChecker(probes, kinds).misses : null;
  for (const [n, miss] of misses.entries()) {
    const tokens = lexed[n];
    let index = tokens.length - 1;
    if (miss.direction === "over-strict") {
      if (probed === null) continue;
      while (
        index > 0 &&
        probed.get(`${miss.first + index - 1} ${miss.setting}`)?.kind ===
          miss.kind
      ) {
        index -= 1;
      }
    } else {
      const [kind, position] =
        rows[miss.row][miss.setting] ?? rows[miss.row].warn;
      if (kind === "token") {
        index = tokens.findLastIndex((token) => token.start <= position);
      }
    }
    if (index >= 0) {
      miss.offset = tokens[index].start;
      miss.construct = constructAt(tokens, index, names);
    }
  }
}

// ---------------------------------------------------------------- The run

const emptyCount = () => ({
  rows: 0,
  overStrict: 0,
  overLenient: 0,
  rejected: 0,
  crash: 0,
});

/** The percentage, cut off so that a failure never shows as the threshold. */
function percent(part, whole) {
  if (whole === 0) return "100.00%";
  return `${(Math.floor((10000 * part) / whole) / 100).toFixed(2)}%`;
}

function parseArguments(args) {
  if (args.length === 0) return null;
  if (args.length === 2 && args[0] === "--folder") return args[1];
  throw new Refusal("usage: node rust/oracle/notes.mjs [--folder NAME]");
}

async function main() {
  const root = process.env.KATEX_NOTES_DIR;
  if (!root) {
    out("notes run skipped: KATEX_NOTES_DIR is not set");
    return;
  }
  const filter = parseArguments(process.argv.slice(2));
  const report = process.env.KATEX_NOTES_REPORT
    ? reportPath(process.env.KATEX_NOTES_REPORT, resolve(root))
    : null;
  const { label, tokenize } = await import("./label.mjs");
  const kinds = errorKinds();

  const { files, unreadable } = markdownFiles(resolve(root));
  const folders = [...new Set(files.map((file) => file.folder))].sort();
  if (filter !== null && !folders.includes(filter)) {
    throw new Refusal("no Markdown files in the folder given to --folder");
  }
  const decoder = new TextDecoder("utf-8", { fatal: true });
  let notUtf8 = 0;
  let unreadableFiles = unreadable;
  let read = 0;
  // Every distinct formula, and every place one was found.
  const uniques = new Map();
  const occurrences = [];
  for (const file of files) {
    if (filter !== null && file.folder !== filter) continue;
    let bytes;
    try {
      bytes = readFileSync(file.path);
    } catch {
      unreadableFiles += 1;
      continue;
    }
    let text;
    try {
      text = decoder.decode(bytes);
    } catch {
      notUtf8 += 1;
      continue;
    }
    read += 1;
    for (const { source, display } of extract(text)) {
      const key = JSON.stringify([source, display]);
      if (!uniques.has(key)) uniques.set(key, { source, display });
      occurrences.push({ key, folder: folders.indexOf(file.folder) });
    }
  }

  // The rows the checker reads, one per distinct formula.
  const rows = [];
  for (const unique of uniques.values()) {
    const { source, display } = unique;
    if (source.trim() === "") {
      unique.excluded = "empty";
      continue;
    }
    try {
      // Stands in for an oracle whose error quotes its input. For the
      // self-test.
      if (process.env.KATEX_NOTES_TEST_ORACLE_ERROR === "1") {
        throw new Error(source);
      }
      const warn = label(source, display, "warn");
      const error = label(source, display, "error");
      unique.row = rows.length;
      rows.push(
        JSON.stringify(warn) === JSON.stringify(error)
          ? { source, display, warn }
          : { source, display, warn, error },
      );
    } catch {
      unique.excluded = "oracle-error";
    }
  }

  const checked = rows.length > 0 ? runChecker(rows, kinds) : { misses: null };
  if (rows.length > 0 && checked.misses === null) {
    const status = Number.isInteger(checked.status) ? checked.status : "none";
    out(`checker crashes: 1 (exit status ${status}, its output is dropped)`);
    const row = rows[checked.panic - 1];
    if (row === undefined) {
      out("to see why, run: cargo build --release --example check");
    } else if (report === null) {
      out(`panic at row ${checked.panic}`);
      out("set KATEX_NOTES_REPORT to have its formula written to a file");
    } else {
      out(`panic at row ${checked.panic}`);
      const detail = `panic at row ${checked.panic}, display ${row.display}`;
      writeFileSync(
        report,
        `${REPORT_HEADER}\n${detail}\n  ${JSON.stringify(row.source)}\n`,
      );
      out("its formula is written to KATEX_NOTES_REPORT");
    }
    process.exitCode = 1;
    return;
  }

  // Count every occurrence, and each distinct formula once.
  const misses = [];
  const missOf = new Map();
  for (const [key, miss] of checked.misses ?? []) {
    const [row, setting] = key.split(" ");
    const entry = { row: Number(row), setting, ...miss, all: 0 };
    entry.folders = new Set();
    misses.push(entry);
    missOf.set(key, entry);
  }
  const counts = Object.fromEntries(
    SETTINGS.map((setting) => [
      setting,
      { all: emptyCount(), unique: emptyCount() },
    ]),
  );
  const excluded = {
    empty: { all: 0, unique: 0 },
    "oracle-error": { all: 0, unique: 0 },
  };
  const perFolder = folders.map(() => ({ all: 0, unique: new Set() }));
  const seen = new Set();
  for (const { key, folder } of occurrences) {
    const unique = uniques.get(key);
    const first = !seen.has(key);
    seen.add(key);
    perFolder[folder].all += 1;
    perFolder[folder].unique.add(key);
    const scopes = first ? ["all", "unique"] : ["all"];
    if (unique.excluded) {
      for (const scope of scopes) excluded[unique.excluded][scope] += 1;
      continue;
    }
    for (const setting of SETTINGS) {
      const record = rows[unique.row][setting] ?? rows[unique.row].warn;
      const miss = missOf.get(`${unique.row} ${setting}`);
      if (miss) {
        miss.all += 1;
        miss.folders.add(folder);
      }
      for (const scope of scopes) {
        const count = counts[setting][scope];
        count.rows += 1;
        count.rejected += record[0] === "ok" ? 0 : 1;
        count.crash += record[0] === "crash" ? 1 : 0;
        count.overStrict += miss?.direction === "over-strict" ? 1 : 0;
        count.overLenient += miss?.direction === "over-lenient" ? 1 : 0;
      }
    }
  }
  attribute(misses, rows, tokenize, kinds);

  out(
    `notes: ${read} Markdown files read, ${notUtf8} not UTF-8, ${unreadableFiles} unreadable`,
  );
  out(`folder filter: ${filter === null ? "none" : "one folder"}`);
  out("top-level folders (names are in the report file only): all / unique");
  for (const [index, { all, unique }] of perFolder.entries()) {
    if (filter === null || folders[index] === filter) {
      out(`  folder ${index + 1}: ${all} / ${unique.size}`);
    }
  }
  out(`formulas: ${occurrences.length} / ${uniques.size}`);
  out(
    `excluded: ${Object.entries(excluded)
      .map(([name, c]) => `${name} ${c.all} / ${c.unique}`)
      .join(", ")}`,
  );
  const verdicts = [];
  for (const setting of SETTINGS) {
    out(`\n== setting ${setting}`);
    out(
      "           rows    agree  over-strict  over-lenient  agreement  KaTeX rejects  of them crash",
    );
    for (const scope of ["all", "unique"]) {
      const c = counts[setting][scope];
      const agree = c.rows - c.overStrict - c.overLenient;
      out(
        `  ${scope.padEnd(6)}${String(c.rows).padStart(7)}${String(agree).padStart(9)}` +
          `${String(c.overStrict).padStart(13)}${String(c.overLenient).padStart(14)}` +
          `${percent(agree, c.rows).padStart(11)}${String(c.rejected).padStart(15)}` +
          `${String(c.crash).padStart(15)}`,
      );
    }
    const u = counts[setting].unique;
    const agree = u.rows - u.overStrict - u.overLenient;
    // Nothing measured is no pass.
    const pass =
      u.rows === 0
        ? null
        : agree * 1000 >= u.rows * PASS_PER_MILLE && u.overLenient === 0;
    verdicts.push({ setting, pass });
  }

  const groups = new Map();
  for (const miss of misses) {
    const record = rows[miss.row][miss.setting] ?? rows[miss.row].warn;
    miss.class = record[0] === "ok" ? "ok" : record[3];
    const group = `${miss.setting} ${miss.direction}, KaTeX ${miss.class}, Rust ${miss.kind}, ${miss.construct}`;
    const sum = groups.get(group) ?? { all: 0, unique: 0 };
    sum.all += miss.all;
    sum.unique += 1;
    groups.set(group, sum);
  }
  out("\nmisses (setting direction, class, kind, construct): all / unique");
  for (const [group, sum] of [...groups].sort(
    (a, b) => b[1].unique - a[1].unique || (a[0] < b[0] ? -1 : 1),
  )) {
    out(`  ${group}: ${sum.all} / ${sum.unique}`);
  }
  if (groups.size === 0) out("  none");

  out(
    `\ncriterion (unique: agreement >= ${PASS_PER_MILLE / 10}% and no over-lenient row): ${verdicts
      .map(({ setting, pass }) => {
        const verdict =
          pass === null ? "not evaluated (no rows)" : pass ? "pass" : "FAIL";
        return `${setting} ${verdict}`;
      })
      .join(", ")}`,
  );
  if (verdicts.some(({ pass }) => !pass)) process.exitCode = 1;

  if (report !== null) {
    const lines = [
      REPORT_HEADER,
      ...folders.map((name, i) => `folder ${i + 1}: ${JSON.stringify(name)}`),
    ];
    for (const miss of misses) {
      const { source, display } = rows[miss.row];
      lines.push(
        "",
        `${miss.setting} ${miss.direction}, KaTeX ${miss.class}, Rust ${miss.kind}, ${miss.construct}`,
        `  count ${miss.all}, folders ${[...miss.folders].map((f) => f + 1).join(" ")}, display ${display}, anchor ${miss.offset}`,
        `  ${JSON.stringify(source)}`,
      );
    }
    writeFileSync(report, `${lines.join("\n")}\n`);
    out("formula-level detail written to KATEX_NOTES_REPORT");
  }
}

try {
  await main();
} catch (error) {
  if (!(error instanceof Refusal)) fail(error);
  process.stderr.write(`${error.text}\n`);
  process.exitCode = 1;
}
