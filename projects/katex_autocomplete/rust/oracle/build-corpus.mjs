// Builds rust/fixtures/corpus.jsonl, the corpus of the prefix gate.
// Usage: node rust/oracle/build-corpus.mjs [--check] [--strict=error|default]
// The corpus is built under strict "error". With --strict=default, the committed
// corpus is only verified to render under KaTeX's default too.
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

import katex from "katex";
import ts from "typescript";

import { parseStrict } from "./strict.mjs";

const { setting, strict, rest } = parseStrict();
const root = new URL("../../", import.meta.url);
const output = new URL("rust/fixtures/corpus.jsonl", root);

// Checkouts with core.autocrlf have CRLF line endings; the corpus is LF only.
const read = (url) => readFileSync(url, "utf8").replace(/\r\n/g, "\n");

function renders(source, displayMode) {
  try {
    katex.renderToString(source, {
      displayMode,
      throwOnError: true,
      strict,
      trust: false,
    });
    return true;
  } catch {
    return false;
  }
}

function catalogSources() {
  const catalog = JSON.parse(
    read(
      new URL("packages/katex-language-profile/data/katex-catalog.json", root),
    ),
  );
  return catalog.entries.flatMap((entry) =>
    entry.examples.map((example) => example.input),
  );
}

// Plain words and identifiers ("note-1") also render as math, so a literal
// counts as a formula only if it holds TeX syntax or an operator.
const FORMULA_SYNTAX = /[\\^_{}&=+<>|$']/;

const TEST_CALLS = new Set(["describe", "it", "test"]);

function literalSources(file) {
  const url = new URL(`packages/katex-completion-core/src/${file}`, root);
  const tree = ts.createSourceFile(
    file,
    read(url),
    ts.ScriptTarget.Latest,
    true,
  );
  const literals = [];
  const visit = (node) => {
    // The title of a test is prose, not a formula.
    if (
      ts.isCallExpression(node) &&
      TEST_CALLS.has(node.expression.getText(tree))
    ) {
      node.arguments.slice(1).forEach(visit);
      return;
    }
    if (
      ts.isTaggedTemplateExpression(node) &&
      node.tag.getText(tree) === "String.raw"
    ) {
      if (ts.isNoSubstitutionTemplateLiteral(node.template)) {
        literals.push(node.template.rawText);
      }
      return;
    }
    if (ts.isStringLiteralLike(node) && FORMULA_SYNTAX.test(node.text)) {
      literals.push(node.text);
    }
    ts.forEachChild(node, visit);
  };
  visit(tree);
  return literals;
}

/** Splits nested.txt into formulas: blank-line separated, ";;" lines ignored. */
function nestedSources() {
  return read(new URL("rust/fixtures/nested.txt", root))
    .split("\n")
    .filter((line) => !line.startsWith(";;"))
    .join("\n")
    .split(/\n[ \t]*\n/)
    .map((block) => block.replace(/^\n+|\n+$/g, ""))
    .filter((block) => block !== "");
}

// Some catalog examples (\\show, \\message, \\errmessage) print through the
// console, and KaTeX warns about missing metrics; keep that out of the report.
const { log, warn, error: logError } = console;
console.log = console.warn = console.error = () => {};

if (setting === "default") {
  const failed = read(output)
    .split("\n")
    .filter((line) => line !== "")
    .map((line) => JSON.parse(line))
    .filter(({ source, display }) => !renders(source, display));
  const total = read(output).trimEnd().split("\n").length;
  Object.assign(console, { log, warn, error: logError });
  if (failed.length > 0) {
    console.error(`${failed.length} corpus lines fail under KaTeX's default`);
    for (const { source } of failed.slice(0, 50)) {
      console.error(`- ${JSON.stringify(source)}`);
    }
    process.exit(1);
  }
  console.log(`all ${total} corpus lines render under KaTeX's default`);
  process.exit(0);
}

// The order fixes the output order; a repeated (source, display) keeps the
// first origin. `required` origins must render in at least one mode.
const origins = [
  { origin: "catalog", sources: catalogSources(), required: true },
  { origin: "fixtures.ts", sources: literalSources("fixtures.ts") },
  { origin: "analyzer.test.ts", sources: literalSources("analyzer.test.ts") },
  { origin: "engine.test.ts", sources: literalSources("engine.test.ts") },
  { origin: "nested", sources: nestedSources(), required: true },
];

const seen = new Set();
const lines = [];
const counts = [];
const invalid = [];

for (const { origin, sources, required } of origins) {
  const count = { origin, sources: new Set(), inline: 0, display: 0 };
  for (const source of sources) {
    if (source === "") {
      continue;
    }
    let valid = false;
    for (const display of [false, true]) {
      if (!renders(source, display)) {
        continue;
      }
      valid = true;
      const key = JSON.stringify([source, display]);
      if (seen.has(key)) {
        continue;
      }
      seen.add(key);
      lines.push(JSON.stringify({ source, display, origin }));
      count.sources.add(source);
      count[display ? "display" : "inline"] += 1;
    }
    if (!valid && required) {
      invalid.push(`${origin}: ${JSON.stringify(source)}`);
    }
  }
  counts.push(count);
}

Object.assign(console, { log, warn, error: logError });

if (invalid.length > 0) {
  console.error(`${invalid.length} required sources render in neither mode`);
  for (const entry of invalid) {
    console.error(`- ${entry}`);
  }
  process.exit(1);
}

const corpus = `${lines.join("\n")}\n`;

for (const { origin, sources, inline, display } of counts) {
  console.log(
    `${origin}: ${sources.size} sources, ${inline} inline, ${display} display`,
  );
}

if (rest.includes("--check")) {
  let committed = "";
  try {
    committed = read(output);
  } catch (error) {
    if (error.code !== "ENOENT") {
      throw error;
    }
  }
  if (committed !== corpus) {
    console.error(
      `${fileURLToPath(output)} is stale; run node rust/oracle/build-corpus.mjs`,
    );
    process.exit(1);
  }
  console.log(`corpus is up to date (${lines.length} lines)`);
} else {
  writeFileSync(output, corpus);
  console.log(`wrote ${lines.length} lines`);
}
