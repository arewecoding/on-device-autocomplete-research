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

const integer = (max) => (value) => {
  if (!Number.isInteger(value) || value < 0 || value > max) {
    throw new Error(`Not an integer up to ${max}: ${value}`);
  }
  return String(value);
};

const count = integer(255);
const cost = integer(65535);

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

const declaration = variant("Declaration", {
  sizing: "Sizing",
  style: "Style",
  color: "Color",
  font: "Font",
});
const bodyKind = variant("BodyKind", {
  plain: "Plain",
  rows: "Rows",
  delimited: "Delimited",
});

const maxColumns = (value) => {
  if (Number.isInteger(value)) return `MaxColumns::Fixed(${count(value)})`;
  return variant("MaxColumns", {
    unlimited: "Unlimited",
    preamble: "Preamble",
    "twice-argument": "TwiceArgument",
  })(value);
};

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

const sizeUnits = variant("SizeUnits", {
  any: "Any",
  mu: "MuOnly",
  "no-mu": "NoMu",
});

const modeUnits = ({ math, text }) =>
  `ModeUnits { math: ${sizeUnits(math)}, text: ${sizeUnits(text)} }`;

// The entries of the JSON that hold under KaTeX's default only, by name.
assertKeys("defaultStrictness", grammar.defaultStrictness, [
  "commands",
  "environments",
  "characterMacros",
  "characters",
  "codePoints",
]);
const defaults = grammar.defaultStrictness;
const byDefaultName = (label, entries, base) => {
  const known = new Set(base.map((entry) => entry.name));
  const result = new Map(entries.map((entry) => [entry.name, entry]));
  for (const name of result.keys()) {
    if (!known.has(name)) throw new Error(`default ${label}: unknown ${name}`);
  }
  return result;
};
const defaultCommands = byDefaultName(
  "command",
  defaults.commands,
  grammar.commands,
);
const defaultEnvironments = byDefaultName(
  "environment",
  defaults.environments,
  grammar.environments,
);
const defaultCharacterMacros = byDefaultName(
  "character macro",
  defaults.characterMacros,
  grammar.characterMacros,
);

const grammarFacts = (name, facts) => {
  assertKeys(`${name} facts`, facts, [
    "modes",
    "operand",
    "operandHead",
    "argumentScript",
    "limits",
    "declaration",
    "body",
    "star",
    "sizeUnits",
    "sizeArgUnits",
    "expansionCost",
    "argTokenCost",
    "argBarCost",
    "argCopies",
    "walkedCost",
  ]);
  const fields = {
    modes: modes(name, facts.modes),
    operand: modes(name, facts.operand),
    operand_head: flag(facts.operandHead),
    argument_script: flag(facts.argumentScript),
    limits: flag(facts.limits),
    declaration: option(facts.declaration, declaration),
    body: bodyKind(facts.body ?? "plain"),
    star: flag(facts.star),
    size_units: sizeUnits(facts.sizeUnits ?? "any"),
    size_arg_units: slice(facts.sizeArgUnits ?? [], modeUnits),
    expansion_cost: cost(facts.expansionCost ?? 0),
    arg_token_cost: count(facts.argTokenCost ?? 0),
    arg_bar_cost: count(facts.argBarCost ?? 0),
    arg_copies: count(facts.argCopies ?? 1),
    walked_cost: cost(facts.walkedCost ?? 0),
  };
  return `GrammarFacts { ${Object.entries(fields)
    .map(([field, value]) => `${field}: ${value}`)
    .join(", ")} }`;
};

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
    "facts",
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
    facts: grammarFacts(entry.name, entry.facts),
    default_facts: option(defaultCommands.get(entry.name), (relaxed) => {
      assertKeys(`default ${entry.name}`, relaxed, ["name", "facts"]);
      return grammarFacts(entry.name, relaxed.facts);
    }),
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
    "maxColumns",
    "collectsTags",
    "hasCr",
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
    max_columns: maxColumns(entry.maxColumns),
    default_max_columns: option(
      defaultEnvironments.get(entry.name),
      (relaxed) => {
        assertKeys(`default ${entry.name}`, relaxed, ["name", "maxColumns"]);
        return maxColumns(relaxed.maxColumns);
      },
    ),
    collects_tags: bool(entry.collectsTags),
    has_cr: bool(entry.hasCr),
    category: str(entry.category),
    completion: completion(entry.completion),
  });
};

const characterMacroLiteral = (entry, defaultVariant) => {
  assertKeys(entry.name, entry, [
    "name",
    "modes",
    "operand",
    "limits",
    "expansionCost",
    "walkedCost",
    "macro",
  ]);
  return `CharacterMacro { ${Object.entries({
    name: str(entry.name),
    modes: modes(entry.name, entry.modes),
    body: macroBody(entry.name, entry.macro),
    operand: modes(entry.name, entry.operand),
    limits: flag(entry.limits),
    expansion_cost: cost(entry.expansionCost ?? 0),
    walked_cost: cost(entry.walkedCost ?? 0),
    default_variant: defaultVariant,
  })
    .map(([field, value]) => `${field}: ${value}`)
    .join(", ")} }`;
};

const characterMacro = (entry) => {
  const relaxed = defaultCharacterMacros.get(entry.name);
  const variantLiteral =
    relaxed === undefined
      ? "None"
      : `Some(&${characterMacroLiteral(relaxed, "None")})`;
  return `    ${characterMacroLiteral(entry, variantLiteral)},`;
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
  "definedCharacters",
  "characters",
  "codePoints",
  "glyphGaps",
  "defaultStrictness",
]);
assertKeys("codePoints", grammar.codePoints, ["math", "text"]);

// Clippy wants six-digit literals grouped.
const hexLiteral = (code) => {
  const digits = code.toString(16).toUpperCase();
  return digits.length < 6
    ? `0x${digits}`
    : `0x00${digits.slice(0, 2)}_${digits.slice(2)}`;
};

// Sorted, disjoint, inclusive ranges of code points.
const rangeTable = (name, values) => {
  let previous = -2;
  const rows = values.map(([first, last]) => {
    if (!(first > previous + 1 && last >= first && last <= 0x10ffff)) {
      throw new Error(`${name}: bad range ${first}-${last}`);
    }
    previous = last;
    return `    (${hexLiteral(first)}, ${hexLiteral(last)}),`;
  });
  return table(name, "(u32, u32)", rows);
};

const codePointTables = ["math", "text"].flatMap((mode) => {
  const entry = grammar.codePoints[mode];
  assertKeys(`codePoints ${mode}`, entry, [
    "characters",
    "marks",
    "nonOperands",
    "unmarkable",
  ]);
  const prefix = mode.toUpperCase();
  const relaxed = defaults.codePoints[mode];
  const names = {
    characters: "CODE_POINTS",
    marks: "MARKS",
    nonOperands: "NON_OPERANDS",
    unmarkable: "UNMARKABLE",
  };
  assertKeys(`default codePoints ${mode}`, relaxed, Object.keys(names));
  return Object.entries(names).flatMap(([key, suffix]) => [
    rangeTable(`${prefix}_${suffix}`, entry[key]),
    // A table that KaTeX's default does not change is shared.
    relaxed[key] === undefined
      ? `pub(crate) static DEFAULT_${prefix}_${suffix}: &[(u32, u32)] = ${prefix}_${suffix};\n`
      : rangeTable(`DEFAULT_${prefix}_${suffix}`, relaxed[key]),
  ]);
});
assertKeys("default codePoints", defaults.codePoints, ["math", "text"]);
assertKeys("default characters", defaults.characters, ["math", "text"]);
assertKeys("characters", grammar.characters, ["math", "text", "functions"]);

const byName = (entry) => entry.name;

// What strict "error" refuses for a missing glyph; see the grammar data's notes.
const gaps = grammar.glyphGaps;
assertKeys("glyphGaps", gaps, [
  "commands",
  "characters",
  "marks",
  "charCodes",
  "verb",
]);
// Ranges with the same ordering rules as the code point tables, and a mask.
const gapTable = (name, values) => {
  let previous = -1;
  const rows = values.map(([first, last, mask]) => {
    if (!(first > previous && last >= first && mask > 0 && mask < 0x200)) {
      throw new Error(`${name}: bad range ${first}-${last}:${mask}`);
    }
    previous = last;
    return `    (${hexLiteral(first)}, ${hexLiteral(last)}, ${hexLiteral(mask)}),`;
  });
  return table(name, "(u32, u32, u16)", rows);
};
const gapTables = [
  table(
    "COMMAND_GAPS",
    "(&str, u16, u16)",
    sortedUnique("command gap", gaps.commands, byName).map(
      ({ name, math, text }) =>
        `    (${str(name)}, ${hexLiteral(math)}, ${hexLiteral(text)}),`,
    ),
  ),
  ...["math", "text"].flatMap((mode) => {
    assertKeys(`glyphGaps marks ${mode}`, gaps.marks[mode], ["all", "dotless"]);
    const prefix = mode.toUpperCase();
    return [
      gapTable(`${prefix}_MARK_GAPS`, gaps.marks[mode].all),
      gapTable(`${prefix}_DOTLESS_MARK_GAPS`, gaps.marks[mode].dotless),
    ];
  }),
  ...["characters", "charCodes"].flatMap((kind) => {
    assertKeys(`glyphGaps ${kind}`, gaps[kind], ["math", "text"]);
    const prefix = {
      characters: "CHARACTER",
      charCodes: "CHAR_CODE",
    }[kind];
    return ["math", "text"].map((mode) =>
      gapTable(`${mode.toUpperCase()}_${prefix}_GAPS`, gaps[kind][mode]),
    );
  }),
  rangeTable("VERB_GAPS", gaps.verb),
];

const output = [
  "// @generated by scripts/generate-rust-catalog.mjs from katex-grammar.json. Do not edit.",
  "",
  "use super::{",
  "    ArgType, BodyKind, CharacterMacro, Command, Completion, Declaration, Environment, GrammarFacts,",
  "    MacroBody, MaxColumns, ModeUnits, Modes, Placement, SizeUnits, Source, Tier,",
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
  rangeTable("DEFINED_CHARACTERS", grammar.definedCharacters),
  strings("MATH_CHARACTERS", "math character", grammar.characters.math),
  strings("TEXT_CHARACTERS", "text character", grammar.characters.text),
  // Only those that KaTeX's default adds.
  strings(
    "DEFAULT_MATH_CHARACTERS",
    "default math character",
    defaults.characters.math,
  ),
  strings(
    "DEFAULT_TEXT_CHARACTERS",
    "default text character",
    defaults.characters.text,
  ),
  strings(
    "FUNCTION_CHARACTERS",
    "function character",
    grammar.characters.functions,
  ),
  ...codePointTables,
  ...gapTables,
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
