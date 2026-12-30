// Checks the relative links and #anchors in the Markdown files of this project
// and in the repository's root README. No network: links with a scheme are
// skipped. A target must be a file or folder git knows or would add, with the
// same letter case, so that a link that works here also works on GitHub.
// Indented (not fenced) code blocks are read as ordinary text.
//
// Usage: node scripts/check-links.mjs [--self-test | file.md ...]

import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, realpathSync } from "node:fs";
import { dirname, join, relative, resolve, sep } from "node:path";
import { fileURLToPath } from "node:url";

// Windows accepts a path typed in any letter case; take the case on disk.
const onDisk = (path) =>
  existsSync(path) ? realpathSync.native(path) : resolve(path);

const project = onDisk(
  join(dirname(fileURLToPath(import.meta.url)), ".."),
);

const git = (...args) =>
  execFileSync("git", args, {
    cwd: project,
    encoding: "utf8",
    maxBuffer: 1 << 26,
  });

const repository = resolve(project, git("rev-parse", "--show-cdup").trim());

// Every file git lists, and every folder above one.
const known = new Set([repository]);
const listed = git(
  "ls-files",
  "-z",
  "--cached",
  "--others",
  "--exclude-standard",
  "--full-name",
  "--",
  ":/",
);
for (const name of listed.split("\0")) {
  let path = join(repository, name);
  if (name === "" || !existsSync(path)) continue;
  for (; !known.has(path); path = dirname(path)) known.add(path);
}

const inside = (folder, path) =>
  path === folder || path.startsWith(folder + sep);

const exists = (path) =>
  inside(repository, path) ? known.has(path) : existsSync(path);

const blank = (text) => text.replace(/[^\n]/g, " ");

// Fenced code blocks and HTML comments hold neither links nor headings.
function withoutBlocks(markdown) {
  let fence = null;
  const lines = markdown.split(/\r?\n/).map((line) => {
    const mark = /^\s*(`{3,}|~{3,})(.*)$/.exec(line);
    if (fence === null) {
      const opens =
        mark !== null && !(mark[1][0] === "`" && mark[2].includes("`"));
      if (!opens) return line;
      fence = mark[1];
    } else if (mark?.[1].startsWith(fence) && mark[2].trim() === "") {
      fence = null;
    }
    return "";
  });
  return lines.join("\n").replace(/<!--[\s\S]*?-->/g, blank);
}

// A code span ends at a run of as many backticks, within one paragraph.
const withoutCodeSpans = (text) =>
  text.replace(
    /(?<!`)(`+)(?!`)((?:(?!\n[ \t]*\n)[\s\S])*?)(?<!`)\1(?!`)/g,
    blank,
  );

const ENTITIES = { amp: "&", lt: "<", gt: ">", quot: '"' };

// What a heading shows outside code spans: no tags and no _emphasis_.
const rendered = (text) =>
  text
    .replace(/<[^>]*>/g, "")
    .replace(
      /(?<![\p{L}\p{N}_])(_{1,3})(?![\s_])(.*?[^\s_])\1(?![\p{L}\p{N}_])/gu,
      "$2",
    )
    .replace(/&(amp|lt|gt|quot);/g, (_, name) => ENTITIES[name]);

// The anchor GitHub gives a heading.
const slug = (heading) =>
  heading
    .replace(/!?\[([^\]]*)\](\([^)]*\)|\[[^\]]*\])/g, "$1")
    .split(/(`[^`]*`)/)
    .map((part, index) => (index % 2 === 1 ? part : rendered(part)))
    .join("")
    .trim()
    .toLowerCase()
    .replace(/[^\p{L}\p{M}\p{N}\p{Pc} -]/gu, "")
    .replace(/ /g, "-");

// ATX headings, and setext headings: a paragraph underlined with = or -.
const HEADINGS =
  /^ {0,3}#{1,6}[ \t]+(.*?)(?:[ \t]+#+)?[ \t]*$|^((?:(?![ \t]*(?:[-*+>|#]|\d+\.)| {0,3}=+[ \t]*$)[ \t]*\S.*\n)+) {0,3}(?:=+|-+)[ \t]*$/gm;

function anchorsIn(markdown) {
  const text = withoutBlocks(markdown);
  const anchors = new Set();
  // How often each anchor has been asked for, as in github-slugger: a number
  // that another heading already uses is skipped.
  const seen = new Map();
  for (const match of text.matchAll(HEADINGS)) {
    const base = slug(match[1] ?? match[2].replace(/[ \t]*\n/g, "\n"));
    let anchor = base;
    while (seen.has(anchor)) {
      seen.set(base, seen.get(base) + 1);
      anchor = `${base}-${seen.get(base)}`;
    }
    seen.set(anchor, 0);
    anchors.add(anchor);
  }
  for (const match of text.matchAll(/<a\s[^>]*?(?:name|id)="([^"]+)"/g)) {
    anchors.add(match[1]);
  }
  return anchors;
}

const anchorCache = new Map();

function anchorsOf(path) {
  if (!anchorCache.has(path)) {
    anchorCache.set(path, anchorsIn(readFileSync(path, "utf8")));
  }
  return anchorCache.get(path);
}

const LINKS = [
  // [text](target "title") and images
  /\]\(\s*(<[^<>\n]*>|(?:[^()\s]|\([^()\s]*\))+)(?:\s+(?:"[^"]*"|'[^']*'))?\s*\)/g,
  // [label]: target
  /^ {0,3}\[(?!\^)[^\]\n]+\]:[ \t]*(<[^<>\n]*>|\S+)/gm,
  /<(?:a|img)\s[^>]*?(?:href|src)="([^"]*)"/g,
];

function problem(file, target) {
  const hash = target.indexOf("#");
  let path = hash < 0 ? target : target.slice(0, hash);
  let anchor = hash < 0 ? "" : target.slice(hash + 1);
  try {
    path = decodeURIComponent(path).split("?")[0];
    anchor = decodeURIComponent(anchor);
  } catch {
    return "bad % escape";
  }
  let to = file;
  if (path.startsWith("/")) to = join(repository, path);
  else if (path !== "") to = resolve(dirname(file), path);

  if (!exists(to)) return "no such file";
  if (anchor !== "" && /\.md$/i.test(to) && !anchorsOf(to).has(anchor)) {
    return "no such heading";
  }
  return null;
}

// The rules that no current document exercises.
function selfTest() {
  const anchors = (markdown) => [...anchorsIn(markdown)].join(" ");
  assert.equal(anchors("## The __init__ method"), "the-init-method");
  assert.equal(anchors("## _a_ `__b__` snake_case"), "a-__b__-snake_case");
  assert.equal(anchors("## A &amp; B"), "a--b");
  assert.equal(anchors("# Foo\n# Foo\n# Foo 1"), "foo foo-1 foo-1-1");
  assert.equal(anchors("# Foo 1\n# Foo\n# Foo"), "foo-1 foo foo-2");
  assert.equal(anchors("Two \nlines\n---"), "twolines");
  assert.equal(anchors("- item\n\n---"), "");
  const readme = join(project, "README.md");
  assert.equal(problem(readme, "#100%"), "bad % escape");
  assert.equal(problem(readme, "readme.md"), "no such file");
  console.log("link checker self-test passed");
}

const isProjectDoc = (path) =>
  /\.md$/i.test(path) &&
  (inside(project, path) || path === join(repository, "README.md"));

const args = process.argv.slice(2);
if (args[0] === "--self-test") {
  selfTest();
  args.shift();
}

const files =
  args.length > 0
    ? args.map(onDisk)
    : [...known].filter(isProjectDoc).sort();

let checked = 0;
const failures = [];

for (const file of files) {
  const text = withoutCodeSpans(withoutBlocks(readFileSync(file, "utf8")));
  for (const pattern of LINKS) {
    for (const match of text.matchAll(pattern)) {
      const target = match[1].replace(/^<|>$/g, "");
      // A scheme or //host: not ours to check.
      if (/^(?:[a-z][a-z0-9+.-]+:|\/\/)/i.test(target)) continue;
      checked += 1;
      const reason = problem(file, target);
      if (reason === null) continue;
      const line = text.slice(0, match.index).split("\n").length;
      const name = relative(project, file).replaceAll(sep, "/");
      failures.push(`${name}:${line}: ${reason}: ${target}`);
    }
  }
}

if (failures.length > 0) {
  console.error(
    `link check failed: ${failures.length} of ${checked} links are broken`,
  );
  for (const failure of failures) console.error(`- ${failure}`);
  process.exitCode = 1;
} else {
  console.log(
    `link check passed: ${checked} relative links in ${files.length} files`,
  );
}
