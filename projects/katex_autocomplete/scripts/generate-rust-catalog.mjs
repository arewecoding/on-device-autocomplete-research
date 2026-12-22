// Generates rust/crates/katex-catalog/src/generated.rs from
// packages/katex-language-profile/data/katex-grammar.json.
//
// Tables are sorted by UTF-8 bytes, the order of Rust's `str` comparison, so the
// crate can binary search them. The output is pure ASCII. Unknown fields or
// values in the JSON are errors, so nothing is dropped silently. Run with
// --check to fail when the committed file is stale.

import { readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";

const workspaceDirectory = process.cwd();
const inputPath = join(
  workspaceDirectory,
  "packages",
  "katex-language-profile",
  "data",
  "katex-grammar.json",
);
const outputPath = join(
  workspaceDirectory,
  "rust",
  "crates",
  "katex-catalog",
  "src",
  "generated.rs",
);
const checkOnly = process.argv.includes("--check");
const grammar = JSON.parse(readFileSync(inputPath, "utf8"));

const byUtf8 = (left, right) =>
  Buffer.compare(Buffer.from(left, "utf8"), Buffer.from(right, "utf8"));

const sortedUnique = (label, items, key = (item) => item) => {
  const sorted = [...items].sort((a, b) => byUtf8(key(a), key(b)));
  for (let index = 1; index < sorted.length; index += 1) {
    if (key(sorted[index - 1]) === key(sorted[index])) {
      throw new Error(`Duplicate ${label}: ${key(sorted[index])}`);
    }
  }
  return sorted;
};

const assertKeys = (label, object, known) => {
  for (const key of Object.keys(object)) {
    if (!known.includes(key)) {
      throw new Error(`${label}: unknown field "${key}"`);
    }
  }
};

// ---------------------------------------------------------------------------
// Rust literals
// ---------------------------------------------------------------------------

const str = (value) => {
  if (typeof value !== "string" || !value.isWellFormed()) {
    throw new Error(`Not a well-formed string: ${JSON.stringify(value)}`);
  }
  const body = Array.from(value, (char) => {
    if (char === "\\" || char === '"') return `\\${char}`;
    const code = char.codePointAt(0);
    if (code >= 0x20 && code < 0x7f) return char;
    return `\\u{${code.toString(16).toUpperCase().padStart(4, "0")}}`;
  }).join("");
  return `"${body}"`;
};

const bool = (value) => {
  if (typeof value !== "boolean") throw new Error(`Not a boolean: ${value}`);
  return String(value);
};

// For flags the JSON omits when they are false.
const flag = (value = false) => bool(value);

const count = (value) => {
  if (!Number.isInteger(value) || value < 0 || value > 255) {
    throw new Error(`Not a u8: ${value}`);
  }
  return String(value);
};

const option = (value, render = str) =>
  value === undefined || value === null ? "None" : `Some(${render(value)})`;

const variant = (type, names) => (value) => {
  if (!Object.hasOwn(names, value)) {
    throw new Error(`Unknown ${type}: ${value}`);
  }
  return `${type}::${names[value]}`;
};

const argType = variant("ArgType", {
  math: "Math",
  text: "Text",
  original: "Original",
  primitive: "Primitive",
  color: "Color",
  size: "Size",
  url: "Url",
  raw: "Raw",
  hbox: "Hbox",
});
const source = variant("Source", {
  function: "Function",
  symbol: "Symbol",
  macro: "Macro",
  parser: "Parser",
});
const tier = variant("Tier", { core: "Core", extended: "Extended" });
const placement = variant("Placement", {
  inline: "Inline",
  "display-only": "DisplayOnly",
  unrenderable: "Unrenderable",
});

const slice = (items, render) => `&[${items.map(render).join(", ")}]`;

const args = (entry) => {
  if (entry.optionalArgs > entry.args.length) {
    throw new Error(`${entry.name}: more optional arguments than arguments`);
  }
  return slice(entry.args, argType);
};

const modes = (name, values) => {
  for (const value of values) {
    if (value !== "math" && value !== "text") {
      throw new Error(`${name}: unknown mode "${value}"`);
    }
  }
  return `Modes { math: ${values.includes("math")}, text: ${values.includes("text")} }`;
};

const completion = (value) => {
  if (value === null) return "None";
  assertKeys("completion", value, ["tier", "insertText", "snippet"]);
  return `Some(Completion { tier: ${tier(value.tier)}, insert_text: ${str(value.insertText)}, snippet: ${option(value.snippet)} })`;
};

// Exactly { expansion: string } or { computed: true }.
const macroBody = (label, value) => {
  const keys = Object.keys(value ?? {});
  if (keys.length === 1) {
    if (keys[0] === "computed" && value.computed === true) {
      return "MacroBody::Computed";
    }
    if (keys[0] === "expansion" && typeof value.expansion === "string") {
      return `MacroBody::Expansion(${str(value.expansion)})`;
    }
  }
  throw new Error(`${label}: bad macro body ${JSON.stringify(value)}`);
};

const struct = (type, fields) =>
  `    ${type} { ${Object.entries(fields)
    .map(([field, value]) => `${field}: ${value}`)
    .join(", ")} },`;

const command = (entry) => {
  assertKeys(entry.name, entry, [
    "name",
    "source",
    "katexType",
    "args",
    "optionalArgs",
    "modes",
    "displayOnly",
    "infix",
    "primitive",
    "allowedInArgument",
    "symbolGroups",
    "macro",
    "pairsWith",
    "parserNote",
    "category",
    "blocked",
    "completion",
  ]);
  const groups = entry.symbolGroups ?? {};
  assertKeys(`${entry.name} symbolGroups`, groups, ["math", "text"]);
  return struct("Command", {
    name: str(entry.name),
    source: source(entry.source),
    katex_type: option(entry.katexType),
    args: args(entry),
    optional_args: count(entry.optionalArgs),
    modes: modes(entry.name, entry.modes),
    display_only: flag(entry.displayOnly),
    infix: flag(entry.infix),
    primitive: flag(entry.primitive),
    allowed_in_argument: flag(entry.allowedInArgument),
    math_symbol_group: option(groups.math),
    text_symbol_group: option(groups.text),
    macro_body:
      entry.macro === undefined
        ? "None"
        : `Some(${macroBody(entry.name, entry.macro)})`,
    pairs_with: option(entry.pairsWith),
    parser_note: option(entry.parserNote),
    category: str(entry.category),
    blocked: option(entry.blocked),
    completion: completion(entry.completion),
  });
};

const environment = (entry) => {
  assertKeys(entry.name, entry, [
    "name",
    "args",
    "optionalArgs",
    "modes",
    "placement",
    "columns",
    "rows",
    "category",
    "completion",
  ]);
  return struct("Environment", {
    name: str(entry.name),
    args: args(entry),
    optional_args: count(entry.optionalArgs),
    modes: modes(entry.name, entry.modes),
    placement: placement(entry.placement),
    columns: bool(entry.columns),
    rows: bool(entry.rows),
    category: str(entry.category),
    completion: completion(entry.completion),
  });
};

const characterMacro = (entry) => {
  assertKeys(entry.name, entry, ["name", "modes", "macro"]);
  return struct("CharacterMacro", {
    name: str(entry.name),
    modes: modes(entry.name, entry.modes),
    body: macroBody(entry.name, entry.macro),
  });
};

// ---------------------------------------------------------------------------
// Output
// ---------------------------------------------------------------------------

const table = (name, type, rows) =>
  [`pub(crate) static ${name}: &[${type}] = &[`, ...rows, "];", ""].join("\n");

const strings = (name, label, values) =>
  table(
    name,
    "&str",
    sortedUnique(label, values).map((value) => `    ${str(value)},`),
  );

assertKeys("katex-grammar.json", grammar, [
  "katexVersion",
  "generatedBy",
  "notes",
  "commands",
  "environments",
  "characterMacros",
  "delimiters",
  "characters",
]);
assertKeys("characters", grammar.characters, ["math", "text", "functions"]);

const byName = (entry) => entry.name;

const output = [
  "// @generated by scripts/generate-rust-catalog.mjs from katex-grammar.json. Do not edit.",
  "",
  "use super::{",
  "    ArgType, CharacterMacro, Command, Completion, Environment, MacroBody, Modes, Placement, Source,",
  "    Tier,",
  "};",
  "",
  "// Only the tests read it, to check it against the public `KATEX_VERSION`.",
  "#[cfg(test)]",
  `pub(crate) const GENERATED_KATEX_VERSION: &str = ${str(grammar.katexVersion)};`,
  "",
  table(
    "COMMANDS",
    "Command",
    sortedUnique("command", grammar.commands, byName).map(command),
  ),
  table(
    "ENVIRONMENTS",
    "Environment",
    sortedUnique("environment", grammar.environments, byName).map(environment),
  ),
  table(
    "CHARACTER_MACROS",
    "CharacterMacro",
    sortedUnique("character macro", grammar.characterMacros, byName).map(
      characterMacro,
    ),
  ),
  strings("DELIMITERS", "delimiter", grammar.delimiters),
  strings("MATH_CHARACTERS", "math character", grammar.characters.math),
  strings("TEXT_CHARACTERS", "text character", grammar.characters.text),
  strings(
    "FUNCTION_CHARACTERS",
    "function character",
    grammar.characters.functions,
  ),
].join("\n");

if (checkOnly) {
  let current = "";
  try {
    current = readFileSync(outputPath, "utf8").replace(/\r\n/g, "\n");
  } catch (error) {
    if (error.code !== "ENOENT") throw error;
  }
  if (current !== output) {
    console.error("generated.rs is stale. Run npm run grammar:rust.");
    process.exit(1);
  }
  console.log("generated.rs is up to date.");
} else {
  writeFileSync(outputPath, output);
  console.log(
    `Wrote ${grammar.commands.length} commands, ${grammar.environments.length} environments, ` +
      `${grammar.delimiters.length} delimiters.`,
  );
}
