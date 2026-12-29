// Diffs KaTeX's Lexer against the Rust `lex` example, in normal and literal-`%`
// mode, over every catalog example and the strings below. Exits 1 on mismatch.
//
//   node rust/crates/katex-complete/tests/lexer-diff.mjs
//
// Mappings applied before comparing:
// - Comments: KaTeX's lexer drops them itself, so they are skipped.
// - Space and ControlSpace: KaTeX's token text is " " and "\\ ".
// - Unterminated \verb: KaTeX splits it into `\verb` and ordinary tokens, which
//   are consumed up to the end of the Rust token.
// - \verb with an astral delimiter: Rust says Invalid; KaTeX must not render it.
// - Invalid and LoneBackslash: KaTeX's lexer must fail at the same offset.
import { readFileSync } from "node:fs";
import { execFileSync } from "node:child_process";
import { fileURLToPath } from "node:url";
import { createRequire } from "node:module";
import { join } from "node:path";

const root = fileURLToPath(new URL("../../../../", import.meta.url));
const require = createRequire(join(root, "package.json"));
const { build } = require("esbuild");
const katex = require("katex");
const bundle = await build({
  stdin: {
    contents: 'export { default } from "./Lexer";',
    resolveDir: join(root, "node_modules/katex/src"),
    loader: "ts",
  },
  bundle: true,
  format: "esm",
  write: false,
  logLevel: "error",
});
const { default: Lexer } = await import(
  "data:text/javascript;base64," +
    Buffer.from(bundle.outputFiles[0].text).toString("base64")
);
const cargoArgs = [
  "run",
  "--quiet",
  "--manifest-path",
  join(root, "rust/Cargo.toml"),
  "--package",
  "katex-complete",
  "--example",
  "lex",
  "--",
];

const catalog = JSON.parse(
  readFileSync(
    join(root, "packages/katex-language-profile/data/katex-catalog.json"),
    "utf8",
  ),
);
const corpus = catalog.entries.flatMap((e) =>
  (e.examples ?? []).map((x) => x.input),
);

const tricky = [
  "",
  "\\",
  "\\\\",
  "\\ ",
  "\\\t",
  "\\\r",
  "\\\n",
  "\\ \n\n",
  "\\  \t\n  x",
  "\\\n\r\t\n",
  "\\frac \r\n\t{a}{b}",
  "\\a@b1",
  "\\@",
  "\\a\u00a0b",
  "\\\u4e2d",
  "\\\u{1f600}x",
  "\\\u0001",
  "\\\u2028",
  "\\\ue000",
  "\\'\u0301",
  "e\u0301\u036f\u0370",
  "\u{1d465}\u0302",
  " \u0301",
  "\u0301\u0302",
  "{\u0301",
  "}\u0301",
  "^\u0301",
  "_\u0301",
  "&\u0301",
  "#\u0301",
  "%",
  "%\n",
  "x%abc",
  "x%abc\ny",
  "%a\rb\nc",
  "%\u0301",
  "a%\u0301\n",
  "\\%",
  "%%\n%",
  "%\\verb|a\n|",
  "\u007f",
  "\u0085",
  "\ud7ff",
  "\uf900",
  "\uffff",
  "\ufffe",
  "a\u0000b",
  "\u0001",
  "\u000b",
  "\u000c",
  "\u001f",
  "a\u2028b",
  "a\u2029",
  "\ue000",
  "\uf8ff",
  "\u200b",
  "\u3000",
  "\ufeff",
  "~",
  "$x$",
  "\\(x\\)",
  "[a]",
  "a  \r\n\t b",
  "\\verb",
  "\\verb*",
  "\\verb ",
  "\\verb  ",
  "\\verb y ",
  "\\verb|",
  "\\verb|a",
  "\\verb|a|",
  "\\verb|a|b|",
  "\\verb*|a|",
  "\\verb*ab a",
  "\\verb**a*",
  "\\verb*a",
  "\\verb* x ",
  "\\verbatim",
  "\\verbx|a|",
  "\\ver",
  "\\verb@",
  "\\verb@ab",
  "\\verb@ab@",
  "\\verb11",
  "\\verb\nab\n",
  "\\verb*\nab\n",
  "\\verb|a\nb|",
  "\\verb|a\rb|",
  "\\verb|a\u2028b|",
  "\\verb|a\u2029b|",
  "\\verb|\u{1f600}|",
  "\\verb*|\u{1f600}|x",
  "\\verb\u00e9x\u00e9",
  "\\verb|a{%\\b|x",
  "\\verb|a|\u0301",
  "\\verb|\u0001\ue000|",
  "\\verb\u0001a\u0001",
  "\\verb\u{1f600}a\u{1f600}",
  "\\verb*\u{1f600}a\u{1f600}",
  "\\verb*\u{1f600}",
  "\\verb\u{1f600}x",
  "\\verb%a%",
  "\\verb{a{",
  "\\verb\\a\\",
  "\\verb\u2028a\u2028",
  "x\\",
  "x^\\",
  "\\frac{1}{2}",
  "\\begin{aligned} a &= b \\\\ c &= d \\end{aligned}",
  "\\left( x \\right.",
  "\\color{#ff0000}{x}",
  "\\url{a%b}",
  "\\href{http://x.y/%20}{z}",
  "\\def\\a#1{#1}",
  "x'''^2_3",
  "\u2211_{i}\u00b2",
  "\\text{\u4e2d\u00e9}",
  "\\char`\\a",
  '\\char"41',
  "\\\\[1em]",
  "a\\\\*[2pt]b",
  "\\sqrt[3]{x}",
];
// More hand-written cases, by area.
tricky.push(
  // Control words and their swallowed space.
  "\\a",
  "\\A",
  "\\@@@",
  "\\alpha1",
  "\\alpha_1",
  "\\alpha*",
  "\\alpha\n\n\nx",
  "\\alpha\t\t",
  "\\alpha %c\nx",
  "\\alpha\\beta \\gamma",
  "\\alphaé",
  "\\alphá",
  "\\a-b",
  "\\a1b",
  "\\operatorname*{lim}",
  "\\begin {matrix}",
  "\\end\n{matrix}",
  "\\relax\r\n",
  "\\a\u000bx",
  "\\a\u2028x",
  // Control symbols and control space.
  "\\!\\;\\:\\>",
  "\\[x\\]",
  "\\$\\&\\#\\_",
  '\\^\\~\\"',
  "\\` \\' \\=",
  "\\|x\\|",
  "\\\\\\",
  "\\\\\\\\ x",
  "\\ x",
  "\\ \\ \\ ",
  "\\\r\nx",
  "\\ \r\n x",
  "\\\t\t\n\t\tx",
  "\\ %c\nx",
  "\\é",
  "\\￿",
  "\\\u007f",
  "\\\u00a0x",
  "\\\u000b",
  "\\\u0000",
  // Characters, marks and specials.
  "éàñ",
  "ééé",
  "x̂⃗",
  "αβγ",
  "≤≠→",
  "a𝑥b",
  "😀̀",
  "{}{}",
  "}}}{{{",
  "^^__&&##",
  "##1",
  "#1#2",
  "x^{y_{z}}",
  "a&b\\\\c&d",
  "<>|/@!?;:",
  "`'\".,",
  "0123456789",
  "-+*=()",
  "x\u0000",
  "\u0000\u0301",
  "\u2028\u0301",
  "\ue000\u0301",
  "􏰀",
  "‪‮",
  " x",
  " x",
  "\f\f",
  "a\u001bb",
  // Comments.
  "%%%",
  "% \\alpha {",
  "a % b % c\nd",
  "{%}\n}",
  "x^%\n2",
  "\\frac%\n{1}%\n{2}",
  "%é😀\nx",
  "%\u0000\ue000\nx",
  "100\\% sure",
  "\\\\%x",
  // \verb.
  "\\verb|x y|z",
  "\\verb!a!b",
  "\\verb+\\+{",
  "\\verb{}{",
  "\\verb}}x",
  "\\verb^_^",
  "\\verb&&",
  "\\verb##",
  "\\verb..x.",
  "\\verb-%-",
  "\\verb*|%|",
  "\\verb* * *",
  "\\verb***",
  "\\verb*\taa\tx",
  "\\verb\ta\tx",
  "\\verb\ra\rb",
  "\\verb**",
  "\\verbA|",
  "\\verb*A",
  "\\verb1a b1c",
  "\\url{\\verb}",
  "\\def\\a{\\verb|}x",
  "\\text{\\verb|a|}b",
  "x^\\verb|a|",
  "\\verb|a|\\verb|b|",
  "\\verb|a|\\verb|b",
  "\\verb|é😀|x",
  "\\ verb|a|",
  // Whole formulas.
  "\\int_0^\\infty e^{-x^2}\\,dx = \\frac{\\sqrt\\pi}{2}",
  "\\begin{pmatrix}1&0\\\\0&1\\end{pmatrix}",
  "\\begin{CD}A @>a>> B\\end{CD}",
  "\\def\\x#1.{#1}\\x ab.",
  "\\newcommand{\\R}{\\mathbb{R}}\\R^n",
  "\\hspace{1em}\\rule[-1pt]{2em}{1ex}",
  "\\htmlClass{a}{b}",
  "\\includegraphics[height=1em]{a.png}",
  "\\textcolor{red}{a \\; b}",
  "\\ce{H2O}",
);
const handWritten = new Set(tricky).size;

// Combinations of hard pieces, on top of the hand-written ones.
const left = [
  "\\verb",
  "\\verb*",
  "\\verb|",
  "\\",
  "%",
  "a",
  "{",
  "^",
  "\\alpha ",
  "\\frac\n",
];
const right = ["", "|", "|x", " ", "\n", "\u0301", "\u{1f600}", "*"];
for (const l of left) for (const r of right) tricky.push(l + r + "z");

const hex = (s) => Buffer.from(s, "utf8").toString("hex");
const stats = {
  strings: 0,
  tokens: 0,
  comments: 0,
  openVerb: 0,
  invalid: 0,
  astralVerb: 0,
};
const failures = [];

function compare(source, rust, literal) {
  const lexer = new Lexer(source, { reportNonstrict() {} });
  if (literal) lexer.setCatcode("%", 12);
  const next = () => {
    try {
      const t = lexer.lex();
      return { text: t.text, start: t.loc.start, end: t.loc.end };
    } catch (error) {
      return { error: true, start: error.position, message: error.message };
    }
  };
  // Byte offset -> UTF-16 offset.
  const bytes = Buffer.from(source, "utf8");
  const u16 = (b) => bytes.subarray(0, b).toString("utf8").length;
  let k = next();
  for (const [kind, s, e, text] of rust) {
    const start = u16(s);
    const end = u16(e);
    stats.tokens++;
    // KaTeX's lexer drops comments itself.
    if (kind === "Comment" || kind === "OpenComment") {
      stats.comments++;
      continue;
    }
    if (kind === "OpenVerb") {
      // Merge: KaTeX splits an unterminated \verb into `\verb` (or `\verb@..`)
      // and ordinary tokens, up to the end of the line.
      stats.openVerb++;
      if (k.error || !/^\\verb(?![a-zA-Z])/.test(k.text) || k.start !== start)
        return `open verb does not start at KaTeX's \\verb: ${JSON.stringify(k)}`;
      while (!k.error && k.text !== "EOF" && k.start < end) k = next();
      if (k.error && k.start < end) return null; // KaTeX stops inside the merged range.
      continue;
    }
    if (kind === "Invalid" && /^\\verb/.test(text)) {
      // Astral delimiter: KaTeX must fail at or right after this token.
      stats.astralVerb++;
      // KaTeX may lex it (as `\verb` and characters) but must not render it.
      try {
        katex.renderToString(source, {
          throwOnError: true,
          strict: "error",
          trust: false,
        });
      } catch {
        return null;
      }
      return "KaTeX renders an astral \\verb delimiter";
    }
    if (kind === "Invalid" || kind === "LoneBackslash") {
      stats.invalid++;
      return k.error && k.start === start
        ? null
        : `Rust ${kind} at ${start}, KaTeX ${JSON.stringify(k)}`;
    }
    const expected =
      kind === "Space" ? " " : kind === "ControlSpace" ? "\\ " : text;
    if (k.error || k.text !== expected || k.start !== start || k.end !== end)
      return `Rust ${kind} ${JSON.stringify(expected)} ${start}-${end}, KaTeX ${JSON.stringify(k)}`;
    k = next();
  }
  if (k.error || k.text !== "EOF")
    return `trailing KaTeX token ${JSON.stringify(k)}`;
  return null;
}

for (const literal of [false, true]) {
  const all = [...corpus, ...tricky];
  const flags = literal ? ["--percent-literal"] : [];
  const output = execFileSync("cargo", [...cargoArgs, ...flags], {
    input: all.map(hex).join("\n") + "\n",
    maxBuffer: 1 << 28,
  })
    .toString("utf8")
    .split("\n");
  all.forEach((source, i) => {
    stats.strings++;
    const failure = compare(source, JSON.parse(output[i]), literal);
    if (failure) failures.push({ source, literal, failure });
  });
}
console.log({
  corpus: corpus.length,
  handWritten,
  tricky: tricky.length,
  ...stats,
  failures: failures.length,
});
for (const f of failures.slice(0, 30)) console.log(JSON.stringify(f));
process.exit(failures.length ? 1 : 0);
