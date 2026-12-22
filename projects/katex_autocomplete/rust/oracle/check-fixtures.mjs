// Verifies rust/fixtures/grammar/*.jsonl ({source, display, valid}) against KaTeX.
// Usage: node rust/oracle/check-fixtures.mjs
import { readdirSync, readFileSync } from "node:fs";

import katex from "katex";

// KaTeX warns and prints (\\message) through the console; report on the
// streams directly and keep KaTeX's output out.
console.log = console.warn = console.error = () => {};
const out = (text) => process.stdout.write(`${text}\n`);
const err = (text) => process.stderr.write(`${text}\n`);

const directory = new URL("../fixtures/grammar/", import.meta.url);

/** Returns KaTeX's error message, or null if the source renders. */
function renderError(source, displayMode) {
  try {
    katex.renderToString(source, {
      displayMode,
      throwOnError: true,
      strict: "error",
      trust: false,
    });
    return null;
  } catch (error) {
    return error.message;
  }
}

function parseFixture(line) {
  const fixture = JSON.parse(line);
  const { source, display, valid } = fixture ?? {};
  if (
    typeof source !== "string" ||
    typeof display !== "boolean" ||
    typeof valid !== "boolean"
  ) {
    throw new TypeError(
      "expected {source: string, display: boolean, valid: boolean}",
    );
  }
  return fixture;
}

const files = readdirSync(directory)
  .filter((name) => name.endsWith(".jsonl"))
  .sort();
const failures = [];
let total = 0;

for (const file of files) {
  const lines = readFileSync(new URL(file, directory), "utf8").split(/\r?\n/);
  for (const [index, line] of lines.entries()) {
    if (line.trim() === "") {
      continue;
    }
    total += 1;
    const where = `${file}:${index + 1}`;
    let fixture;
    try {
      fixture = parseFixture(line);
    } catch (error) {
      failures.push(`${where}: bad fixture: ${error.message}`);
      continue;
    }
    const message = renderError(fixture.source, fixture.display);
    if ((message === null) !== fixture.valid) {
      const mode = fixture.display ? "display" : "inline";
      const detail =
        message === null ? "KaTeX renders it" : `KaTeX: ${message}`;
      failures.push(
        `${where}: ${JSON.stringify(fixture.source)} (${mode}) ` +
          `expected valid=${fixture.valid}; ${detail}`,
      );
    }
  }
}

if (total === 0) {
  failures.push("no fixtures found");
}

if (failures.length > 0) {
  err(`${failures.length} disagreements in ${total} fixtures`);
  for (const failure of failures) {
    err(`- ${failure}`);
  }
  process.exitCode = 1;
} else {
  out(`${total} fixtures in ${files.length} files agree with KaTeX`);
}
