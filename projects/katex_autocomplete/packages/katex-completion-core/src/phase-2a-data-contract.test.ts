import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

const workspaceRoot = fileURLToPath(new URL("../../..", import.meta.url));

const readJson = <T>(relativePath: string): T =>
  JSON.parse(readFileSync(`${workspaceRoot}/${relativePath}`, "utf8")) as T;

type CoverageMatrix = {
  version: string;
  scope: {
    katexVersionBoundary: string;
    personalNotes: "excluded";
    lineScope: "single-line";
  };
  domainBuckets: Array<{ id: string; targetDatasetExamples: number }>;
  commandFamilies: Array<{ id: string; targetDatasetExamples: number }>;
  structuralPatterns: Array<{ id: string; targetDatasetExamples: number }>;
  completionTaskTypes: Array<{ id: string; targetDatasetExamples: number }>;
  acceptanceCriteria: {
    minimumDomains: number;
    minimumCommandFamilies: number;
    minimumStructuralPatterns: number;
    minimumCompletionTaskTypes: number;
    requiresAutomatedValidation: boolean;
  };
};

type SeedFixtures = {
  formulas: Array<{
    id: string;
    source: string;
    domains: string[];
    commandFamilies: string[];
    structuralPatterns: string[];
    completionTaskTypes: string[];
  }>;
};

describe("Phase 2A data taxonomy contract", () => {
  const coverage = readJson<CoverageMatrix>("data/phase-2a/coverage-matrix.json");
  const fixtures = readJson<SeedFixtures>("data/phase-2a/seed-fixtures.json");

  it("keeps Phase 2A scoped to safe single-line non-personal KaTeX data", () => {
    expect(coverage.scope.personalNotes).toBe("excluded");
    expect(coverage.scope.lineScope).toBe("single-line");
    expect(coverage.scope.katexVersionBoundary).toMatch(/KaTeX/);
    expect(coverage.acceptanceCriteria.requiresAutomatedValidation).toBe(true);
  });

  it("defines enough coverage buckets to guide future dataset generation", () => {
    expect(coverage.domainBuckets.length).toBeGreaterThanOrEqual(
      coverage.acceptanceCriteria.minimumDomains
    );
    expect(coverage.commandFamilies.length).toBeGreaterThanOrEqual(
      coverage.acceptanceCriteria.minimumCommandFamilies
    );
    expect(coverage.structuralPatterns.length).toBeGreaterThanOrEqual(
      coverage.acceptanceCriteria.minimumStructuralPatterns
    );
    expect(coverage.completionTaskTypes.length).toBeGreaterThanOrEqual(
      coverage.acceptanceCriteria.minimumCompletionTaskTypes
    );
  });

  it("includes seed fixtures for ambiguous command prefixes and structural continuations", () => {
    const sources = fixtures.formulas.map((fixture) => fixture.source);

    expect(sources).toContain("\\epsilon");
    expect(sources).toContain("\\eta");
    expect(sources).toContain("\\sqrt{x}");
    expect(sources).toContain("\\frac{a}{b}");
    expect(sources).toContain("x_{}");
  });

  it("uses only taxonomy labels declared in the coverage matrix", () => {
    const domains = new Set(coverage.domainBuckets.map((bucket) => bucket.id));
    const commandFamilies = new Set(
      coverage.commandFamilies.map((bucket) => bucket.id)
    );
    const structuralPatterns = new Set(
      coverage.structuralPatterns.map((bucket) => bucket.id)
    );
    const completionTaskTypes = new Set(
      coverage.completionTaskTypes.map((bucket) => bucket.id)
    );

    for (const fixture of fixtures.formulas) {
      expect(fixture.domains.every((label) => domains.has(label))).toBe(true);
      expect(
        fixture.commandFamilies.every((label) => commandFamilies.has(label))
      ).toBe(true);
      expect(
        fixture.structuralPatterns.every((label) =>
          structuralPatterns.has(label)
        )
      ).toBe(true);
      expect(
        fixture.completionTaskTypes.every((label) =>
          completionTaskTypes.has(label)
        )
      ).toBe(true);
    }
  });
});
