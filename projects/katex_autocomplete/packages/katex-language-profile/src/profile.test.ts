import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { join } from "node:path";

import * as katex from "katex";
import { describe, expect, it } from "vitest";

import { KATEX_LANGUAGE_PROFILE } from "./index.js";

const profilePackageDirectory = join(import.meta.dirname, "..");
const workspaceDirectory = join(profilePackageDirectory, "..", "..");

describe("KaTeX language profile", () => {
  it("exports the pinned KaTeX validation policy", () => {
    expect(KATEX_LANGUAGE_PROFILE.validationPolicy).toEqual({
      throwOnError: true,
      trust: false,
      strict: "error",
      maxExpand: 100,
      maxSize: 10,
      maxSourceLength: 4096,
      singleLineOnly: true,
    });
  });

  it("keeps the generated profile in sync with its checked-in source catalog", () => {
    expect(() =>
      execFileSync(
        "node",
        ["./scripts/generate-katex-profile.mjs", "--check"],
        {
          cwd: workspaceDirectory,
          stdio: "pipe",
        },
      ),
    ).not.toThrow();
  });

  it("matches the pinned runtime version", () => {
    const packageJson = JSON.parse(
      readFileSync(
        join(workspaceDirectory, "node_modules", "katex", "package.json"),
        "utf8",
      ),
    ) as { version: string };

    expect(packageJson.version).toBe(
      KATEX_LANGUAGE_PROFILE.manifest.katexVersion,
    );
  });

  it("renders every enabled example under the strict validation policy", () => {
    for (const entry of KATEX_LANGUAGE_PROFILE.entries) {
      for (const example of entry.examples) {
        expect(() =>
          katex.renderToString(example.input, {
            displayMode: example.displayMode ?? false,
            throwOnError: KATEX_LANGUAGE_PROFILE.validationPolicy.throwOnError,
            trust: KATEX_LANGUAGE_PROFILE.validationPolicy.trust,
            strict: KATEX_LANGUAGE_PROFILE.validationPolicy.strict,
            maxExpand: KATEX_LANGUAGE_PROFILE.validationPolicy.maxExpand,
            maxSize: KATEX_LANGUAGE_PROFILE.validationPolicy.maxSize,
          }),
        ).not.toThrow();
      }
    }
  });

  it("records explicit reasons for every blocked entry", () => {
    for (const entry of KATEX_LANGUAGE_PROFILE.blockedEntries) {
      expect(entry.blockedReason.length).toBeGreaterThan(0);
    }
  });

  it("keeps the curated single-line environments in the core tier", () => {
    const coreEnvironments = KATEX_LANGUAGE_PROFILE.entries
      .filter((entry) => entry.kind === "environment" && entry.tier === "core")
      .map((entry) => entry.name)
      .sort();

    expect(coreEnvironments).toEqual([
      "aligned",
      "bmatrix",
      "cases",
      "matrix",
      "pmatrix",
    ]);
  });

  it("keeps the curated e-prefixed commands in the core tier", () => {
    const coreECommands = KATEX_LANGUAGE_PROFILE.entries
      .filter((entry) => entry.kind === "command" && entry.tier === "core")
      .map((entry) => entry.name)
      .filter((name) => name.startsWith("\\e"))
      .sort();

    expect(coreECommands).toEqual([
      "\\emptyset",
      "\\epsilon",
      "\\equiv",
      "\\eta",
      "\\exists",
      "\\exp",
    ]);
  });

  it("extends the curated core with the full KaTeX catalog", () => {
    const byName = new Map(
      KATEX_LANGUAGE_PROFILE.entries.map((entry) => [entry.name, entry]),
    );

    // Commonly used commands that the curated core does not list.
    for (const name of [
      "\\dfrac",
      "\\tfrac",
      "\\le",
      "\\ge",
      "\\ne",
      "\\ldots",
      "\\cdots",
      "\\quad",
      "\\rightarrow",
      "\\overline",
      "\\operatorname",
      "\\langle",
      "\\varepsilon",
      "\\boxed",
      "array",
      "vmatrix",
      "gathered",
    ]) {
      expect(byName.get(name)?.tier, name).toBe("extended");
    }

    expect(byName.get("\\dfrac")?.argumentSlots).toHaveLength(2);
    expect(
      KATEX_LANGUAGE_PROFILE.manifest.entryCounts.extended,
    ).toBeGreaterThan(800);
  });

  it("never lets a blocked command back in through the generated catalog", () => {
    const enabledNames = new Set(
      KATEX_LANGUAGE_PROFILE.entries.map((entry) => entry.name),
    );

    for (const entry of KATEX_LANGUAGE_PROFILE.blockedEntries) {
      expect(enabledNames.has(entry.name), entry.name).toBe(false);
    }
  });

  it("gives every generated completion entry insert text that KaTeX renders", () => {
    const rendersInlineOrAsText = (source: string): boolean =>
      [source, `\\text{${source}}`].some((candidate) => {
        try {
          katex.renderToString(candidate, {
            throwOnError: true,
            trust: false,
            strict: "error",
            maxExpand: KATEX_LANGUAGE_PROFILE.validationPolicy.maxExpand,
            maxSize: KATEX_LANGUAGE_PROFILE.validationPolicy.maxSize,
          });
          return true;
        } catch {
          return false;
        }
      });

    // Infix, delimiter and modifier commands only render next to an operand,
    // so they are checked through their examples above instead.
    const standaloneEntries = KATEX_LANGUAGE_PROFILE.entries.filter(
      (entry) =>
        entry.completionEligible &&
        entry.tier === "extended" &&
        entry.examples.some(
          (example) =>
            example.input === entry.name ||
            example.input.startsWith(`${entry.name}{`),
        ),
    );

    const failing = standaloneEntries
      .filter((entry) => !rendersInlineOrAsText(entry.insertText))
      .map((entry) => entry.name);

    expect(failing).toEqual([]);
  });
});

describe("\\exp", () => {
  it("is inserted bare, like \\sin", () => {
    const exp = KATEX_LANGUAGE_PROFILE.entries.find(
      (entry) => entry.name === "\\exp",
    );
    expect(exp).toMatchObject({ insertText: "\\exp", argumentSlots: [] });
    expect(exp).not.toHaveProperty("snippetTemplate");
  });
});
