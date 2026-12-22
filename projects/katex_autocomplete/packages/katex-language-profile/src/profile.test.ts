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
      singleLineOnly: true
    });
  });

  it("keeps the generated profile in sync with its checked-in source catalog", () => {
    expect(() =>
      execFileSync("node", ["./scripts/generate-katex-profile.mjs", "--check"], {
        cwd: workspaceDirectory,
        stdio: "pipe"
      })
    ).not.toThrow();
  });

  it("matches the pinned runtime version", () => {
    const packageJson = JSON.parse(
      readFileSync(
        join(workspaceDirectory, "node_modules", "katex", "package.json"),
        "utf8"
      )
    ) as { version: string };

    expect(packageJson.version).toBe(KATEX_LANGUAGE_PROFILE.manifest.katexVersion);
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
            maxSize: KATEX_LANGUAGE_PROFILE.validationPolicy.maxSize
          })
        ).not.toThrow();
      }
    }
  });

  it("records explicit reasons for every blocked entry", () => {
    for (const entry of KATEX_LANGUAGE_PROFILE.blockedEntries) {
      expect(entry.blockedReason.length).toBeGreaterThan(0);
    }
  });

  it("includes the supported safe single-line environments in the checked-in catalog", () => {
    const environmentNames = KATEX_LANGUAGE_PROFILE.entries
      .filter((entry) => entry.kind === "environment")
      .map((entry) => entry.name)
      .sort();

    expect(environmentNames).toEqual([
      "aligned",
      "bmatrix",
      "cases",
      "matrix",
      "pmatrix"
    ]);
  });

  it("includes enough common e-prefixed commands for dropdown-style prefix completion", () => {
    const eCommands = KATEX_LANGUAGE_PROFILE.entries
      .filter((entry) => entry.kind === "command")
      .map((entry) => entry.name)
      .filter((name) => name.startsWith("\\e"))
      .sort();

    expect(eCommands).toEqual([
      "\\emptyset",
      "\\epsilon",
      "\\equiv",
      "\\eta",
      "\\exists",
      "\\exp"
    ]);
  });
});
