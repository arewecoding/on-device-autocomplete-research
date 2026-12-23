// Composed formulas and token-level mutations of the check corpus. Everything
// here is deterministic: each random choice comes from a generator seeded with
// what it decides about.
import { createHash } from "node:crypto";

import { label, tokenize } from "./label.mjs";

const SEED = 1;

const hash = (...parts) =>
  createHash("sha256")
    .update(JSON.stringify([SEED, ...parts]))
    .digest();

/** A seeded generator of numbers in [0, 1) (mulberry32). */
function random(...parts) {
  let state = hash(...parts).readUInt32LE(0);
  return () => {
    state = (state + 0x6d2b79f5) >>> 0;
    let t = state;
    t = Math.imul(t ^ (t >>> 15), t | 1);
    t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
    return ((t ^ (t >>> 14)) >>> 0) / 2 ** 32;
  };
}

const pick = (rng, list) => list[Math.floor(rng() * list.length)];

/**
 * `count` items chosen by the hash of their key, so that adding an item moves
 * as few choices as possible. The result keeps the input order.
 */
export function sample(items, count, key) {
  const chosen = new Set(
    items
      .map((item) => [hash("sample", key(item)).toString("hex"), item])
      .sort(([a], [b]) => a.localeCompare(b))
      .slice(0, count)
      .map(([, item]) => item),
  );
  return items.filter((item) => chosen.has(item));
}

// Composed formulas.

const FONTS = ["\\mathbf", "\\mathrm", "\\mathcal", "\\mathsf", "\\boldsymbol"];

// Ten wrappers. `c` is undefined when only two formulas were picked.
const WRAPPERS = [
  (a, b, c) => `\\frac{${a}}{${b}}${c === undefined ? "" : ` + ${c}`}`,
  (a, b, c) =>
    `\\left( ${a} , ${b} \\right)${c === undefined ? "" : ` = ${c}`}`,
  (a, b, c) =>
    `\\begin{aligned} ${a} &= ${b}${c === undefined ? "" : ` \\\\ &= ${c}`} \\end{aligned}`,
  (a, b, c) => `\\sqrt{${a} + ${b}}${c === undefined ? "" : ` \\sqrt{${c}}`}`,
  (a, b, c) => `\\text{if $${a}$ and $${b}$}${c === undefined ? "" : ` ${c}`}`,
  (a, b, c) => `{${a} \\over ${b}}${c === undefined ? "" : ` ${c}`}`,
  (a, b, c) =>
    `\\begin{pmatrix} ${a} & ${b}${c === undefined ? "" : ` \\\\ ${c} & 0`} \\end{pmatrix}`,
  (a, b, c) => `\\sum_{${a}}^{${b}} ${c ?? "x"}`,
  (a, b, c, font) =>
    `${font}{${a}} ${font}{${b}}${c === undefined ? "" : ` ${c}`}`,
  (a, b, c) => `{${a}}^{${b}}${c === undefined ? "" : `_{${c}}`}`,
];

// Picks with these go to a stratum of their own (design 4.1).
const DEFINITIONS = new Set([
  "\\def",
  "\\gdef",
  "\\edef",
  "\\xdef",
  "\\newcommand",
  "\\renewcommand",
  "\\providecommand",
  "\\let",
  "\\futurelet",
  "\\expandafter",
  "\\noexpand",
  "\\TextOrMath",
]);

/**
 * `count` distinct composed formulas that KaTeX renders under "warn", and up
 * to `definitionCount` more whose picks define or expand macros.
 */
export function composeFormulas(sources, count, definitionCount) {
  const tricky = new Set(
    sources.filter((source) =>
      tokenize(source).some((token) => DEFINITIONS.has(token.text)),
    ),
  );
  const composed = [];
  const definitions = [];
  const seen = new Set();
  for (let i = 0; composed.length < count; i += 1) {
    if (i > count * 100) {
      throw new Error("too few composed formulas render");
    }
    const rng = random("composed", i);
    const parts = new Set();
    const size = rng() < 0.5 ? 2 : 3;
    while (parts.size < size) {
      parts.add(pick(rng, sources));
    }
    const [a, b, c] = parts;
    const source = pick(rng, WRAPPERS)(a, b, c, pick(rng, FONTS));
    const display = rng() < 0.5;
    const key = JSON.stringify([source, display]);
    const isTricky = [...parts].some((part) => tricky.has(part));
    if (
      seen.has(key) ||
      (isTricky && definitions.length >= definitionCount) ||
      label(source, display, "warn")[0] !== "ok"
    ) {
      continue;
    }
    seen.add(key);
    (isTricky ? definitions : composed).push({ source, display });
  }
  return { composed, definitions };
}

// Mutations.

// What `insert` and `replace` put in.
const PIECES = [
  ...["x", "1", "+", "(", ")", "[", "]", "|", ".", ",", "=", "é", "α"],
  ...["{", "}", "^", "_", "'", "&", "$", "#", "%", "~", "\\\\", "\\{", "\\ "],
  ...["\\frac", "\\sqrt", "\\left", "\\right", "\\middle", "\\alpha", "\\sum"],
  ...["\\limits", "\\text", "\\mathrm", "\\hat", "\\over", "\\kern", "\\color"],
  ...[
    "\\begin",
    "\\end",
    "\\def",
    "\\verb",
    "\\tag",
    "\\pmod",
    "\\operatorname",
  ],
  ...[
    "1em",
    "{}",
    "\\begin{matrix}",
    "\\end{matrix}",
    "\\qquad",
    "\\notacommand",
  ],
];

const ENVIRONMENTS = [
  "matrix",
  "pmatrix",
  "bmatrix",
  "cases",
  "aligned",
  "align",
  "gathered",
  "array",
  "split",
  "CD",
  "equation",
  "foo",
];

const LEFT_RIGHT = ["\\left", "\\right", "\\middle"];
const LETTERS = "abcdefghijklmnopqrstuvwxyz";

/** Replaces `start..end`, without gluing a control word to a letter. */
function splice(source, start, end, text) {
  const left = source.slice(0, start);
  const right = source.slice(end);
  const glued = (a, b) => /\\[a-zA-Z@]+$/.test(a) && /^[a-zA-Z@]/.test(b);
  let middle = text;
  if (middle === "") {
    return glued(left, right) ? `${left} ${right}` : left + right;
  }
  if (glued(left, middle)) {
    middle = ` ${middle}`;
  }
  if (glued(middle, right)) {
    middle = `${middle} `;
  }
  return left + middle + right;
}

/** A random offset between two tokens, or at either end. */
const boundary = (rng, { source, tokens }) =>
  pick(rng, [...tokens.map((token) => token.start), source.length]);

const insertAt = (source, offset, text) => splice(source, offset, offset, text);

const remove = ({ source }, token) =>
  splice(source, token.start, token.end, "");

const replaceToken = ({ source }, token, text) =>
  splice(source, token.start, token.end, text);

const tokensWith = ({ tokens }, ...texts) =>
  tokens.filter((token) => texts.includes(token.text));

/** The index of the token after the argument that starts at `index`. */
function afterArgument(tokens, index) {
  let depth = 0;
  for (let i = index; i < tokens.length; i += 1) {
    depth += tokens[i].text === "{" ? 1 : tokens[i].text === "}" ? -1 : 0;
    if (depth <= 0) {
      return i + 1;
    }
  }
  return tokens.length;
}

// Each kind returns the new source, or null if it does not apply.
const KINDS = {
  delete: (rng, f) => f.tokens.length && remove(f, pick(rng, f.tokens)),
  duplicate: (rng, f) => {
    if (!f.tokens.length) return null;
    const { start, end } = pick(rng, f.tokens);
    return insertAt(f.source, end, f.source.slice(start, end));
  },
  insert: (rng, f) => insertAt(f.source, boundary(rng, f), pick(rng, PIECES)),
  replace: (rng, f) =>
    f.tokens.length && replaceToken(f, pick(rng, f.tokens), pick(rng, PIECES)),
  swap: (rng, { source, tokens }) => {
    if (tokens.length < 2) return null;
    const i = Math.floor(rng() * (tokens.length - 1));
    const [a, b] = [tokens[i], tokens[i + 1]];
    const first = source.slice(a.start, a.end);
    const second = source.slice(b.start, b.end);
    const between = source.slice(a.end, b.start);
    return splice(
      source,
      a.start,
      b.end,
      splice(second + between, second.length + between.length, Infinity, first),
    );
  },
  truncate: (rng, { source, tokens }) =>
    tokens.length > 1 && source.slice(0, pick(rng, tokens.slice(1)).start),
  "delete-open-brace": (rng, f) => {
    const braces = tokensWith(f, "{");
    return braces.length && remove(f, pick(rng, braces));
  },
  "delete-close-brace": (rng, f) => {
    const braces = tokensWith(f, "}");
    return braces.length && remove(f, pick(rng, braces));
  },
  "stray-close-brace": (rng, f) => insertAt(f.source, boundary(rng, f), "}"),
  "left-right": (rng, f) => {
    const found = tokensWith(f, ...LEFT_RIGHT);
    if (!found.length) return null;
    const token = pick(rng, found);
    const delimiter = f.tokens[f.tokens.indexOf(token) + 1];
    switch (Math.floor(rng() * 5)) {
      case 0:
        return remove(f, token);
      case 1:
        return delimiter && remove(f, delimiter);
      case 2:
        return delimiter && replaceToken(f, delimiter, pick(rng, ["x", "{"]));
      case 3:
        return replaceToken(
          f,
          token,
          pick(
            rng,
            LEFT_RIGHT.filter((name) => name !== token.text),
          ),
        );
      default:
        return insertAt(
          f.source,
          boundary(rng, f),
          pick(rng, ["\\left(", "\\right)", "\\middle|"]),
        );
    }
  },
  "amp-newline": (rng, f) =>
    insertAt(f.source, boundary(rng, f), pick(rng, ["&", "\\\\"])),
  "double-script": (rng, f) => {
    const scripts = tokensWith(f, "^", "_", "'");
    if (!scripts.length) return null;
    const script = pick(rng, scripts);
    const index = f.tokens.indexOf(script);
    const after =
      script.text === "'" ? index + 1 : afterArgument(f.tokens, index + 1);
    const offset = f.tokens[after]?.start ?? f.source.length;
    const again = script.text === "_" ? "_2" : pick(rng, ["^2", "'"]);
    return insertAt(f.source, offset, again);
  },
  hline: (rng, f) =>
    // Half a round: it is mostly invalid.
    rng() < 0.5 ? insertAt(f.source, boundary(rng, f), "\\hline") : null,
  "env-name": (rng, f) => {
    const names = [];
    for (const [i, token] of f.tokens.entries()) {
      if (
        (token.text === "\\begin" || token.text === "\\end") &&
        f.tokens[i + 1]?.text === "{"
      ) {
        const after = afterArgument(f.tokens, i + 1);
        const start = f.tokens[i + 1].end;
        const end = f.tokens[after - 1].start;
        if (end >= start) names.push({ start, end });
      }
    }
    if (!names.length) return null;
    const { start, end } = pick(rng, names);
    const name = f.source.slice(start, end);
    const other = pick(
      rng,
      [...ENVIRONMENTS, `${name}*`, name.slice(1)].filter((n) => n !== name),
    );
    return splice(f.source, start, end, other);
  },
  misspell: (rng, f) => {
    const words = f.tokens.filter((t) => /^\\[a-zA-Z]+$/.test(t.text));
    if (!words.length) return null;
    const { text, start } = pick(rng, words);
    const at = 1 + Math.floor(rng() * (text.length - 1));
    const edit = Math.floor(rng() * 3);
    const letter = pick(rng, [...LETTERS]);
    const word =
      text.slice(0, at) +
      (edit === 0 ? "" : letter) +
      text.slice(edit === 1 ? at : at + 1);
    return word === "\\"
      ? null
      : splice(f.source, start, start + text.length, word);
  },
  "flip-mode": (_rng, f) => f.source,
};

const ROUNDS = { "left-right": 3, "env-name": 3, "double-script": 3 };

/**
 * The single-edit mutants of `formulas` as `{ source, display, kind }`,
 * without repeats and without the formulas themselves.
 */
export function mutate(formulas) {
  const seen = new Set(
    formulas.map((f) => JSON.stringify([f.source, f.display])),
  );
  const mutants = [];
  for (const { source, display } of formulas) {
    const formula = { source, tokens: tokenize(source) };
    for (const [kind, apply] of Object.entries(KINDS)) {
      for (let round = 0; round < (ROUNDS[kind] ?? 1); round += 1) {
        const rng = random(source, display, kind, round);
        const mutated = apply(rng, formula);
        if (typeof mutated !== "string") {
          continue;
        }
        const mode = kind === "flip-mode" ? !display : display;
        const key = JSON.stringify([mutated, mode]);
        if (!seen.has(key)) {
          seen.add(key);
          mutants.push({ source: mutated, display: mode, kind });
        }
      }
    }
  }
  return mutants;
}
