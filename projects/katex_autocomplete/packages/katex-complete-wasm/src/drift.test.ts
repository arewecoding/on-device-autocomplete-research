/**
 * The unions of types.ts against the enums of the Rust sources. A golden sample
 * cannot see a new variant; this can.
 */
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

import * as types from "./types.js";

const crates = join(
  dirname(fileURLToPath(import.meta.url)),
  "..",
  "..",
  "..",
  "rust",
  "crates",
);

/** The variants of a fieldless enum, as serde's `camelCase` writes them. */
function variants(file: string, name: string): string[] {
  const source = readFileSync(join(crates, file), "utf8");
  const found = new RegExp(
    `^pub enum ${name} \\{\\r?\\n(.*?)^\\}`,
    "ms",
  ).exec(source);
  if (found?.[1] === undefined) throw new Error(`no enum ${name} in ${file}`);
  const names: string[] = [];
  for (const line of found[1].split("\n")) {
    const text = line.trim();
    if (text === "" || text.startsWith("//") || text === "#[default]") continue;
    // Anything else, such as a rename or a field, needs a better reader.
    const variant = /^([A-Z][A-Za-z0-9]*),$/.exec(text)?.[1];
    if (variant === undefined) throw new Error(`cannot read: ${text}`);
    names.push(variant.charAt(0).toLowerCase() + variant.slice(1));
  }
  return names;
}

describe("the unions follow the Rust enums", () => {
  it.each([
    ["katex-complete/src/grammar/types.rs", "ErrorKind", types.ERROR_KINDS],
    ["katex-complete/src/grammar/types.rs", "Mode", types.MODES],
    [
      "katex-complete/src/grammar/types.rs",
      "Definitions",
      types.DEFINITIONS_POLICIES,
    ],
    [
      "katex-complete/src/engine/types.rs",
      "CandidateKind",
      types.CANDIDATE_KINDS,
    ],
    [
      "katex-complete/src/engine/types.rs",
      "CandidateSource",
      types.CANDIDATE_SOURCES,
    ],
    ["katex-complete/src/engine/types.rs", "TriggerKind", types.TRIGGER_KINDS],
    ["katex-complete/src/lib.rs", "MathMode", types.MATH_MODES],
    [
      "katex-complete/src/position.rs",
      "PositionEncoding",
      types.POSITION_ENCODINGS,
    ],
    ["katex-catalog/src/lib.rs", "Strictness", types.STRICTNESS_LEVELS],
  ])("%s %s", (file, name, values) => {
    expect([...values]).toEqual(variants(file, name));
  });
});
