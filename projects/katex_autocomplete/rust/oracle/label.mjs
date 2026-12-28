// Labels one source with what the real KaTeX does: does it render, and if not,
// where it points and which message class it is. KaTeX's message text quotes
// the input, so it is never stored or returned.
import { fileURLToPath } from "node:url";

import { build } from "esbuild";
import katex from "katex";

// KaTeX writes input text to the console (\message, \show, missing character
// metrics, "warn" reports). The oracle scripts report on process.stdout only.
for (const method of ["log", "info", "warn", "error", "debug", "trace"]) {
  console[method] = () => {};
}

/** The KaTeX `strict` option behind each setting of the row format. */
export const STRICT = { warn: "warn", error: "error" };

// KaTeX's Lexer is not exported by the package, so bundle it from its source.
async function loadLexer() {
  const bundle = await build({
    stdin: {
      contents: 'export { default as Lexer } from "./Lexer";',
      resolveDir: fileURLToPath(
        new URL("../../node_modules/katex/src/", import.meta.url),
      ),
      loader: "ts",
    },
    bundle: true,
    platform: "node",
    format: "esm",
    write: false,
    logLevel: "warning",
  });
  const code = Buffer.from(bundle.outputFiles[0].text).toString("base64");
  return (await import(`data:text/javascript;base64,${code}`)).Lexer;
}

const Lexer = await loadLexer();

// The commands whose first braced argument is a "url" or a "raw" argument, both
// of which KaTeX reads with `%` as an ordinary character. The optional argument
// of `\includegraphics` is raw too.
const RAW_COMMANDS = new Set([
  "\\url",
  "\\href",
  "\\includegraphics",
  "\\htmlClass",
  "\\htmlId",
  "\\htmlStyle",
  "\\htmlData",
]);

/**
 * KaTeX's tokens of `source`, without whitespace and comments, as
 * `{ text, start, end }` in UTF-16 units. A control word's span holds its
 * trailing whitespace. Lexing stops at a character KaTeX cannot lex.
 *
 * `%` is a comment, except in a url or raw argument for whose `{` or `[`
 * `isRawUrl(offset)` holds.
 */
export function tokenize(source, isRawUrl = () => false) {
  const lexer = new Lexer(source, { reportNonstrict() {} });
  const tokens = [];
  // A raw command waits for its `{`; `rawDepth` counts braces inside it.
  // `\includegraphics` may have a `[...]` first, read raw too.
  let waiting = null;
  let rawDepth = 0;
  let inOptional = false;
  try {
    for (let token = lexer.lex(); token.text !== "EOF"; token = lexer.lex()) {
      if (token.text !== " ") {
        const { start, end } = token.loc;
        tokens.push({ text: token.text, start, end });
      }
      if (rawDepth > 0) {
        rawDepth += { "{": 1, "}": -1 }[token.text] ?? 0;
        if (rawDepth === 0) lexer.setCatcode("%", 14);
      } else if (inOptional) {
        if (token.text === "]") {
          inOptional = false;
          lexer.setCatcode("%", 14);
        }
      } else if (RAW_COMMANDS.has(token.text)) {
        waiting = token.text;
      } else if (waiting === "\\includegraphics" && token.text === "[") {
        if (isRawUrl(token.loc.start)) {
          inOptional = true;
          lexer.setCatcode("%", 13);
        }
      } else if (waiting !== null && token.text === "{") {
        waiting = null;
        if (isRawUrl(token.loc.start)) {
          rawDepth = 1;
          lexer.setCatcode("%", 13);
        }
      }
    }
  } catch (error) {
    // The bundle has its own ParseError class.
    if (error.name !== "ParseError") {
      throw error;
    }
  }
  return tokens;
}

// The closed table of KaTeX 0.19.1 messages, by `rawMessage`. The first match
// wins. An id never holds input text.
const CLASSES = [
  ...[
    "commentAtEnd",
    "htmlExtension",
    "mathVsSout",
    "mathVsTextAccents",
    "mathVsTextUnits",
    "newLineInDisplayMode",
    "symbolNotInFont",
    "textEnv",
    "unicodeTextInMathMode",
    "unknownSymbol",
  ].map((code) => [
    `strict-${code.replace(/[A-Z]/g, (c) => `-${c.toLowerCase()}`)}`,
    new RegExp(`^LaTeX-incompatible input[^]*\\[${code}\\]$`),
  ]),
  ["unexpected-character", /^Unexpected character: /],
  ["extra-brace", /^Extra }/],
  ["end-in-argument", /^Unexpected end of input in a macro argument/],
  ["delimiter-count", /^The length of delimiters /],
  ["macro-mismatch", /^Use of the macro doesn't match/],
  ["too-many-expansions", /^Too many expansions/],
  ["undefined-command", /^Undefined control sequence: /],
  ["macro-placeholder", /^Incomplete placeholder /],
  [
    "argument-number",
    /^(Not a valid argument number|Invalid argument number |Argument number )/,
  ],
  ["char-argument", /^\\char` missing argument/],
  ["char-digit", /^Invalid base-/],
  ["newcommand-name", /^\\newcommand's first argument /],
  ["newcommand-exists", /^\\newcommand\{[^]*attempting to redefine/],
  ["renewcommand-missing", /^\\renewcommand\{[^]*does not yet exist/],
  ["argument-count", /^Invalid number of arguments: /],
  ["multiple-tag", /^Multiple \\tag/],
  ["namespace", /^Unbalanced namespace destruction/],
  ["expected-end-of-input", /^Expected 'EOF', got /],
  ["expected-brace", /^Expected '}', got /],
  ["expected-bracket", /^Expected ']', got /],
  ["expected-right", /^Expected '\\right', got /],
  ["expected-end", /^Expected '\\end', got /],
  ["expected-token", /^Expected '[^']*', got /],
  ["infix", /^only one infix operator per group/],
  ["expected-script-group", /^Expected group after /],
  ["limits", /^Limit controls must follow /],
  ["double-superscript", /^Double superscript/],
  ["double-subscript", /^Double subscript/],
  ["function-no-arguments", /^Got function '[^]*' with no arguments/],
  ["function-in-text", /^Can't use function '[^]*' in text mode/],
  ["function-in-math", /^Can't use function '[^]*' in math mode/],
  ["no-handler", /^No function handler for /],
  ["null-argument", /^Null argument/],
  ["primitive-optional", /^A primitive argument cannot be optional/],
  ["expected-group", /^Expected group as /],
  ["unknown-group", /^Unknown group type as /],
  ["invalid-color", /^Invalid color: /],
  ["invalid-size", /^Invalid size: /],
  ["invalid-unit", /^Invalid unit: /],
  ["invalid-key", /^Invalid key: /],
  ["verb-assertion", /^\\verb assertion failed/],
  ["unknown-accent", /^Unknown accent /],
  ["unsupported-accent", /^Accent [^]* unsupported in /],
  ["tag-inline", /^\\tag works only in display/],
  ["display-only", /can be used only in display mode\.$/],
  ["arraystretch", /^Invalid \\arraystretch: /],
  ["too-many-tabs", /^Too many tab characters: /],
  ["expected-cell-end", /^Expected & or /],
  ["separator-type", /^Invalid separator type: /],
  ["too-many-columns", /^Too many math in a row: /],
  ["column-alignment", /^(Unknown column alignment: |Expected l or c or r)/],
  ["subarray-columns", /^\{subarray\} can contain only one column/],
  ["array-only", /valid only within array environment$/],
  ["cd-row-end", /^Expected \\\\ or \\cr or \\end/],
  ["cd-arrow", /^(Missing a [^]* CD arrow|Expected one of "<>AV=\|\.")/],
  ["char-code", /^\\@char (has non-numeric|with invalid)/],
  ["expected-control-sequence", /^Expected a control sequence/],
  ["macro-prefix", /^Invalid token after macro prefix/],
  ["expected-definition", /^Expected a macro definition/],
  ["invalid-delimiter", /^(Illegal|Invalid) delimiter/],
  ["middle-without-left", /^\\middle without preceding \\left/],
  [
    "environment-name",
    /^(Invalid environment name|Environment name should contain)/,
  ],
  ["column-count", /^Number of columns should be a positive integer/],
  ["unknown-environment", /^No such environment: /],
  ["environment-mismatch", /^Mismatch: \\begin/],
  ["html-data", /^\\htmlData key\/value /],
  ["mismatched-math", /^Mismatched /],
  ["unknown-space", /^Unknown type of space /],
  ["verb-end-of-line", /^\\verb ended by end of line/],
  ["unsupported-character", /^Unsupported character: /],
  ["invalid-attribute", /^Invalid attribute name /],
  ["unknown-node", /^Got group of unknown type: /],
  ["invalid-literal", /^Invalid [a-z]+: /],
];

/** The class id of a `ParseError.rawMessage`. */
export function classify(rawMessage) {
  return (
    CLASSES.find(([, pattern]) => pattern.test(rawMessage))?.[0] ?? "other"
  );
}

/** Renders once, with fresh options. Returns what was thrown, or null. */
function render(source, display, setting, macros) {
  try {
    katex.renderToString(source, {
      displayMode: display,
      throwOnError: true,
      trust: false,
      strict: STRICT[setting],
      // KaTeX writes \gdef into this object.
      macros: { ...macros },
    });
    return null;
  } catch (error) {
    return { error };
  }
}

/** The message `ParseError.ts` builds for a position inside `source`. */
function rebuiltMessage(source, { rawMessage, position, length }) {
  const end = position + length;
  const underlined = source.slice(position, end).replace(/[^]/g, "$&\u0332");
  const left =
    position > 15
      ? `…${source.slice(position - 15, position)}`
      : source.slice(0, position);
  const right =
    end + 15 < source.length
      ? `${source.slice(end, end + 15)}…`
      : source.slice(end);
  const where =
    position === source.length
      ? " at end of input: "
      : ` at position ${position + 1}: `;
  return `KaTeX parse error: ${rawMessage}${where}${left}${underlined}${right}`;
}

const END_IN_ARGUMENT = "Unexpected end of input in a macro argument";
const PROBE = "\\katexoracleprobe ";

/**
 * Whether KaTeX reads the url or raw argument that opens at `offset` directly.
 * Inside an argument it scanned before parsing, `%` is still a comment. Only a
 * raw read ends the argument at this `}` or `]` and goes on to the undefined
 * command.
 */
function rawUrlTest(source, display, setting, macros) {
  return (offset) => {
    // After a `[`, `\includegraphics` still needs its url, and its handler
    // would raise the "error" report before KaTeX reads the probe.
    const optional = source[offset] === "[";
    const close = optional ? "%]{u}" : "%}";
    const probed = `${source.slice(0, offset + 1)}${close}${PROBE}`;
    const strict = optional ? "warn" : setting;
    const thrown = render(probed, display, strict, macros)?.error;
    return thrown?.rawMessage === `Undefined control sequence: ${PROBE.trim()}`;
  };
}

/**
 * The `{` and `[` tokens without a partner. `open` holds those still open at
 * the end. `left` holds each `[` that a `}` left behind: a macro such as
 * `\substack` can still be reading it. Both are in source order.
 */
function unmatchedOpeners(tokens) {
  // One level per open brace; each holds that brace and its open brackets.
  const levels = [{ brace: null, brackets: [] }];
  const left = [];
  for (const token of tokens) {
    const level = levels.at(-1);
    if (token.text === "{") {
      levels.push({ brace: token.start, brackets: [] });
    } else if (token.text === "}" && levels.length > 1) {
      left.push(...levels.pop().brackets);
    } else if (token.text === "[") {
      level.brackets.push(token.start);
    } else if (token.text === "]") {
      level.brackets = [];
    }
  }
  const open = levels
    .flatMap(({ brace, brackets }) => [brace, ...brackets])
    .filter((offset) => offset !== null);
  const inOrder = (offsets) => offsets.sort((a, b) => a - b);
  return { open: inOrder(open), left: inOrder(left) };
}

/**
 * The offset of the `{` or `[` of the argument KaTeX was still reading at the
 * end, or null. KaTeX reads such an argument before it parses it, so an
 * undefined command inside does not change the end error.
 */
function scannedArgument(source, display, setting, macros, rawMessage) {
  /** Whether `text` after the opener at `offset` leaves the end error. */
  const keepsError = (offset, text) => {
    const probed =
      source.slice(0, offset + 1) + text + source.slice(offset + 1);
    const thrown = render(probed, display, setting, macros)?.error;
    return (
      thrown instanceof katex.ParseError &&
      thrown.rawMessage === rawMessage &&
      thrown.position === probed.length
    );
  };
  const { open, left } = unmatchedOpeners(
    tokenize(source, rawUrlTest(source, display, setting, macros)),
  );
  return (
    open.find((offset) => keepsError(offset, PROBE)) ??
    // A `[` in raw text also ignores the probe, but a `]` there ends nothing.
    left.find(
      (offset) => keepsError(offset, PROBE) && !keepsError(offset, "]"),
    ) ??
    null
  );
}

const DEF = new Set(["\\def", "\\gdef", "\\edef", "\\xdef"]);
const NEWCOMMAND = new Set([
  "\\newcommand",
  "\\renewcommand",
  "\\providecommand",
]);

/** The index of the `}` that closes the `{` at `open`, or -1. */
function closingBrace(tokens, open) {
  let depth = 0;
  for (let i = open; i < tokens.length; i += 1) {
    if (tokens[i].text === "{") {
      depth += 1;
    } else if (tokens[i].text === "}") {
      depth -= 1;
      if (depth === 0) {
        return i;
      }
    }
  }
  return -1;
}

/**
 * The offset of the closing brace of the innermost definition body that holds
 * `position`, or null.
 */
function definitionEnd(source, position, isRawUrl) {
  const tokens = tokenize(source, isRawUrl);
  let found = null;
  for (const [index, { text }] of tokens.entries()) {
    let open = -1;
    if (DEF.has(text)) {
      // Skip the name; the parameter text holds no braces.
      open = tokens.findIndex((t, i) => i > index + 1 && t.text === "{");
    } else if (NEWCOMMAND.has(text)) {
      let i = index + 1;
      i = tokens[i]?.text === "{" ? closingBrace(tokens, i) + 1 : i + 1;
      while (i > 0 && tokens[i]?.text === "[") {
        i = tokens.findIndex((t, j) => j > i && t.text === "]") + 1;
      }
      open = i > 0 && tokens[i]?.text === "{" ? i : -1;
    }
    if (open < 0) {
      continue;
    }
    const close = closingBrace(tokens, open);
    if (
      close >= 0 &&
      position > tokens[open].start &&
      position < tokens[close].start &&
      (found === null || tokens[close].start < found)
    ) {
      found = tokens[close].start;
    }
  }
  return found;
}

/**
 * What KaTeX does with `source` under one setting ("warn" or "error"):
 * `["ok"]` or `[position_kind, position, length, class, extra?]`.
 */
export function label(source, display, setting, macros = {}) {
  const thrown = render(source, display, setting, macros);
  if (thrown === null) {
    return ["ok"];
  }
  const { error } = thrown;
  if (!(error instanceof katex.ParseError)) {
    return ["crash", null, null, "crash"];
  }
  const id = classify(error.rawMessage);
  const { position, length } = error;
  if (position === undefined) {
    return ["none", null, null, id];
  }
  if (error.message !== rebuiltMessage(source, error)) {
    return ["foreign", null, null, id];
  }
  const kind = position === source.length ? "eof" : "token";
  const record = [kind, position, length, id];
  if (error.rawMessage.startsWith(END_IN_ARGUMENT)) {
    const scan = scannedArgument(
      source,
      display,
      setting,
      macros,
      error.rawMessage,
    );
    if (scan !== null) {
      record.push({ scan });
    }
  } else if (kind === "token") {
    const end = definitionEnd(
      source,
      position,
      rawUrlTest(source, display, setting, macros),
    );
    if (end !== null) {
      record.push({ def_end: end });
    }
  }
  return record;
}
