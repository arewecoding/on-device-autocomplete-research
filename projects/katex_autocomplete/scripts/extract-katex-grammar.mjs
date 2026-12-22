// Extracts the grammar facts of the pinned KaTeX version into
// packages/katex-language-profile/data/katex-grammar.json.
//
// Sources, in order of authority:
// 1. KaTeX's own parser tables (functions, environments, macros, symbols and
//    the \left/\right delimiter set), read by bundling node_modules/katex/src.
//    These give exact argument counts, argument types and mode flags.
// 2. Render probes against the KaTeX runtime under the strict policy, for the
//    facts the tables do not state: which environments are display-only or
//    accept `&` and `\\`, and which modes a macro works in.
// 3. The curated profile (core tier, blocked commands) and the probe catalog
//    (insert text for completion), joined in as completion data.
//
// The Rust crate katex-catalog is generated from the output
// (scripts/generate-rust-catalog.mjs). Run with --check to fail when the
// committed file is stale.

import { readFileSync, writeFileSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

import { build } from "esbuild";
import katex from "katex";

const workspaceDirectory = process.cwd();
const katexDirectory = join(workspaceDirectory, "node_modules", "katex");
const profileData = join(
  workspaceDirectory,
  "packages",
  "katex-language-profile",
  "data",
);
const outputPath = join(profileData, "katex-grammar.json");
const checkOnly = process.argv.includes("--check");

const curated = JSON.parse(
  readFileSync(join(profileData, "profile-source.json"), "utf8"),
);
const catalog = JSON.parse(
  readFileSync(join(profileData, "katex-catalog.json"), "utf8"),
);
const katexVersion = JSON.parse(
  readFileSync(join(katexDirectory, "package.json"), "utf8"),
).version;
for (const [label, version] of [
  ["profile-source.json", curated.katexVersion],
  ["katex-catalog.json", catalog.katexVersion],
]) {
  if (version !== katexVersion) {
    throw new Error(
      `${label} targets KaTeX ${version}, but ${katexVersion} is installed.`,
    );
  }
}
const policy = curated.policy;

// ---------------------------------------------------------------------------
// 1. KaTeX's parser tables
// ---------------------------------------------------------------------------

// `delimiters` in functions/delimsizing.ts is module-private; expose it.
const exposeDelimiters = {
  name: "expose-delimiters",
  setup(pluginBuild) {
    pluginBuild.onLoad(
      { filter: /[\\/]functions[\\/]delimsizing\.ts$/ },
      (args) => ({
        contents: `${readFileSync(args.path, "utf8")}\nexport { delimiters as __delimiters };\n`,
        loader: "ts",
      }),
    );
  },
};

const loadTables = async () => {
  const bundle = await build({
    stdin: {
      contents: [
        'import "./functions";',
        'import "./environments";',
        'import "./macros";',
        'export { _functions } from "./defineFunction";',
        'export { _environments } from "./defineEnvironment";',
        'export { _macros } from "./defineMacro";',
        'export { default as symbols } from "./symbols";',
        'export { __delimiters } from "./functions/delimsizing";',
      ].join("\n"),
      resolveDir: join(katexDirectory, "src"),
      loader: "ts",
    },
    bundle: true,
    platform: "node",
    format: "esm",
    write: false,
    logLevel: "warning",
    plugins: [exposeDelimiters],
  });
  const directory = mkdtempSync(join(tmpdir(), "katex-grammar-"));
  try {
    const file = join(directory, "tables.mjs");
    writeFileSync(file, bundle.outputFiles[0].text);
    return await import(pathToFileURL(file).href);
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
};

const tables = await loadTables();
const functions = tables._functions;
const environments = tables._environments;
const macros = tables._macros;
const symbols = tables.symbols;
const delimiterSet = tables.__delimiters;

// ---------------------------------------------------------------------------
// 2. Render probes
// ---------------------------------------------------------------------------

const silenced = ["log", "warn", "error"].map((method) => [
  method,
  console[method],
]);
const renders = (source, displayMode = false) => {
  for (const [method] of silenced) console[method] = () => {};
  try {
    katex.renderToString(source, {
      displayMode,
      throwOnError: policy.throwOnError,
      trust: policy.trust,
      strict: policy.strict,
      maxExpand: policy.maxExpand,
      maxSize: policy.maxSize,
    });
    return true;
  } catch {
    return false;
  } finally {
    for (const [method, original] of silenced) console[method] = original;
  }
};

// ---------------------------------------------------------------------------
// 3. Curation and completion data
// ---------------------------------------------------------------------------

const blocked = new Map(
  curated.blockedEntries.map((entry) => [entry.name, entry.blockedReason]),
);
const curatedByKey = new Map(
  curated.entries.map((entry) => [`${entry.kind}:${entry.name}`, entry]),
);
const catalogByKey = new Map(
  catalog.entries.map((entry) => [`${entry.kind}:${entry.name}`, entry]),
);

const completionFor = (kind, name) => {
  const core = curatedByKey.get(`${kind}:${name}`);
  if (core !== undefined) {
    return {
      tier: "core",
      insertText: core.insertText,
      ...(core.snippetTemplate === undefined
        ? {}
        : { snippet: core.snippetTemplate }),
    };
  }
  const extended = catalogByKey.get(`${kind}:${name}`);
  if (extended !== undefined && extended.completionEligible) {
    return {
      tier: "extended",
      insertText: extended.insertText,
      ...(extended.snippetTemplate === undefined
        ? {}
        : { snippet: extended.snippetTemplate }),
    };
  }
  return null;
};

const categoryFor = (kind, name) =>
  curatedByKey.get(`${kind}:${name}`)?.category ??
  catalogByKey.get(`${kind}:${name}`)?.category ??
  "other";

// ---------------------------------------------------------------------------
// Build the command table
// ---------------------------------------------------------------------------

// `\@...` names are internal: KaTeX does not lex `@` as a letter in user input,
// so no formula can reach them.
const isReachable = (name) => name.startsWith("\\") && !name.includes("@");

// KaTeX's parser resolves a missing argument type to "primitive" for TeX
// primitives and to the surrounding mode ("original") otherwise.
const resolveArgTypes = (spec) => {
  const total = (spec.numOptionalArgs ?? 0) + spec.numArgs;
  return Array.from({ length: total }, (_, index) => {
    const declared = spec.argTypes?.[index];
    if (declared !== undefined) return declared;
    return spec.primitive === true ? "primitive" : "original";
  });
};

// Highest `#n` in a macro body. `##` is TeX's escaped literal `#`, as in the
// color macros (\blue expands to \textcolor{##6495ed}{#1}).
const macroParams = (expansion) => {
  let highest = 0;
  for (let index = 0; index < expansion.length; index += 1) {
    if (expansion[index] !== "#") continue;
    if (expansion[index + 1] === "#") {
      index += 1;
    } else if (/\d/.test(expansion[index + 1] ?? "")) {
      highest = Math.max(highest, Number(expansion[index + 1]));
    }
  }
  return highest;
};

// Macros whose arguments hide behind helpers and that the probe catalog does
// not cover (it excludes display-only commands). `argTypes` is for arguments
// that the default `x` filler cannot satisfy.
const MACRO_PROBES = new Map([
  ["\\tag", { params: 1, calls: ["x \\tag{1}"] }],
  [
    "\\tmspace",
    {
      params: 3,
      argTypes: ["original", "size", "size"],
      calls: ["\\tmspace{+}{3mu}{.1667em}"],
    },
  ],
]);

const symbolGroupsOf = (name) => {
  const math = symbols.math[name];
  const text = symbols.text[name];
  if (!math && !text) return {};
  return {
    symbolGroups: {
      ...(math ? { math: math.group } : {}),
      ...(text ? { text: text.group } : {}),
    },
  };
};

// Probes a command in math and text mode with the given calls. Commands that
// only render in display mode (\tag) report displayOnly.
const probeModes = (calls) => {
  const modes = [];
  let displayOnly = false;
  if (calls.some((call) => renders(call))) {
    modes.push("math");
  } else if (calls.some((call) => renders(call, true))) {
    modes.push("math");
    displayOnly = true;
  }
  if (calls.some((call) => renders(`\\text{${call}}`))) modes.push("text");
  return { modes, ...(displayOnly ? { displayOnly: true } : {}) };
};

const unwrapText = (source) =>
  source.startsWith("\\text{") && source.endsWith("}")
    ? source.slice(6, -1)
    : source;

// Macro definition commands read their input in ways an argument list cannot
// describe, so their shape is stated here.
const NEWCOMMAND_OVERRIDE = {
  // Name and body. The optional [n] sits between them, which "optional
  // arguments first" cannot express.
  args: ["raw", "raw"],
  optionalArgs: 0,
  parserNote:
    "Macro definition: name, then an optional [n] parameter count between the name and the body; the parser handles the optional argument specially.",
};
const DEF_OVERRIDE = {
  parserNote:
    "Macro definition with TeX parameter text (\\def\\name#1{body}); parsed specially, not by argument count.",
};
const COMMAND_OVERRIDES = new Map([
  ...["\\newcommand", "\\renewcommand", "\\providecommand"].map((name) => [
    name,
    NEWCOMMAND_OVERRIDE,
  ]),
  ...["\\def", "\\gdef", "\\edef", "\\xdef", "\\let", "\\futurelet"].map(
    (name) => [name, DEF_OVERRIDE],
  ),
]);

const commands = new Map();
const add = (name, entry) => {
  if (!isReachable(name) || commands.has(name)) return;
  commands.set(name, {
    name,
    ...entry,
    ...COMMAND_OVERRIDES.get(name),
    category: categoryFor("command", name),
    ...(blocked.has(name) ? { blocked: blocked.get(name) } : {}),
    completion: blocked.has(name) ? null : completionFor("command", name),
  });
};

for (const [name, spec] of Object.entries(functions)) {
  const modes = [];
  if (spec.allowedInMath !== false) modes.push("math");
  if (spec.allowedInText === true) modes.push("text");
  add(name, {
    source: "function",
    katexType: spec.type,
    args: resolveArgTypes(spec),
    optionalArgs: spec.numOptionalArgs ?? 0,
    modes,
    ...(spec.infix === true ? { infix: true } : {}),
    ...(spec.primitive === true ? { primitive: true } : {}),
    ...(spec.allowedInArgument === true ? { allowedInArgument: true } : {}),
    // Accents and big operators also have a glyph in the symbol table. The
    // parser tries functions first, so the function spec governs parsing.
    ...symbolGroupsOf(name),
  });
}

for (const name of new Set([
  ...Object.keys(symbols.math),
  ...Object.keys(symbols.text),
])) {
  const math = symbols.math[name];
  const text = symbols.text[name];
  add(name, {
    source: "symbol",
    args: [],
    optionalArgs: 0,
    modes: [...(math ? ["math"] : []), ...(text ? ["text"] : [])],
    ...symbolGroupsOf(name),
  });
}

for (const [name, expansion] of Object.entries(macros)) {
  if (!isReachable(name)) continue;
  const isString = typeof expansion === "string";
  // Some macros take their arguments through a helper (\operatorname expands
  // to \@ifstar ... \operatorname@), so `#n` in the expansion undercounts.
  // The probe catalog's argument slots fill the gap; a slot whose working
  // filler is a dimension (1em) is a size argument.
  const probed = catalogByKey.get(`command:${name}`);
  const slots = probed?.argumentSlots ?? [];
  const extra = MACRO_PROBES.get(name);
  const params = Math.max(
    isString ? macroParams(expansion) : 0,
    slots.length,
    extra?.params ?? 0,
  );
  const args = Array.from(
    { length: params },
    (_, index) =>
      extra?.argTypes?.[index] ??
      (/^\d/.test(slots[index]?.placeholder ?? "") ? "size" : "original"),
  );
  const filler = args
    .map((type) => (type === "size" ? "{1em}" : "{x}"))
    .join("");
  const calls = [`${name}${filler}`];
  if (probed !== undefined) calls.push(unwrapText(probed.examples[0].input));
  calls.push(...(extra?.calls ?? []));
  add(name, {
    source: "macro",
    args,
    optionalArgs: 0,
    ...probeModes(calls),
    macro: isString ? { expansion } : { computed: true },
  });
}

// Handled inside KaTeX's Parser rather than through a table.
const PARSER_COMMANDS = [
  [
    "\\limits",
    ["math"],
    "operator modifier; only valid directly after an operator",
  ],
  [
    "\\nolimits",
    ["math"],
    "operator modifier; only valid directly after an operator",
  ],
  ["\\cr", ["math", "text"], "row separator, as \\\\"],
];
for (const [name, modes, note] of PARSER_COMMANDS) {
  add(name, {
    source: "parser",
    args: [],
    optionalArgs: 0,
    modes,
    parserNote: note,
  });
}

// Group openers and closers only render as a pair.
const PAIRS = [["\\bgroup", "\\egroup"]];
for (const [open, close] of PAIRS) {
  const { modes } = probeModes([`${open} x ${close}`]);
  for (const [name, partner] of [
    [open, close],
    [close, open],
  ]) {
    const entry = commands.get(name);
    if (entry !== undefined)
      commands.set(name, { ...entry, modes, pairsWith: partner });
  }
}

for (const entry of catalog.entries) {
  if (entry.kind === "command" && !commands.has(entry.name)) {
    throw new Error(
      `${entry.name} is in katex-catalog.json but in no KaTeX table.`,
    );
  }
}

const commandsWithoutModes = [...commands.values()]
  .filter((entry) => entry.modes.length === 0)
  .map((entry) => entry.name);
if (commandsWithoutModes.length > 0) {
  throw new Error(
    `No mode found for: ${commandsWithoutModes.join(", ")}. Add a MACRO_PROBES entry.`,
  );
}

// ---------------------------------------------------------------------------
// Environments
// ---------------------------------------------------------------------------

const environmentTable = Object.entries(environments).map(([name, spec]) => {
  const args = resolveArgTypes(spec);
  const preambles = args.length === 0 ? [""] : ["{c}", "{1}", "{cc}"];
  const sample = (body, display) =>
    preambles.some((preamble) =>
      renders(`\\begin{${name}}${preamble} ${body} \\end{${name}}`, display),
    );
  const inline = sample("x", false);
  const display = sample("x", true);
  const anyMode = (body) => sample(body, false) || sample(body, true);
  return {
    name,
    args,
    optionalArgs: spec.numOptionalArgs ?? 0,
    modes: spec.allowedInText === true ? ["math", "text"] : ["math"],
    placement: inline ? "inline" : display ? "display-only" : "unrenderable",
    columns: anyMode("x & x"),
    rows: anyMode("x \\\\ x"),
    category: categoryFor("environment", name),
    completion: completionFor("environment", name),
  };
});

// ---------------------------------------------------------------------------
// Characters and delimiters
// ---------------------------------------------------------------------------

const byCodePoint = (left, right) => {
  const a = [...left].map((c) => c.codePointAt(0));
  const b = [...right].map((c) => c.codePointAt(0));
  for (let i = 0; i < Math.min(a.length, b.length); i += 1)
    if (a[i] !== b[i]) return a[i] - b[i];
  return a.length - b.length;
};
// Macros named by a literal character, such as `~` or `≠`. One that fails the
// strict probe in both modes (®) keeps an empty mode list.
const characterMacros = Object.entries(macros)
  .filter(([name]) => !name.startsWith("\\") && !name.includes("@"))
  .map(([name, expansion]) => ({
    name,
    modes: probeModes([`a${name}b`]).modes,
    macro: typeof expansion === "string" ? { expansion } : { computed: true },
  }))
  .sort((a, b) => byCodePoint(a.name, b.name));

const characterNames = (mode) =>
  [
    ...new Set([
      ...Object.keys(symbols[mode]).filter((name) => !name.startsWith("\\")),
      ...characterMacros
        .filter((entry) => entry.modes.includes(mode))
        .map((entry) => entry.name),
    ]),
  ].sort(byCodePoint);
const nonCommandFunctions = Object.keys(functions)
  .filter((name) => !name.startsWith("\\"))
  .sort(byCodePoint);

const grammar = {
  katexVersion,
  generatedBy: "scripts/extract-katex-grammar.mjs",
  notes: [
    "Argument types are KaTeX's own: math, text, original (the surrounding mode), primitive (one token), color, size, url, raw, hbox. Optional arguments come first.",
    "Environment placement and the columns/rows flags come from render probes under the strict policy; everything else comes from KaTeX's parser tables.",
    "Macro modes come from probes. Computed macros take their argument count from katex-catalog.json.",
    "Names containing @ are omitted: user input cannot reach them.",
    "characterMacros are macros named by a literal character, with probed modes; those names are also listed in characters. An empty mode list means the strict policy rejects it.",
  ],
  commands: [...commands.values()].sort((a, b) => byCodePoint(a.name, b.name)),
  environments: environmentTable.sort((a, b) => byCodePoint(a.name, b.name)),
  characterMacros,
  delimiters: [...delimiterSet].sort(byCodePoint),
  characters: {
    math: characterNames("math"),
    text: characterNames("text"),
    functions: nonCommandFunctions,
  },
};

const serialized = `${JSON.stringify(grammar, null, 2)}\n`;
if (checkOnly) {
  const current = readFileSync(outputPath, "utf8").replace(/\r\n/g, "\n");
  if (current !== serialized) {
    console.error("katex-grammar.json is stale. Run npm run grammar:extract.");
    process.exit(1);
  }
  console.log("katex-grammar.json is up to date.");
} else {
  writeFileSync(outputPath, serialized);
  const placements = Object.groupBy(
    grammar.environments,
    (env) => env.placement,
  );
  console.log(
    `Wrote ${grammar.commands.length} commands, ${grammar.environments.length} environments ` +
      `(${Object.entries(placements)
        .map(([key, list]) => `${list.length} ${key}`)
        .join(", ")}), ${grammar.delimiters.length} delimiters.`,
  );
}
