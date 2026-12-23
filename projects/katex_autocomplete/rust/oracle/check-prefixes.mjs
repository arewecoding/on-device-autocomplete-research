// Checks prefix-gate records: JSON lines {prefix, display, accepted, completed},
// with an optional `macros` object for KaTeX's `macros` option.
// Usage: node rust/oracle/check-prefixes.mjs [--strict=error|default] [file]
// Reads stdin without a file.
import { createReadStream } from "node:fs";
import { createInterface } from "node:readline";

import katex from "katex";

import { parseStrict } from "./strict.mjs";

const { strict, rest } = parseStrict();

// KaTeX warns and prints (\\message) through the console; report on the
// streams directly and keep KaTeX's output out.
console.log = console.warn = console.error = () => {};
const out = (text) => process.stdout.write(`${text}\n`);
const err = (text) => process.stderr.write(`${text}\n`);

const MAX_REPORTED = 50;
// Many prefixes share a completion, so each one is rendered once per mode and
// set of macros.
const caches = new Map();

/** Returns KaTeX's error message, or null if the source renders. */
function renderError(source, displayMode, macros) {
  const setting = `${displayMode} ${JSON.stringify(macros)}`;
  let cache = caches.get(setting);
  if (cache === undefined) {
    cache = new Map();
    caches.set(setting, cache);
  }
  let result = cache.get(source);
  if (result === undefined) {
    try {
      katex.renderToString(source, {
        displayMode,
        throwOnError: true,
        strict,
        trust: false,
        // KaTeX writes \gdef and friends into the object it is given.
        macros: { ...macros },
      });
      result = null;
    } catch (error) {
      result = error.message;
    }
    cache.set(source, result);
  }
  return result;
}

/** Returns why a line fails, or null if it passes. */
function lineFailure(line) {
  let record;
  try {
    record = JSON.parse(line);
  } catch (error) {
    return { kind: "malformed", text: `bad JSON: ${error.message}` };
  }
  const { prefix, display, accepted, completed, macros = {} } = record ?? {};
  if (
    typeof prefix !== "string" ||
    typeof display !== "boolean" ||
    typeof accepted !== "boolean" ||
    typeof completed !== "string" ||
    typeof macros !== "object" ||
    macros === null
  ) {
    return {
      kind: "malformed",
      text: "expected {prefix, display, accepted, completed}",
    };
  }
  const message = renderError(completed, display, macros);
  if (accepted && message === null) {
    return null;
  }
  const detail = [
    `${display ? "display" : "inline"} prefix ${JSON.stringify(prefix)}`,
    `completed ${JSON.stringify(completed)}`,
  ];
  if (!accepted) {
    detail.push("not accepted");
  }
  if (message !== null) {
    detail.push(message);
  }
  return {
    kind: accepted ? "unrenderable" : "rejected",
    text: detail.join("; "),
  };
}

const [file] = rest;
const input =
  file === undefined || file === "-"
    ? process.stdin
    : createReadStream(file, "utf8");

const counts = { rejected: 0, unrenderable: 0, malformed: 0 };
const reported = [];
let total = 0;
let failed = 0;
let lineNumber = 0;

input.on("error", (error) => {
  err(`cannot read ${file ?? "stdin"}: ${error.message}`);
  process.exit(1);
});

for await (const text of createInterface({ input, crlfDelay: Infinity })) {
  lineNumber += 1;
  // Windows PowerShell writes a byte order mark at the start of UTF-8 files.
  const line = lineNumber === 1 ? text.replace(/^\uFEFF/, "") : text;
  if (line.trim() === "") {
    continue;
  }
  total += 1;
  const failure = lineFailure(line);
  if (failure !== null) {
    failed += 1;
    counts[failure.kind] += 1;
    if (reported.length < MAX_REPORTED) {
      reported.push(`line ${lineNumber}: ${failure.text}`);
    }
  }
}

out(
  `${total} lines, ${total - failed} passed, ${failed} failed ` +
    `(${counts.rejected} rejected, ${counts.unrenderable} unrenderable, ` +
    `${counts.malformed} malformed)`,
);
for (const entry of reported) {
  err(`- ${entry}`);
}
if (failed > reported.length) {
  err(`- ... and ${failed - reported.length} more`);
}
// An empty input means the producer broke, so it must not pass.
if (failed > 0 || total === 0) {
  process.exitCode = 1;
}
