// The formulas of a folder of Markdown files, for notes.mjs and
// memory-notes.mjs, so that both runs share one set of rules (rust/oracle/
// README.md, "Extraction rules"). It prints nothing.
import { readdirSync } from "node:fs";
import { join } from "node:path";

/** Any list markers that may stand before a fence or a quote marker. */
const LIST = String.raw`(?:(?:[-*+]|\d{1,9}[.)])[ \t]+)*`;
const QUOTE_PREFIX = new RegExp(String.raw`^[ \t]*${LIST}(?:>[ \t]?)+`);
const FENCE_OPENER = new RegExp(
  String.raw`^[ \t]*${LIST}(?:(\`{3,})[^\`]*|(~{3,}).*)$`,
);

/**
 * The display formula open after `line`, given the one open before it. One
 * `holds` if its opener starts or ends its line: only then is a later `>` math.
 * A `$$` in the middle of a line may well be prose.
 */
function displayAfter(line, open) {
  let from = 0;
  if (open !== null) {
    const end = findCloser(line, 0, line.length, open.closer);
    if (end < 0) return open;
    from = end + 2;
  }
  const rest = line.slice(from);
  let next = null;
  formulasIn(rest, [], (index, closer) => {
    const holds =
      (from === 0 && rest.slice(0, index).trim() === "") ||
      rest.slice(index + 2).trim() === "";
    if (next === null || (holds && !next.holds)) next = { closer, holds };
  });
  return next;
}

/**
 * The text of a Markdown file as segments that formulas cannot cross: fenced
 * code blocks are removed, and block quote markers are stripped.
 */
function segments(text) {
  const result = [];
  let lines = [];
  let depth = 0;
  let fence = null;
  // Inside a display formula, a leading `>` is math, not a quote marker.
  let display = null;
  const flush = () => {
    if (lines.length > 0) result.push(lines.join("\n"));
    lines = [];
    display = null;
  };
  for (const raw of text.split("\n")) {
    let line = raw;
    let quoted = 0;
    if (!display?.holds) {
      const prefix = QUOTE_PREFIX.exec(raw)?.[0] ?? "";
      quoted = prefix.split(">").length - 1;
      line = raw.slice(prefix.length);
    } else if (depth > 0) {
      let left = depth;
      while (left > 0 && /^[ \t]*>/.test(line)) {
        line = line.replace(/^[ \t]*>[ \t]?/, "");
        left -= 1;
      }
      quoted = depth - left;
    }
    if (quoted !== depth) {
      flush();
      // A fence inside a quote ends with the quote.
      if (fence && quoted < depth) fence = null;
      depth = quoted;
    }
    if (fence) {
      const close = /^[ \t]*(`+|~+)[ \t]*$/.exec(line)?.[1];
      if (close && close[0] === fence[0] && close.length >= fence.length) {
        fence = null;
      }
      continue;
    }
    const open = FENCE_OPENER.exec(line);
    if (open) {
      flush();
      fence = open[1] ?? open[2];
      continue;
    }
    lines.push(line);
    // A blank line ends the guess, so that a stray `$$` hides no quote.
    display = line.trim() === "" ? null : displayAfter(line, display);
  }
  flush();
  return result;
}

/**
 * The offset of `closer` from `from`, or -1. Escape pairs are skipped, and a
 * closer inside braces counts only if none is outside them.
 */
function findCloser(text, from, limit, closer, accept = () => true) {
  let depth = 0;
  let inBraces = -1;
  for (let i = from; i < limit; i += 1) {
    if (text.startsWith(closer, i) && accept(i)) {
      if (depth <= 0) return i;
      if (inBraces < 0) inBraces = i;
    }
    if (text[i] === "\\") i += 1;
    else if (text[i] === "{") depth += 1;
    else if (text[i] === "}") depth -= 1;
  }
  return inBraces;
}

/**
 * The formulas of one segment, as `{ source, display }`. A display opener
 * without a closer goes to `unclosed`, with the closer it waits for.
 */
function formulasIn(text, found, unclosed = () => {}) {
  const blank = /\n[ \t]*(?=\n)/g;
  let paragraph = -1;
  /** Where the paragraph that holds `i` ends. */
  const paragraphEnd = (i) => {
    if (paragraph < i) {
      blank.lastIndex = i;
      paragraph = blank.exec(text)?.index ?? text.length;
    }
    return paragraph;
  };
  const take = (start, end, display) =>
    found.push({ source: text.slice(start, end), display });
  let i = 0;
  while (i < text.length) {
    const c = text[i];
    if (c === "\\") {
      const next = text[i + 1];
      if (next === "(" || next === "[") {
        const display = next === "[";
        const end = findCloser(
          text,
          i + 2,
          display ? text.length : paragraphEnd(i),
          display ? "\\]" : "\\)",
        );
        if (end >= 0) {
          take(i + 2, end, display);
          i = end + 2;
          continue;
        }
        if (display) unclosed(i, "\\]");
      }
      i += 2;
    } else if (c === "`") {
      const run = /`+/y;
      run.lastIndex = i;
      const ticks = run.exec(text)[0];
      const closer = new RegExp(`(?<!\`)${ticks}(?!\`)`, "g");
      closer.lastIndex = i + ticks.length;
      const match = closer.exec(text);
      const closed = match && match.index < paragraphEnd(i);
      i = (closed ? match.index : i) + ticks.length;
    } else if (c !== "$") {
      i += 1;
    } else if (text[i + 1] === "$") {
      const end = findCloser(text, i + 2, text.length, "$$");
      if (end >= 0) take(i + 2, end, true);
      else unclosed(i, "$$");
      i = end >= 0 ? end + 2 : i + 2;
    } else {
      let end = -1;
      if (/\S/.test(text[i + 1] ?? "")) {
        end = findCloser(text, i + 1, paragraphEnd(i), "$");
        // The first `$` found has to qualify, or the opener is a dollar sign.
        if (
          end >= 0 &&
          (/\s/.test(text[end - 1]) || /[0-9]/.test(text[end + 1] ?? ""))
        ) {
          end = -1;
        }
      }
      if (end >= 0) take(i + 1, end, false);
      i = end >= 0 ? end + 1 : i + 1;
    }
  }
}

export function extract(markdown) {
  const found = [];
  for (const segment of segments(markdown.replace(/\r\n?/g, "\n"))) {
    formulasIn(segment, found);
  }
  return found;
}

/** The Markdown files under `root`, with the top-level folder of each. */
export function markdownFiles(root) {
  const files = [];
  let unreadable = 0;
  const walk = (directory, folder) => {
    let entries;
    try {
      entries = readdirSync(directory, { withFileTypes: true });
    } catch (error) {
      if (folder === null) throw error;
      unreadable += 1;
      return;
    }
    entries.sort((a, b) => (a.name < b.name ? -1 : 1));
    for (const entry of entries) {
      const path = join(directory, entry.name);
      if (entry.isDirectory()) {
        walk(path, folder ?? entry.name);
      } else if (entry.isFile() && /\.md$/i.test(entry.name)) {
        files.push({ path, folder: folder ?? "." });
      }
    }
  };
  walk(root, null);
  return { files, unreadable };
}
