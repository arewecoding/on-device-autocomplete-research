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
// The facts are probed under both strict settings the Rust grammar models:
// `policy.strict` ("error") fills the main tables, and `defaultStrictness`
// records only what differs under KaTeX's default ("warn").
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
        'export { getCharacterMetrics } from "./fontMetrics";',
        'export { wideCharacterFont } from "./wide-character";',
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
const quietly = (action) => {
  for (const [method] of silenced) console[method] = () => {};
  try {
    return action();
  } catch {
    return null;
  } finally {
    for (const [method, original] of silenced) console[method] = original;
  }
};
// KaTeX's own default, the second setting the facts are probed under.
const DEFAULT_STRICT = "warn";
let strictSetting = policy.strict;
const underDefault = (action) => {
  strictSetting = DEFAULT_STRICT;
  try {
    return action();
  } finally {
    strictSetting = policy.strict;
  }
};
const settings = (displayMode, maxExpand = policy.maxExpand) => ({
  displayMode,
  throwOnError: policy.throwOnError,
  trust: policy.trust,
  strict: strictSetting,
  maxExpand,
  maxSize: policy.maxSize,
});
const renders = (source, displayMode = false, maxExpand) =>
  quietly(() =>
    katex.renderToString(source, settings(displayMode, maxExpand)),
  ) !== null;
// The parse tree, or null. Much faster than a render, but it misses the few
// errors that only the builders raise.
const parseTree = (source, displayMode = false) =>
  quietly(() => katex.__parse(source, settings(displayMode)));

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

// `\@...` names are internal and left out, except `\@char`, which `\char`
// expands to and which KaTeX renders when a formula names it (it is never
// completed). Names like `\\cdleft` lex as `\\` followed by letters, so no
// formula can reach them.
const isReachable = (name) =>
  name.startsWith("\\") &&
  (!name.includes("@") || name === "\\@char") &&
  !/^\\\\./.test(name);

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
      // The sign is pasted in front of a size, so the `x` filler fails.
      filled: { 0: "{+}" },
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
// Grammar facts
// ---------------------------------------------------------------------------

// How to use the commands whose syntax an argument list cannot express. A call
// that does not start with the command cannot make it a script operand.
const CALLS = new Map(
  Object.entries({
    "\\(": ["\\(x\\)"],
    "\\)": ["\\(x\\)"],
    "\\\\": ["a\\\\b"],
    "\\above": ["a \\above{1pt} b"],
    "\\begin": ["\\begin{matrix}x\\end{matrix}"],
    "\\end": ["\\begin{matrix}x\\end{matrix}"],
    "\\begingroup": ["\\begingroup x\\endgroup"],
    "\\endgroup": ["\\begingroup x\\endgroup"],
    "\\bgroup": ["\\bgroup x\\egroup"],
    "\\egroup": ["{x\\egroup", "\\bgroup x\\egroup"],
    "\\@char": ["\\@char{65}"],
    "\\char": ['\\char"41'],
    "\\cr": ["\\begin{matrix}a\\cr b\\end{matrix}"],
    "\\def": ["\\def\\foo{x}"],
    "\\edef": ["\\edef\\foo{x}"],
    "\\gdef": ["\\gdef\\foo{x}"],
    "\\xdef": ["\\xdef\\foo{x}"],
    "\\let": ["\\let\\foo=x"],
    "\\futurelet": ["\\futurelet\\foo\\relax x"],
    "\\newcommand": ["\\newcommand\\foo{x}"],
    "\\renewcommand": ["\\renewcommand\\frac{x}"],
    "\\providecommand": ["\\providecommand\\foo{x}"],
    "\\global": ["\\global\\def\\foo{x}"],
    "\\long": ["\\long\\def\\foo{x}"],
    "\\expandafter": ["\\expandafter x x"],
    "\\noexpand": ["\\noexpand x"],
    "\\genfrac": ["\\genfrac{(}{)}{1pt}{0}{a}{b}"],
    "\\hline": ["\\begin{matrix}\\hline x\\end{matrix}"],
    "\\hdashline": ["\\begin{matrix}\\hdashline x\\end{matrix}"],
    "\\left": ["\\left( x\\right)"],
    "\\right": ["\\left( x\\right)"],
    "\\middle": ["\\left( x\\middle| x\\right)"],
    "\\limits": ["\\sum\\limits"],
    "\\nolimits": ["\\sum\\nolimits"],
    "\\newline": ["a\\newline b"],
    "\\nonumber": ["\\begin{align}x\\nonumber\\end{align}", "x\\nonumber"],
    "\\notag": ["\\begin{align}x\\notag\\end{align}", "x\\notag"],
    "\\relax": ["x\\relax"],
    "\\verb": ["\\verb|x|"],
    "\\tmspace": MACRO_PROBES.get("\\tmspace").calls,
    // The first argument is a list of key=value pairs.
    "\\htmlData": ["\\htmlData{a=b}{x}"],
  }),
);

const FILLERS = {
  math: "{x}",
  text: "{x}",
  original: "{x}",
  primitive: "{x}",
  hbox: "{x}",
  raw: "{x}",
  color: "{red}",
  size: "{1em}",
  url: "{u}",
};

// `filled[i]` replaces the filler of required argument `i`.
const callOf = (entry, filled = {}) =>
  entry.name +
  entry.args
    .slice(entry.optionalArgs)
    .map((type, index) => filled[index] ?? FILLERS[type])
    .join("");

const callsOf = (entry) => {
  if (CALLS.has(entry.name)) return CALLS.get(entry.name);
  if (entry.infix === true) return [`a ${entry.name} b`];
  const probed = catalogByKey.get(`command:${entry.name}`);
  return [
    callOf(entry),
    ...(probed === undefined ? [] : [unwrapText(probed.examples[0].input)]),
  ];
};

const inMode = (mode, source) =>
  mode === "text" ? `\\text{${source}}` : source;
const rendersAnywhere = (source) => renders(source) || renders(source, true);

const strictModes = (calls) =>
  ["math", "text"].filter((mode) =>
    calls.some((call) => rendersAnywhere(inMode(mode, call))),
  );

// Half a pair costs less than the call that renders both halves.
const COST_CALLS = new Map([
  ["\\bgroup", ["\\bgroup x}"]],
  ["\\egroup", ["{x\\egroup"]],
]);

// Usable as an unbraced script operand (math) or accent operand (text). The
// whole command must stay in the operand: \limits still reaching the operator
// shows that its expansion leaves nothing behind.
const isOperand = (mode, calls) =>
  calls.some((call) =>
    mode === "math"
      ? rendersAnywhere(`x^${call}`) &&
        rendersAnywhere(`x_${call}`) &&
        rendersAnywhere(`\\sum^${call}\\limits`)
      : rendersAnywhere(`\\text{\\'${call}}`),
  );
// These render as `x^\noexpand x`, but only because of the token they act on.
const NEVER_OPERANDS = new Set(["\\expandafter", "\\noexpand"]);
const operandModes = (name, calls) => {
  if (NEVER_OPERANDS.has(name)) return [];
  const own = calls.filter((call) => call.startsWith(name));
  return ["math", "text"].filter((mode) => isOperand(mode, own));
};

// A macro whose expansion only starts with an atom: in math the script takes
// that atom and the rest of the expansion follows in the list, so a further
// script or a prime goes to the last atom of the rest.
const isOperandHead = (name, calls) =>
  !NEVER_OPERANDS.has(name) &&
  !operandModes(name, calls).includes("math") &&
  calls
    .filter((call) => call.startsWith(name))
    .some((call) =>
      [
        `x^${call}`,
        `x_${call}`,
        `x^${call}^2`,
        `x_${call}_2`,
        `x^${call}'`,
      ].every(rendersAnywhere),
    );

// A macro that puts a token after its argument, as \pod puts `)`: a script
// operator at the end of the argument takes it, and so belongs to the atom
// before it.
const takesArgumentScript = (entry) =>
  entry.source === "macro" &&
  entry.args.length === 1 &&
  !CALLS.has(entry.name) &&
  ["{_}", "{x^}", "{x_}"].every((argument) =>
    rendersAnywhere(callOf(entry, { 0: argument })),
  ) &&
  !rendersAnywhere(`${callOf(entry, { 0: "{x_}" })}_2`);

// \limits is accepted after an operator. The parse tree tells it apart from a
// command such as \show, which swallows the next token.
const takesLimits = (name, calls) =>
  calls
    .filter((call) => call.startsWith(name))
    .some((call) =>
      ["\\limits", "\\nolimits"].every(
        (limits) =>
          ["op", "operatorname"].includes(
            (
              parseTree(`${call}${limits}`) ??
              parseTree(`${call}${limits}`, true)
            )?.at(-1)?.type,
          ) &&
          rendersAnywhere(`${call}${limits} x`) &&
          rendersAnywhere(`{${call}${limits}_1^2}`),
      ),
    );

// The fewest expansions under which `source` renders, or null if it never does.
const expansionsOf = (source) => {
  const displayMode = !renders(source);
  if (displayMode && !renders(source, true)) return null;
  if (renders(source, displayMode, 0)) return 0;
  let low = 0;
  let high = policy.maxExpand;
  while (high - low > 1) {
    const middle = (low + high) >> 1;
    if (renders(source, displayMode, middle)) high = middle;
    else low = middle;
  }
  return high;
};

// Macros such as \dots look ahead, so the cost is the highest over several
// following tokens.
const FOLLOWERS = ["", "+", ",", ")", "=", "\\int", "x", "|", "."];
const expansionCost = (modes, calls) => {
  const costs = modes.flatMap((mode) =>
    calls.flatMap((call) =>
      FOLLOWERS.map((next) =>
        expansionsOf(inMode(mode, next === "" ? call : `${call} ${next}`)),
      ),
    ),
  );
  return Math.max(0, ...costs.filter((cost) => cost !== null));
};

const DECLARATIONS = {
  sizing: "sizing",
  styling: "style",
  color: "color",
  font: "font",
};
// A declaration takes the rest of the enclosing expression as its body.
const declarationKind = (name, modes, calls) => {
  if (modes.length === 0) return undefined;
  const [mode] = modes;
  const call = calls[0];
  if (!call.startsWith(name)) return undefined;
  let tree = parseTree(inMode(mode, `${call} x y`));
  if (mode === "text") tree = tree?.[0]?.body;
  if (tree?.length !== 1 || !Array.isArray([tree[0].body].flat())) {
    return undefined;
  }
  if (!JSON.stringify(tree[0].body ?? null).includes('"text":"y"')) {
    return undefined;
  }
  const kind = DECLARATIONS[tree[0].type];
  if (kind === undefined) {
    throw new Error(`${name}: unknown declaration type ${tree[0].type}`);
  }
  const resetsInfix = renders(inMode(mode, `a\\over ${call} b\\over c`));
  if (resetsInfix !== (kind === "sizing")) {
    throw new Error(`${name}: ${kind} declaration, infix reset ${resetsInfix}`);
  }
  return kind;
};

// The mode a macro parses one of its `original` arguments in, found by giving
// it content that only one mode accepts.
const argumentMode = (entry, modes, index) => {
  const accepts = (mode, content) =>
    rendersAnywhere(inMode(mode, callOf(entry, { [index]: `{${content}}` })));
  // Content that is never parsed may name anything.
  if (modes.every((mode) => accepts(mode, "\\undefinedcontrol"))) return "raw";
  if (modes.includes("math")) {
    const math = accepts("math", "x^2");
    const text = accepts("math", "\u00e9");
    if (text && !math) return "text";
    if (math && !text && modes.includes("text") && accepts("text", "x^2")) {
      return "math";
    }
  }
  return "original";
};

// How the body of a one-argument macro differs from a plain group.
const bodyKind = (entry) => {
  if (entry.args.length !== 1 || entry.args[0] === "size") return undefined;
  const call = (content) => callOf(entry, { 0: `{${content}}` });
  if (JSON.stringify(parseTree(call("x")))?.includes('"type":"leftright"')) {
    return "delimited";
  }
  // \cr ends a row only inside an environment, so the argument is one.
  if (renders(call("a\\cr b"), true)) return "rows";
  return undefined;
};

// What the argument adds to the cost of a use: macros such as \set walk it
// token by token, and some expand it more than once. `cost` is the cost with
// `x` for every argument. What a macro costs inside a walked argument depends
// on the length of its expansion, not on a number of copies; see walkedCost.
const COPY_MARKERS = ["\\,", "\\ne "];
const argumentCosts = (entry, modes) => {
  const result = { argTokenCost: 0, argBarCost: 0, argCopies: 1 };
  for (let index = 0; index < entry.args.length; index += 1) {
    if (!["math", "text", "original"].includes(entry.args[index])) continue;
    for (const mode of modes) {
      const cost = (content) =>
        expansionsOf(inMode(mode, callOf(entry, { [index]: `{${content}}` })));
      const one = cost("x");
      const many = cost("x".repeat(10));
      if (one === null || many === null) continue;
      const perToken = Math.ceil((many - one) / 9);
      const bar = cost("x|x");
      result.argTokenCost = Math.max(result.argTokenCost, perToken);
      if (bar !== null) {
        result.argBarCost = Math.max(
          result.argBarCost,
          bar - one - 2 * perToken,
        );
      }
      for (const marker of perToken > 0 ? [] : COPY_MARKERS) {
        const marked = [cost(marker), cost(marker.repeat(2))];
        if (!marked.includes(null)) {
          result.argCopies = Math.max(
            result.argCopies,
            Math.ceil((marked[1] - marked[0]) / expansionsOf(marker)),
          );
        }
      }
    }
  }
  return result;
};

const acceptsStar = (entry) =>
  entry.macro?.expansion?.includes("\\@ifstar") === true &&
  ["math", "text"].some((mode) =>
    rendersAnywhere(
      inMode(mode, callOf(entry).replace(entry.name, `${entry.name} *`)),
    ),
  );

// The units a command with one size argument takes: \mkern only mu and \kern
// no mu, unless KaTeX's default lets both through with a warning.
const sizeUnits = (entry, modes) => {
  if (entry.args.join() !== "size" || entry.infix === true) return undefined;
  if (modes.length === 0) return undefined;
  const [mu, em] = ["{1mu}", "{1em}"].map((size) =>
    modes.some((mode) =>
      rendersAnywhere(inMode(mode, callOf(entry, { 0: size }))),
    ),
  );
  if (mu && em) return undefined;
  if (mu) return "mu";
  if (em) return "no-mu";
  throw new Error(`${entry.name}: takes neither mu nor em`);
};

// The units of each size argument, per mode, for the commands that have
// several and restrict some: \tmspace hands one to \mskip and another to
// \kern. A unit is allowed if the command renders with some units in the other
// sizes; an argument a mode discards therefore takes any.
const sizeArgUnits = (entry, modes) => {
  const required = entry.args.slice(entry.optionalArgs);
  const sizes = required.flatMap((type, index) =>
    type === "size" ? [index] : [],
  );
  if (sizes.length < 2) return undefined;
  const samples = ["{1mu}", "{1em}"];
  const unitsOf = (mode, index) => {
    if (!modes.includes(mode)) return "any";
    const others = sizes
      .filter((other) => other !== index)
      .reduce(
        (choices, other) =>
          choices.flatMap((filled) =>
            samples.map((size) => ({ ...filled, [other]: size })),
          ),
        [MACRO_PROBES.get(entry.name)?.filled ?? {}],
      );
    const [mu, em] = samples.map((size) =>
      others.some((filled) =>
        rendersAnywhere(
          inMode(mode, callOf(entry, { ...filled, [index]: size })),
        ),
      ),
    );
    if (mu && em) return "any";
    if (mu) return "mu";
    if (em) return "no-mu";
    throw new Error(`${entry.name}: size ${index} takes neither mu nor em`);
  };
  const units = sizes.map((index) => ({
    math: unitsOf("math", index),
    text: unitsOf("text", index),
  }));
  if (units.every(({ math, text }) => math === "any" && text === "any")) {
    return undefined;
  }
  // The entries are by position among all size arguments.
  if (entry.args.slice(0, entry.optionalArgs).includes("size")) {
    throw new Error(`${entry.name}: restricted sizes after an optional size`);
  }
  return units;
};

// Probes the facts of one command under the current strict setting. `args` are
// the argument types, which `entry` only gets refined under the main setting.
const commandFacts = (name, entry, refineArgs) => {
  const calls = callsOf(entry);
  const modes = strictModes(calls);
  let args = entry.args;
  let body;
  let argCost = { argTokenCost: 0, argBarCost: 0, argCopies: 1 };
  const plainMacro = entry.source === "macro" && entry.args.length > 0;
  if (plainMacro && !CALLS.has(name)) {
    if (refineArgs) {
      args = entry.args.map((type, index) =>
        type === "original" ? argumentMode(entry, modes, index) : type,
      );
    }
    if (args[0] !== "raw") body = bodyKind(entry);
  }
  const cost = expansionCost(modes, COST_CALLS.get(name) ?? calls);
  if (plainMacro && !CALLS.has(name)) {
    argCost = argumentCosts(entry, modes);
  }
  const declaration = declarationKind(name, modes, calls);
  const units = sizeUnits(entry, modes);
  const argUnits = sizeArgUnits(entry, modes);
  return {
    args,
    facts: {
      modes,
      operand: operandModes(name, calls),
      ...(isOperandHead(name, calls) ? { operandHead: true } : {}),
      ...(takesArgumentScript(entry) ? { argumentScript: true } : {}),
      ...(takesLimits(name, calls) ? { limits: true } : {}),
      ...(declaration === undefined ? {} : { declaration }),
      ...(body === undefined ? {} : { body }),
      ...(acceptsStar(entry) ? { star: true } : {}),
      ...(units === undefined ? {} : { sizeUnits: units }),
      ...(argUnits === undefined ? {} : { sizeArgUnits: argUnits }),
      ...(cost === 0 ? {} : { expansionCost: cost }),
      ...(argCost.argTokenCost === 0
        ? {}
        : { argTokenCost: argCost.argTokenCost }),
      ...(argCost.argBarCost === 0 ? {} : { argBarCost: argCost.argBarCost }),
      ...(argCost.argCopies === 1 ? {} : { argCopies: argCost.argCopies }),
    },
  };
};

for (const [name, entry] of commands) {
  commands.set(name, { ...entry, ...commandFacts(name, entry, true) });
}

const defaultCommandFacts = underDefault(
  () =>
    new Map(
      [...commands].map(([name, entry]) => [
        name,
        commandFacts(name, entry, false).facts,
      ]),
    ),
);

// ---------------------------------------------------------------------------
// Environments
// ---------------------------------------------------------------------------

// The most cells a row can have; null if there is no limit.
const MANY_CELLS = 24;
const cellLimit = (name, preamble) => {
  for (let cells = 1; cells <= MANY_CELLS; cells += 1) {
    const row = Array(cells).fill("x").join("&");
    const source = `\\begin{${name}}${preamble} ${row} \\end{${name}}`;
    if (!rendersAnywhere(source)) {
      // 0 when not even one cell renders (an invalid preamble).
      return cells - 1;
    }
  }
  return null;
};

const columnRule = (name, hasArgument) => {
  const expect = (label, preambles) =>
    preambles.every(
      ([preamble, limit]) => cellLimit(name, preamble) === limit,
    ) && label;
  if (!hasArgument) {
    const limit = cellLimit(name, "");
    return limit ?? "unlimited";
  }
  const rule =
    expect("preamble", [
      ["{c}", 1],
      ["{ccc}", 3],
      ["{c|c}", 3],
      ["{:c}", 2],
      ["{}", null],
    ]) ||
    // The count is at least 1: KaTeX refuses {0} and {}.
    expect("twice-argument", [
      ["{1}", 2],
      ["{3}", 6],
      ["{0}", 0],
      ["{}", 0],
    ]) ||
    // KaTeX's default only warns about cells past the preamble.
    expect("unlimited", [
      ["{c}", null],
      ["{c|c}", null],
      ["{:c}", null],
    ]) ||
    expect(1, [
      ["{c}", 1],
      ["{l}", 1],
      ["{}", 1],
    ]);
  if (rule === false) throw new Error(`${name}: unknown column rule`);
  return rule;
};

const environmentEntry = ([name, spec]) => {
  const args = resolveArgTypes(spec);
  const preambles = args.length === 0 ? [""] : ["{c}", "{1}", "{cc}"];
  const sample = (body, display) =>
    preambles.some((preamble) =>
      renders(`\\begin{${name}}${preamble} ${body} \\end{${name}}`, display),
    );
  const inline = sample("x", false);
  const display = sample("x", true);
  const anyMode = (body) => sample(body, false) || sample(body, true);
  const columns = anyMode("x & x");
  return {
    name,
    args,
    optionalArgs: spec.numOptionalArgs ?? 0,
    modes: spec.allowedInText === true ? ["math", "text"] : ["math"],
    placement: inline ? "inline" : display ? "display-only" : "unrenderable",
    columns,
    rows: anyMode("x \\\\ x"),
    maxColumns: columnRule(name, args.length > (spec.numOptionalArgs ?? 0)),
    // Whether a row end closes a \tag, so that the next row may have its own.
    collectsTags: sample("\\tag{1} x \\\\ \\tag{2} x", true),
    hasCr: anyMode("x \\cr x"),
    category: categoryFor("environment", name),
    completion: completionFor("environment", name),
  };
};
const environmentTable = Object.entries(environments).map(environmentEntry);

// Only the cell limit may differ under KaTeX's default.
const defaultEnvironments = underDefault(() =>
  Object.entries(environments)
    .map(environmentEntry)
    .flatMap((relaxed, index) => {
      const strict = environmentTable[index];
      const { maxColumns, ...rest } = relaxed;
      const same = JSON.stringify({ ...strict, maxColumns: undefined });
      if (JSON.stringify({ ...rest, maxColumns: undefined }) !== same) {
        throw new Error(`${strict.name}: more than maxColumns differs.`);
      }
      return maxColumns === strict.maxColumns
        ? []
        : [{ name: strict.name, maxColumns }];
    }),
);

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
const characterFacts = (name) => {
  const { modes } = probeModes([`a${name}b`]);
  const cost = expansionCost(modes, [name]);
  return {
    modes,
    operand: operandModes(name, [name]),
    ...(takesLimits(name, [name]) ? { limits: true } : {}),
    ...(cost === 0 ? {} : { expansionCost: cost }),
  };
};
const characterMacros = Object.entries(macros)
  .filter(([name]) => !name.startsWith("\\") && !name.includes("@"))
  .map(([name, expansion]) => ({
    name,
    ...characterFacts(name),
    macro: typeof expansion === "string" ? { expansion } : { computed: true },
  }))
  .sort((a, b) => byCodePoint(a.name, b.name));
const defaultCharacterFacts = underDefault(
  () =>
    new Map(characterMacros.map(({ name }) => [name, characterFacts(name)])),
);

// ---------------------------------------------------------------------------
// Walked arguments
// ---------------------------------------------------------------------------

// A walker such as \Set expands its argument itself and pays for every token of
// the result, on top of the expansions. walkedCost is what one use of a command
// adds there, in place of the one of a plain token. Only math is measured: a
// walker expands text inside its argument with the math-mode definitions, so no
// macro is safe there.

// KaTeX's default, which the Rust grammar's budget uses. The policy's lower
// limit would cut the measurement off.
const MAX_EXPAND = 1000;

// The fewest expansions under which `source` parses, or null if it never does.
// The parse counts expansions as a render does, and is much faster.
const parseCost = (source) => {
  const parses = (displayMode, maxExpand) =>
    quietly(() => {
      katex.__parse(source, settings(displayMode, maxExpand));
      return true;
    }) === true;
  const displayMode = !parses(false, MAX_EXPAND);
  if (displayMode && !parses(true, MAX_EXPAND)) return null;
  let low = -1;
  let high = MAX_EXPAND;
  while (high - low > 1) {
    const middle = (low + high) >> 1;
    if (parses(displayMode, middle)) high = middle;
    else low = middle;
  }
  return high;
};

const walkers = [...commands.values()].filter(
  (entry) => entry.facts.argTokenCost !== undefined,
);
// Not macros, but a walker changes what they cost or whether they work: it
// rewrites \|, and it rejects the rest before they can take effect.
const WALKED_SYMBOLS = new Set([
  "\\|",
  "\\def",
  "\\gdef",
  "\\let",
  "\\futurelet",
  "\\verb",
]);
// Never fits: the command renders, but not inside a walked argument.
const UNWALKABLE = MAX_EXPAND + 1;
// `|` is charged by argBarCost, so it does not follow here.
const WALK_FOLLOWERS = FOLLOWERS.filter((next) => next !== "|");

const walkedCost = (call) => {
  let result = 0;
  let measured = false;
  for (const walker of walkers) {
    const walk = (content) => parseCost(callOf(walker, { 0: `{${content}}` }));
    for (const next of WALK_FOLLOWERS) {
      const unit = next === "" ? call : `${call} ${next}`;
      const [empty, one, two] = [next, unit, `${unit} ${unit}`].map(walk);
      if (empty === null || one === null) continue;
      measured = true;
      result = Math.max(result, one - empty);
      if (two !== null) {
        result = Math.max(result, two - one - (next === "" ? 0 : 1));
      }
    }
  }
  return measured ? result : UNWALKABLE;
};

// The calls with a walked cost, to check the bound they give.
const walked = [];
const measureWalked = (name, modes, call, expands) => {
  if (!modes.includes("math")) return {};
  if (!expands && !WALKED_SYMBOLS.has(name)) return {};
  const cost = walkedCost(call);
  if (cost <= 1) return {};
  walked.push({ name, call, cost });
  return { walkedCost: cost };
};
for (const [name, entry] of commands) {
  const expands = entry.facts.expansionCost !== undefined;
  // The last call of a pair is the one that is balanced on its own.
  const call = CALLS.has(name) ? CALLS.get(name).at(-1) : callOf(entry);
  Object.assign(
    entry.facts,
    measureWalked(name, entry.facts.modes, call, expands),
  );
}
for (const entry of characterMacros) {
  const expands = entry.expansionCost !== undefined;
  Object.assign(
    entry,
    measureWalked(entry.name, entry.modes, entry.name, expands),
  );
}

// A walked cost is measured again only where another fact differs.
const sameFacts = (strict, relaxed) =>
  JSON.stringify({ ...strict, walkedCost: undefined }) ===
  JSON.stringify({ ...relaxed, walkedCost: undefined });
const withoutWalked = ({ walkedCost, ...rest }) => rest;
underDefault(() => {
  for (const [name, entry] of commands) {
    const facts = defaultCommandFacts.get(name);
    if (sameFacts(entry.facts, facts)) {
      defaultCommandFacts.set(name, entry.facts);
      continue;
    }
    const call = CALLS.has(name) ? CALLS.get(name).at(-1) : callOf(entry);
    const expands = facts.expansionCost !== undefined;
    Object.assign(facts, measureWalked(name, facts.modes, call, expands));
  }
  for (const entry of characterMacros) {
    const facts = defaultCharacterFacts.get(entry.name);
    const { name, macro, ...strict } = entry;
    if (sameFacts(strict, facts)) {
      defaultCharacterFacts.set(name, strict);
      continue;
    }
    const expands = facts.expansionCost !== undefined;
    Object.assign(facts, measureWalked(name, facts.modes, name, expands));
  }
});

// As many copies as the walked costs allow must not exhaust maxExpand, alone or
// in a nested walker, where every level pays again.
const exhausts = (source) =>
  quietly(() => {
    try {
      katex.__parse(source, {
        ...settings(true, MAX_EXPAND),
        strict: "ignore",
      });
      return false;
    } catch (error) {
      return error.message.includes("Too many expansions");
    }
  });
for (const walker of walkers) {
  const wrap = (content) => callOf(walker, { 0: `{${content}}` });
  const own = walker.facts.expansionCost;
  for (const { name, call, cost } of walked) {
    const copies = (budget) =>
      `${call} `.repeat(Math.max(0, Math.floor(budget / cost)));
    const sources = [
      wrap(copies(MAX_EXPAND - own)),
      wrap(wrap(copies((MAX_EXPAND - own - walker.facts.walkedCost) / 2))),
    ];
    if (sources.some(exhausts)) {
      throw new Error(
        `${walker.name}: walkedCost ${cost} of ${name} is too low.`,
      );
    }
  }
}

const characterNames = (mode, entries = characterMacros) =>
  [
    ...new Set([
      ...Object.keys(symbols[mode]).filter((name) => !name.startsWith("\\")),
      ...entries
        .filter((entry) => entry.modes.includes(mode))
        .map((entry) => entry.name),
    ]),
  ].sort(byCodePoint);
const nonCommandFunctions = Object.keys(functions)
  .filter((name) => !name.startsWith("\\"))
  .sort(byCodePoint);

// ---------------------------------------------------------------------------
// Delimiters
// ---------------------------------------------------------------------------

// KaTeX's set lists symbols; a macro that expands to exactly one of them
// (\darr, \lang) works too.
const isDelimiter = (token) =>
  renders(`\\left${token} x\\right${token}`) &&
  renders(`\\left.\\middle${token}\\right.`) &&
  parseTree(`\\big${token}`)?.length === 1;
const delimiters = new Set(delimiterSet);
for (const name of [
  ...commands.keys(),
  ...Object.keys(symbols.math),
  ...characterMacros.map((entry) => entry.name),
]) {
  if (isDelimiter(name)) delimiters.add(name);
}
for (const name of delimiterSet) {
  if (!isDelimiter(name)) throw new Error(`${name} is not a delimiter.`);
}
// KaTeX's default does not change what can follow \left.
underDefault(() => {
  for (const name of [
    ...commands.keys(),
    ...Object.keys(symbols.math),
    ...characterMacros.map((entry) => entry.name),
  ]) {
    if (isDelimiter(name) !== delimiters.has(name)) {
      throw new Error(`${name}: delimiter status depends on strict.`);
    }
  }
});

// ---------------------------------------------------------------------------
// Code points
// ---------------------------------------------------------------------------

// KaTeX's blocks and symbol tables end inside plane 1.
const LAST_CODE_POINT = 0x1ffff;
const COMBINING_FIRST = 0x300;
const COMBINING_LAST = 0x36f;

// Past plane 1 no symbol, block or font rule applies, so under KaTeX's default
// every code point there is one kind of unknown symbol. They are sampled.
const HIGHEST_CODE_POINT = 0x10ffff;
const upperSamples = [];
for (let code = LAST_CODE_POINT + 1; code < HIGHEST_CODE_POINT; code += 997) {
  upperSamples.push(code);
}
upperSamples.push(HIGHEST_CODE_POINT);

// The code points that render alone, outside the lexer's own punctuation.
// Those in `known` are taken as accepted.
const renderedCodePoints = (mode, known) => {
  const accepted = [];
  const confirmed = [...known];
  for (let code = 0x21; code <= LAST_CODE_POINT; code += 1) {
    if (code >= 0xd800 && code <= 0xdfff) continue;
    // `\` starts a command; `%` starts a comment, which renders as nothing.
    if (code === 0x5c || code === 0x25 || known.has(code)) continue;
    const character = String.fromCodePoint(code);
    if (parseTree(inMode(mode, character)) !== null) accepted.push(code);
  }
  // Render in blocks, and one by one only where a block fails.
  const confirm = (codes) => {
    const source = codes.map((code) => String.fromCodePoint(code)).join(" ");
    if (renders(inMode(mode, source))) confirmed.push(...codes);
    else if (codes.length > 1) {
      const half = codes.length >> 1;
      confirm(codes.slice(0, half));
      confirm(codes.slice(half));
    }
  };
  for (let start = 0; start < accepted.length; start += 256) {
    confirm(accepted.slice(start, start + 256));
  }
  return confirmed.sort((a, b) => a - b);
};

const ranges = (codes) => {
  const result = [];
  for (const code of codes) {
    const last = result.at(-1);
    if (last !== undefined && last[1] + 1 === code) last[1] = code;
    else result.push([code, code]);
  }
  return result;
};

const combiningMarks = (mode) => {
  const marks = [];
  for (let code = COMBINING_FIRST; code <= COMBINING_LAST; code += 1) {
    if (renders(inMode(mode, `x${String.fromCodePoint(code)}`)))
      marks.push(code);
  }
  return marks;
};

// The characters among `candidates` that take no combining mark, such as `~`.
const unmarkableOf = (mode, marks, candidates) => {
  const unmarkable = [];
  const markedAll = (code) =>
    marks.map((mark) => String.fromCodePoint(code, mark)).join(" ");
  const sift = (codes) => {
    if (parseTree(inMode(mode, codes.map(markedAll).join(" "))) !== null)
      return;
    if (codes.length > 1) {
      const half = codes.length >> 1;
      sift(codes.slice(0, half));
      sift(codes.slice(half));
      return;
    }
    const [code] = codes;
    const some = marks.some(
      (mark) =>
        parseTree(inMode(mode, String.fromCodePoint(code, mark))) !== null,
    );
    if (some) {
      throw new Error(`U+${code.toString(16)} takes only some marks.`);
    }
    unmarkable.push(code);
  };
  for (let start = 0; start < candidates.length; start += 64) {
    sift(candidates.slice(start, start + 64));
  }
  return unmarkable;
};

// Characters that render in a list but not as an unbraced operand.
const isNonOperand = (mode, code) => {
  const character = String.fromCodePoint(code);
  return mode === "math"
    ? !renders(`x^${character}`) || !renders(`\\sum^${character}\\limits`)
    : parseTree(`\\text{\\'${character}}`) === null;
};

const measureCodePoints = (mode) => {
  const accepted = renderedCodePoints(mode, new Set());
  const marks = combiningMarks(mode);
  return {
    accepted,
    marks,
    nonOperands: accepted.filter((code) => isNonOperand(mode, code)),
    unmarkable: unmarkableOf(mode, marks, accepted),
  };
};

// Under KaTeX's default, which accepts a superset, so only the characters and
// properties that the main setting rejects are probed again.
const relaxCodePoints = (mode, strict) =>
  underDefault(() => {
    const known = new Set(strict.accepted);
    const accepted = renderedCodePoints(mode, known);
    const marks = combiningMarks(mode);
    if (strict.marks.some((mark) => !marks.includes(mark))) {
      throw new Error(`${mode}: the default rejects a combining mark.`);
    }
    const added = accepted.filter((code) => !known.has(code));
    const sameMarks = marks.length === strict.marks.length;
    const candidates = sameMarks
      ? [...strict.unmarkable, ...added].sort((a, b) => a - b)
      : accepted;
    for (const code of upperSamples) {
      const character = String.fromCodePoint(code);
      if (
        !renders(inMode(mode, character)) ||
        isNonOperand(mode, code) ||
        unmarkableOf(mode, marks, [code]).length > 0
      ) {
        throw new Error(
          `${mode}: U+${code.toString(16)} is not an ordinary symbol.`,
        );
      }
    }
    return {
      accepted,
      marks,
      nonOperands: [...strict.nonOperands, ...added]
        .sort((a, b) => a - b)
        .filter((code) => isNonOperand(mode, code)),
      unmarkable: unmarkableOf(mode, marks, candidates),
    };
  });

const codePointRanges = ({ accepted, marks, nonOperands, unmarkable }) => ({
  characters: ranges(accepted),
  marks: ranges(marks),
  nonOperands: ranges(nonOperands),
  unmarkable: ranges(unmarkable),
});

const codePoints = {};
const defaultCodePoints = {};
for (const mode of ["math", "text"]) {
  const strict = measureCodePoints(mode);
  codePoints[mode] = codePointRanges(strict);
  const relaxed = codePointRanges(relaxCodePoints(mode, strict));
  // The sampled planes, appended to the probed ones.
  const last = relaxed.characters.at(-1);
  if (last[1] === LAST_CODE_POINT) last[1] = HIGHEST_CODE_POINT;
  else relaxed.characters.push([LAST_CODE_POINT + 1, HIGHEST_CODE_POINT]);
  defaultCodePoints[mode] = Object.fromEntries(
    Object.entries(relaxed).filter(
      ([table, value]) =>
        JSON.stringify(value) !== JSON.stringify(codePoints[mode][table]),
    ),
  );
}

// Characters parsed as big operators take \limits and are never operands.
for (const name of nonCommandFunctions.filter((n) => n.codePointAt(0) > 0x7f)) {
  if (!takesLimits(name, [name])) {
    throw new Error(`Function character ${name} does not take \\limits.`);
  }
}

// ---------------------------------------------------------------------------
// Glyphs that a font lacks
// ---------------------------------------------------------------------------

// Under strict "error" KaTeX refuses a glyph that the font in effect, and the
// font it falls back to, have no metrics for (`symbolNotInFont`). The text
// weight, shape and family decide that font, and an operator name looks its
// symbols up as text ones. Each context has a bit; what a bit does not say is
// drawable. KaTeX's default draws all of it.
const GLYPH_CONTEXTS = [
  { bit: 0 },
  { bit: 1, bold: true },
  { bit: 2, italic: true },
  { bit: 3, bold: true, italic: true },
  { bit: 4, family: "textsf" },
  { bit: 5, family: "textsf", bold: true },
  { bit: 6, family: "textsf", italic: true },
  { bit: 7, family: "texttt" },
];
const OPERATOR_BIT = 8;

const inContext = (mode, context, source) => {
  let wrapped = mode === "math" ? `$${source}$` : source;
  if (context.italic) wrapped = `\\textit{${wrapped}}`;
  if (context.bold) wrapped = `\\textbf{${wrapped}}`;
  if (context.family) wrapped = `\\${context.family}{${wrapped}}`;
  if (context.bit !== 0) return wrapped;
  return mode === "math" ? source : `\\text{${source}}`;
};
// The contexts in which a typed symbol can lack a glyph that it has in plain
// text or math: a family only ever adds a font to look in.
const symbolContexts = (mode) => [
  ...GLYPH_CONTEXTS.filter(
    ({ bit }) => bit > 0 && bit < 4 && (mode === "math" || bit !== 0),
  ).map((context) => ({
    bit: context.bit,
    wrap: (source) => inContext(mode, context, source),
  })),
  ...(mode === "text"
    ? GLYPH_CONTEXTS.filter(({ bit }) => bit === 5 || bit === 6).map(
        (context) => ({
          bit: context.bit,
          wrap: (source) => inContext(mode, context, source),
        }),
      )
    : [
        {
          bit: OPERATOR_BIT,
          wrap: (source) => `\\operatorname{${source}}`,
        },
      ]),
];

const lacksGlyph = (source) => {
  const saved = silenced.map(([method]) => console[method]);
  for (const [method] of silenced) console[method] = () => {};
  try {
    katex.renderToString(source, settings(false));
    return false;
  } catch (error) {
    return error.message.includes("No character metrics for");
  } finally {
    silenced.forEach(([method], index) => {
      console[method] = saved[index];
    });
  }
};

// `[first, last, mask]` of the code points with a non-zero mask.
const maskRanges = (masks) => {
  const result = [];
  for (const [code, mask] of [...masks].sort(([a], [b]) => a - b)) {
    if (mask === 0) continue;
    const last = result.at(-1);
    if (last !== undefined && last[1] + 1 === code && last[2] === mask) {
      last[1] = code;
    } else result.push([code, code, mask]);
  }
  return result;
};

// The bits of each item, found by rendering blocks and halving those that fail.
const measureGaps = (mode, items, sourceOf) => {
  const masks = new Map(items.map((item) => [item, 0]));
  for (const { bit, wrap } of symbolContexts(mode)) {
    // `{}` keeps neighbours from forming a ligature.
    const source = (block) => wrap(block.map(sourceOf).join("{}"));
    const sift = (block) => {
      if (renders(source(block))) return;
      if (block.length > 1) {
        const half = block.length >> 1;
        sift(block.slice(0, half));
        sift(block.slice(half));
      } else if (lacksGlyph(source(block))) {
        masks.set(block[0], masks.get(block[0]) | (1 << bit));
      }
    };
    for (let start = 0; start < items.length; start += 128) {
      sift(items.slice(start, start + 128));
    }
  }
  return masks;
};

const typedCodePoints = (mode) => {
  const codes = new Set([0x20]);
  for (const [first, last] of codePoints[mode].characters) {
    for (let code = first; code <= last; code += 1) codes.add(code);
  }
  for (const name of characterNames(mode)) {
    if ([...name].length === 1) codes.add(name.codePointAt(0));
  }
  return [...codes].sort((a, b) => a - b);
};

const characterGaps = (mode) =>
  maskRanges(
    measureGaps(mode, typedCodePoints(mode), (code) =>
      String.fromCodePoint(code),
    ),
  );

// The accent of a combining mark. `i` and `j` lose their dot under it, so a
// font can lack that too: `dotless` holds what they lack beyond the others.
const markGaps = (mode) => {
  const marks = codePoints[mode].marks.flatMap(([first, last]) =>
    Array.from({ length: last - first + 1 }, (_, index) => first + index),
  );
  const gapsOn = (base) =>
    measureGaps(mode, marks, (mark) =>
      String.fromCodePoint(base.codePointAt(0), mark),
    );
  const all = gapsOn("a");
  const dotted = [gapsOn("i"), gapsOn("j")];
  const dotless = new Map(
    marks.map((mark) => [
      mark,
      (dotted[0].get(mark) | dotted[1].get(mark)) & ~all.get(mark),
    ]),
  );
  return { all: maskRanges(all), dotless: maskRanges(dotless) };
};

// `\char` and `\verb` can name any code point, so these two are computed from
// the font metrics, as `makeOrd` and `lookupSymbol` in buildCommon.ts do.
const hasMetrics = (value, font, mode) => {
  const glyph = symbols[mode][value]?.replace || value;
  try {
    return Boolean(tables.getCharacterMetrics(glyph, font, mode));
  } catch {
    // There is no such font, such as AMS-Bold.
    return false;
  }
};
const styleOf = ({ bold, italic }) =>
  bold && italic ? "BoldItalic" : bold ? "Bold" : italic ? "Italic" : "Regular";
const FAMILY_FONTS = { textsf: "SansSerif", texttt: "Typewriter" };

const drawsCharCode = (code, mode, context) => {
  const text = String.fromCodePoint(code);
  if (text.charCodeAt(0) === 0xd835) {
    if (text.length === 1) return false;
    let font;
    try {
      ({ font } = tables.wideCharacterFont(text));
    } catch {
      // Italic dotless i: KaTeX refuses it under either setting.
      return false;
    }
    if (font) return hasMetrics(text, font, mode);
  }
  const style = styleOf(context);
  if (mode === "text" && context.family) {
    const preferred = `${FAMILY_FONTS[context.family]}-${style}`;
    if (hasMetrics(text, preferred, mode)) return true;
  }
  const base = symbols[mode][text]?.font === "ams" ? "AMS" : "Main";
  return hasMetrics(text, `${base}-${style}`, mode);
};

// A family that has no font in that weight and shape is refused anyway.
const charContexts = (mode) =>
  GLYPH_CONTEXTS.filter(({ family }) => mode === "text" || !family);

const charCodeGaps = (mode) => {
  const result = [];
  const contexts = charContexts(mode);
  for (let code = 0; code <= HIGHEST_CODE_POINT; code += 1) {
    let mask = 0;
    for (const context of contexts) {
      if (!drawsCharCode(code, mode, context)) mask |= 1 << context.bit;
    }
    if (mask === 0) continue;
    const last = result.at(-1);
    if (last !== undefined && last[1] + 1 === code && last[2] === mask) {
      last[1] = code;
    } else result.push([code, code, mask]);
  }
  // Rendering confirms both ends of every range and what is next to them.
  const edges = new Set(
    result
      .flatMap(([first, last]) => [first - 1, first, last, last + 1])
      .filter((code) => code >= 0 && code <= HIGHEST_CODE_POINT),
  );
  for (const code of edges) {
    const call = `\\char"${code.toString(16).toUpperCase()}`;
    for (const context of contexts) {
      // AMS symbols have no bold or italic, which is a different error.
      const drawn = drawsCharCode(code, mode, context);
      if (renders(inContext(mode, context, call)) !== drawn) {
        throw new Error(
          `${mode} ${call}, context ${context.bit}: the metrics say ${drawn}.`,
        );
      }
    }
  }
  return result;
};

const verbGaps = () => {
  const units = new Map();
  const draws = (unit) => {
    if (!units.has(unit)) {
      const character = String.fromCharCode(unit);
      const value =
        { "~": "\\textasciitilde", " ": "\u00a0" }[character] ?? character;
      units.set(unit, hasMetrics(value, "Typewriter-Regular", "text"));
    }
    return units.get(unit);
  };
  const lacking = [];
  for (let code = 0; code <= HIGHEST_CODE_POINT; code += 1) {
    if (
      !String.fromCodePoint(code)
        .split("")
        .every((c) => draws(c.charCodeAt(0)))
    )
      lacking.push(code);
  }
  const result = ranges(lacking);
  for (const code of result.flat()) {
    const character = String.fromCodePoint(code);
    // The lexer ends a line at these.
    if (/[\n\r\u2028\u2029]/.test(character)) continue;
    const source = `\\verb|${character}|`;
    if (renders(source)) throw new Error(`${source} renders.`);
  }
  return result;
};

// What the command draws itself; the glyphs of its arguments are the reader's.
const commandGaps = () =>
  [...commands.values()]
    .filter(({ name }) => !["\\char", "\\verb", "\\tag"].includes(name))
    .map((entry) => {
      const call = callsOf(entry).at(-1);
      const [math, text] = ["math", "text"].map((mode) => {
        if (!entry.facts.modes.includes(mode)) return 0;
        return symbolContexts(mode)
          .filter(({ wrap }) => lacksGlyph(wrap(call)))
          .reduce((mask, { bit }) => mask | (1 << bit), 0);
      });
      return { name: entry.name, math, text };
    })
    .filter(({ math, text }) => math !== 0 || text !== 0)
    .sort((a, b) => byCodePoint(a.name, b.name));

const glyphGaps = {
  commands: commandGaps(),
  characters: { math: characterGaps("math"), text: characterGaps("text") },
  marks: { math: markGaps("math"), text: markGaps("text") },
  charCodes: { math: charCodeGaps("math"), text: charCodeGaps("text") },
  verb: verbGaps(),
};

const relaxedCharacterMacros = characterMacros.map((entry) => ({
  name: entry.name,
  ...defaultCharacterFacts.get(entry.name),
  macro: entry.macro,
}));
const addedCharacters = (mode) => {
  const strict = new Set(characterNames(mode));
  return characterNames(mode, relaxedCharacterMacros).filter(
    (name) => !strict.has(name),
  );
};
// Compares regardless of the order in which the fields were set.
const sorted = (value) =>
  Object.entries(value).sort(([a], [b]) => (a < b ? -1 : 1));
const differs = (a, b) =>
  JSON.stringify(sorted(a)) !== JSON.stringify(sorted(b));
const defaultStrictness = {
  commands: [...commands.values()]
    .filter((entry) =>
      differs(entry.facts, defaultCommandFacts.get(entry.name)),
    )
    .map(({ name }) => ({ name, facts: defaultCommandFacts.get(name) }))
    .sort((a, b) => byCodePoint(a.name, b.name)),
  environments: defaultEnvironments.sort((a, b) => byCodePoint(a.name, b.name)),
  characterMacros: relaxedCharacterMacros.filter((entry, index) =>
    differs(entry, characterMacros[index]),
  ),
  characters: {
    math: addedCharacters("math"),
    text: addedCharacters("text"),
  },
  codePoints: defaultCodePoints,
};

// The characters past ASCII that KaTeX has a meaning for, so that \newcommand
// refuses them and \renewcommand takes them (`MacroExpander.isDefined`).
const definedCharacters = [
  ...new Set(
    [macros, functions, symbols.math, symbols.text]
      .flatMap((table) => Object.keys(table))
      .filter((name) => [...name].length === 1 && name.codePointAt(0) > 0x7f)
      .map((name) => name.codePointAt(0)),
  ),
].sort((a, b) => a - b);

const grammar = {
  katexVersion,
  generatedBy: "scripts/extract-katex-grammar.mjs",
  notes: [
    "Argument types are KaTeX's own: math, text, original (the surrounding mode), primitive (one token), color, size, url, raw, hbox. Optional arguments come first.",
    "Environment placement and the columns/rows flags come from render probes under the strict policy; everything else comes from KaTeX's parser tables.",
    "Macro modes come from probes. Computed macros take their argument count from katex-catalog.json.",
    "Names containing @ are omitted: user input cannot reach them.",
    "facts and the operand, limits, expansion and code point data are render probes under the strict policy. modes in facts is where the command really works; operand is where it can be an unbraced script (math) or accent (text) operand.",
    "expansionCost is how much of KaTeX's maxExpand one use takes with x as each argument. Each further argument token adds argTokenCost and each | adds argBarCost. A macro inside an argument costs argCopies times its own, except where argTokenCost is set: that command walks its argument, and a command with a walkedCost then adds it instead of argTokenCost, once for each walker around it. walkedCost is for math: in text inside a walked argument, no command with an expansionCost or walkedCost is safe.",
    "Macro argument types math and text are probed.",
    "defaultStrictness lists only what differs under KaTeX's default strict setting (warn): whole facts objects for commands and character macros, cell limits, added literal characters and the code point tables that differ. Everything else holds under both settings.",
    'glyphGaps lists what strict "error" refuses because a font lacks a glyph. A mask has one bit for each font context: 0 plain, 1 bold, 2 italic, 3 bold italic, 4 sans serif, 5 bold sans serif, 6 italic sans serif, 7 typewriter, 8 the body of an operator name. commands, characters and marks are probed; charCodes (what \\char names) and verb (what \\verb shows) are computed from the font metrics and confirmed by rendering.',
    "characterMacros are macros named by a literal character, with probed modes; those names are also listed in characters. An empty mode list means the strict policy rejects it.",
  ],
  commands: [...commands.values()].sort((a, b) => byCodePoint(a.name, b.name)),
  environments: environmentTable.sort((a, b) => byCodePoint(a.name, b.name)),
  characterMacros,
  delimiters: [...delimiters].sort(byCodePoint),
  definedCharacters: ranges(definedCharacters),
  characters: {
    math: characterNames("math"),
    text: characterNames("text"),
    functions: nonCommandFunctions,
  },
  codePoints,
  glyphGaps,
  defaultStrictness,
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
