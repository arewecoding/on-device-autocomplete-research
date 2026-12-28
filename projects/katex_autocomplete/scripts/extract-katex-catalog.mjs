// Builds data/katex-catalog.json: every command and environment the pinned
// KaTeX runtime accepts under the strict validation policy.
//
// Names come from KaTeX's own source (node_modules/katex/src). Each name is then
// probed with the real renderer to learn whether it works inline and how many
// brace arguments it needs. Nothing here is hand-maintained; curated entries in
// profile-source.json override catalog entries of the same name.
//
// Usage: node ./scripts/extract-katex-catalog.mjs [--check]

import { readFileSync, readdirSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";

import katex from "katex";

const workspaceDirectory = process.cwd();
const katexDirectory = join(workspaceDirectory, "node_modules", "katex");
const katexSourceDirectory = join(katexDirectory, "src");
const profileDirectory = join(workspaceDirectory, "packages", "katex-language-profile");
const outputPath = join(profileDirectory, "data", "katex-catalog.json");
const curatedSource = JSON.parse(
  readFileSync(join(profileDirectory, "data", "profile-source.json"), "utf8")
);
const policy = curatedSource.policy;
const katexVersion = JSON.parse(
  readFileSync(join(katexDirectory, "package.json"), "utf8")
).version;

if (katexVersion !== curatedSource.katexVersion) {
  throw new Error(
    `Installed KaTeX ${katexVersion} does not match the pinned profile version ${curatedSource.katexVersion}.`
  );
}

// Commands that need trust-enabled HTML or external resources. Recorded as
// blocked by the curated profile; never part of the catalog.
const TRUST_COMMANDS = new Set([
  "\\href",
  "\\url",
  "\\includegraphics",
  "\\htmlClass",
  "\\htmlId",
  "\\htmlStyle",
  "\\htmlData"
]);

// Valid KaTeX, but not something a user wants offered in a completion list.
const NOT_COMPLETION_ELIGIBLE = new Map([
  ["\\def", "macro-definition"],
  ["\\gdef", "macro-definition"],
  ["\\edef", "macro-definition"],
  ["\\xdef", "macro-definition"],
  ["\\let", "macro-definition"],
  ["\\futurelet", "macro-definition"],
  ["\\global", "macro-definition"],
  ["\\long", "macro-definition"],
  ["\\newcommand", "macro-definition"],
  ["\\renewcommand", "macro-definition"],
  ["\\providecommand", "macro-definition"],
  ["\\noexpand", "macro-internals"],
  ["\\expandafter", "macro-internals"],
  ["\\TextOrMath", "macro-internals"],
  ["\\relax", "macro-internals"],
  ["\\message", "macro-internals"],
  ["\\errmessage", "macro-internals"]
]);

const FUNCTION_FILE_CATEGORIES = {
  accent: "accents",
  accentunder: "accents",
  arrow: "arrows",
  char: "symbols",
  color: "color",
  cr: "spacing",
  def: "macro-definition",
  delimsizing: "delimiters",
  enclose: "enclosures",
  environment: "environments",
  font: "styling",
  genfrac: "fractions",
  hbox: "text",
  horizBrace: "braces",
  kern: "spacing",
  lap: "layout",
  math: "layout",
  mathchoice: "sizing",
  mclass: "classes",
  op: "operators",
  operatorname: "operators",
  overline: "accents",
  phantom: "layout",
  pmb: "styling",
  raisebox: "layout",
  reflectbox: "layout",
  relax: "macro-internals",
  rule: "spacing",
  sizing: "sizing",
  smash: "layout",
  sqrt: "roots",
  styling: "sizing",
  supsub: "scripts",
  symbolsOp: "operators",
  symbolsOrd: "symbols",
  symbolsSpacing: "spacing",
  tag: "tags",
  text: "text",
  underline: "accents",
  vcenter: "layout",
  verb: "text"
};

const SYMBOL_GROUP_CATEGORIES = {
  rel: "relations",
  bin: "operators",
  op: "operators",
  open: "delimiters",
  close: "delimiters",
  punct: "punctuation",
  spacing: "spacing",
  accent: "accents",
  mathord: "symbols",
  textord: "symbols",
  inner: "symbols"
};

const listSourceFiles = (directory) =>
  readdirSync(directory, { withFileTypes: true })
    .flatMap((item) => {
      const path = join(directory, item.name);
      if (item.isDirectory()) {
        return listSourceFiles(path);
      }
      return /\.(ts|js)$/.test(item.name) && !item.name.endsWith(".d.ts") ? [path] : [];
    })
    .sort();

// Source text holds "\\name"; turn it into the single-backslash command name.
const unescapeLiteral = (literal) => literal.replace(/\\(["\\])/g, "$1");

const COMMAND_LITERAL = /"(\\\\[A-Za-z]+\*?)"/g;
const CONTROL_SYMBOL_LITERAL = /"(\\\\(?:\\\\|\\"|[^A-Za-z\\"\s]))"/g;
const SYMBOL_DEFINITION =
  /defineSymbol\(\s*(\w+)\s*,\s*\w+\s*,\s*(\w+)\s*,\s*[^,]+,\s*"(\\\\[^"]+)"/g;

/** name -> category; the first source that names a command decides its category. */
const discoverCommands = () => {
  const categories = new Map();
  const remember = (name, category) => {
    if (!categories.has(name)) {
      categories.set(name, category);
    }
  };

  for (const path of listSourceFiles(join(katexSourceDirectory, "functions"))) {
    const text = readFileSync(path, "utf8");
    const category = FUNCTION_FILE_CATEGORIES[basename(path).replace(/\.(ts|js)$/, "")] ?? "other";
    for (const match of text.matchAll(COMMAND_LITERAL)) {
      remember(unescapeLiteral(match[1]), category);
    }
  }

  const symbolsText = readFileSync(join(katexSourceDirectory, "symbols.ts"), "utf8");
  for (const match of symbolsText.matchAll(SYMBOL_DEFINITION)) {
    const name = unescapeLiteral(match[3]);
    if (/^\\[A-Za-z]+$/.test(name)) {
      remember(name, SYMBOL_GROUP_CATEGORIES[match[2]] ?? "symbols");
    }
  }

  const macrosText = readFileSync(join(katexSourceDirectory, "macros.ts"), "utf8");
  for (const match of macrosText.matchAll(/defineMacro\(\s*"(\\\\[A-Za-z]+\*?)"/g)) {
    remember(unescapeLiteral(match[1]), "macros");
  }

  // Any other literal command name anywhere in the source; probing drops the
  // ones that are not real user-facing commands.
  for (const path of listSourceFiles(katexSourceDirectory)) {
    const text = readFileSync(path, "utf8");
    for (const match of text.matchAll(COMMAND_LITERAL)) {
      remember(unescapeLiteral(match[1]), "other");
    }
  }

  return categories;
};

const discoverControlSymbols = () => {
  const names = new Set();
  for (const path of listSourceFiles(katexSourceDirectory)) {
    const text = readFileSync(path, "utf8");
    for (const match of text.matchAll(CONTROL_SYMBOL_LITERAL)) {
      names.add(unescapeLiteral(match[1]));
    }
  }
  return names;
};

const discoverEnvironments = () => {
  const names = new Set();
  for (const path of listSourceFiles(join(katexSourceDirectory, "environments"))) {
    const text = readFileSync(path, "utf8");
    for (const block of text.matchAll(/defineEnvironment\(\{[\s\S]*?names:\s*\[([\s\S]*?)\]/g)) {
      for (const literal of block[1].matchAll(/"([^"\\]+)"/g)) {
        names.add(literal[1]);
      }
    }
  }
  return names;
};

const renders = (source) => {
  if (source.length > policy.maxSourceLength || /[\r\n]/.test(source)) {
    return false;
  }
  try {
    katex.renderToString(source, {
      throwOnError: policy.throwOnError,
      trust: policy.trust,
      strict: policy.strict,
      maxExpand: policy.maxExpand,
      maxSize: policy.maxSize
    });
    return true;
  } catch {
    return false;
  }
};

// Some commands (\message, \show) and unsupported glyphs log to the console
// while rendering. Probing hundreds of names should stay quiet.
const silenced = ["log", "warn", "error"].map((method) => [method, console[method]]);
const silenceConsole = () => {
  for (const [method] of silenced) {
    console[method] = () => {};
  }
};
const restoreConsole = () => {
  for (const [method, original] of silenced) {
    console[method] = original;
  }
};

const MAX_PROBED_ARGUMENTS = 6;
// Argument fillers tried in order: plain math, a dimension, a number.
const ARGUMENT_FILLERS = ["x", "1em", "1"];

const braceArguments = (values) => values.map((value) => `{${value}}`).join("");

/** Find how a command is used: brace arity, filler kind, or a special form. */
const probeCommand = (name) => {
  for (const filler of ARGUMENT_FILLERS) {
    for (let count = filler === "x" ? 0 : 1; count <= MAX_PROBED_ARGUMENTS; count += 1) {
      const values = Array.from({ length: count }, () => filler);
      const example = `${name}${braceArguments(values)}`;
      if (renders(example)) {
        return { form: "braces", values, example };
      }
    }
  }

  const specialForms = [
    { form: "infix", example: `x ${name} y` },
    { form: "delimiter", example: `${name}(` },
    { form: "delimiter", example: `${name}( x \\right)` },
    { form: "delimiter", example: `\\left( x ${name})` },
    { form: "delimiter", example: `\\left( x ${name}| y \\right)` },
    { form: "optional", example: `${name}[x]{x}` },
    { form: "operator-modifier", example: `\\sum${name}_{i}` },
    { form: "array-row", example: `\\begin{array}{c} x ${name} y \\end{array}` },
    { form: "array-row", example: `\\begin{array}{c} ${name} x \\end{array}` },
    { form: "macro-definition", example: `${name}{\\foo}{x} \\foo` },
    { form: "macro-definition", example: `${name}\\foo{x} \\foo` },
    { form: "macro-definition", example: `${name}\\def\\foo{x} \\foo` },
    { form: "verbatim", example: `${name}|x|` },
    { form: "dimension", example: `x ${name}1em y` },
    { form: "dimension", example: `x ${name}1mu y` },
    { form: "text-mode", example: `\\text{${name}}` },
    { form: "text-mode", example: `\\text{${name}{x}}` },
    { form: "text-mode", example: `\\text{${name} a}` },
    // \char reads a number. Most code points are refused under strict "error"
    // (no glyph in KaTeX's fonts), so the number is one that renders.
    { form: "char-code", example: `${name}"41` }
  ];

  return specialForms.find((probe) => renders(probe.example));
};

const makeCommandEntry = (name, category, probe) => {
  const notEligibleCategory = NOT_COMPLETION_ELIGIBLE.get(name);
  const base = {
    name,
    kind: "command",
    category: notEligibleCategory ?? category,
    safety: "safe",
    examples: [{ input: probe.example }]
  };

  if (probe.form !== "braces" || probe.values.length === 0) {
    return {
      ...base,
      completionEligible: notEligibleCategory === undefined,
      insertText: name,
      argumentSlots: []
    };
  }

  // Prefer empty braces like the curated entries; keep a filler only when
  // KaTeX refuses an empty group there (dimensions, numbers).
  const insertValues = renders(`${name}${braceArguments(probe.values.map(() => ""))}`)
    ? probe.values.map(() => "")
    : probe.values;
  const snippetTemplate = `${name}${probe.values
    .map((_, index) => `{\${${index + 1}}}`)
    .join("")}`;

  return {
    ...base,
    completionEligible: notEligibleCategory === undefined,
    insertText: `${name}${braceArguments(insertValues)}`,
    snippetTemplate,
    argumentSlots: probe.values.map((value, index) => ({
      name: `argument${index + 1}`,
      kind: "required",
      placeholder: value
    }))
  };
};

const ENVIRONMENT_PREAMBLES = ["", "{c}", "{1}"];

const makeEnvironmentEntry = (name) => {
  for (const preamble of ENVIRONMENT_PREAMBLES) {
    const example = `\\begin{${name}}${preamble} x \\end{${name}}`;
    if (renders(example)) {
      return {
        name,
        kind: "environment",
        category: "environments",
        completionEligible: true,
        safety: "safe",
        insertText: `\\begin{${name}}${preamble}  \\end{${name}}`,
        snippetTemplate: `\\begin{${name}}${preamble} \${1} \\end{${name}}`,
        argumentSlots: [{ name: "body", kind: "required", placeholder: "x" }],
        examples: [{ input: example }]
      };
    }
  }
  return undefined;
};

const byName = (left, right) => left.name.localeCompare(right.name);

const entries = [];
const excluded = [];

silenceConsole();

for (const [name, category] of discoverCommands()) {
  if (TRUST_COMMANDS.has(name)) {
    excluded.push({ name, reason: "trust-dependent; blocked by the profile policy" });
    continue;
  }
  if (name === "\\begin" || name === "\\end") {
    continue;
  }
  const probe = probeCommand(name);
  if (probe === undefined) {
    excluded.push({ name, reason: "no probe rendered under the strict inline policy" });
    continue;
  }
  entries.push(makeCommandEntry(name, category, probe));
}

for (const name of discoverControlSymbols()) {
  if (/^\\[A-Za-z]/.test(name)) {
    continue;
  }
  const example = name === "\\\\" ? "x \\\\ y" : `x ${name} y`;
  if (renders(example)) {
    entries.push({
      name,
      kind: "command",
      category: "control-symbols",
      completionEligible: false,
      safety: "safe",
      insertText: name,
      argumentSlots: [],
      examples: [{ input: example }]
    });
  } else {
    excluded.push({ name, reason: "no probe rendered under the strict inline policy" });
  }
}

for (const name of discoverEnvironments()) {
  const entry = makeEnvironmentEntry(name);
  if (entry === undefined) {
    excluded.push({ name, reason: "environment does not render in inline mode" });
  } else {
    entries.push(entry);
  }
}

restoreConsole();

entries.sort(byName);
excluded.sort(byName);

const catalog = {
  katexVersion,
  generatedBy: "scripts/extract-katex-catalog.mjs",
  notes: [
    "Generated from the pinned KaTeX source and probed with the real renderer under the profile policy. Do not edit by hand.",
    "Curated entries in profile-source.json take precedence over catalog entries with the same name."
  ],
  entries,
  excluded
};

const output = `${JSON.stringify(catalog, null, 2)}\n`;

if (process.argv.includes("--check")) {
  // Checkouts with core.autocrlf have CRLF line endings.
  const current = readFileSync(outputPath, "utf8").replace(/\r\n/g, "\n");
  if (current !== output) {
    console.error("KaTeX catalog is out of date. Run npm run profile:catalog.");
    process.exitCode = 1;
  }
} else {
  writeFileSync(outputPath, output);
  const eligible = entries.filter((entry) => entry.completionEligible).length;
  console.log(
    `KaTeX ${katexVersion}: ${entries.length} catalog entries (${eligible} completion-eligible), ${excluded.length} excluded.`
  );
}
