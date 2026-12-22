import { describe, expect, it } from "vitest";

import {
  createDatasetValidationPipeline,
  validateDatasetRecord
} from "./dataset-validation.js";
import type {
  NormalizedFormulaRecord,
  RawFormulaRecord
} from "./dataset-contracts.js";

const rawRecord = (
  overrides: Partial<RawFormulaRecord> = {}
): RawFormulaRecord => ({
  id: "raw-valid-001",
  sourceKind: "documentation-derived",
  sourceName: "KaTeX supported functions documentation",
  sourceUrl: "https://katex.org/docs/supported",
  sourceLicense: "documentation-reference",
  rawFormula: "\\sqrt{x}",
  extractionMethod: "manual-curation",
  collectedAt: "2026-09-06",
  ...overrides
});

const normalizedRecord = (
  overrides: Partial<NormalizedFormulaRecord> = {}
): NormalizedFormulaRecord => ({
  id: "norm-valid-001",
  rawRecordId: "raw-valid-001",
  expression: "\\sqrt{x}",
  normalizedExpression: "\\sqrt{x}",
  intendedValidity: "valid",
  domains: ["algebra"],
  commandFamilies: ["structures"],
  structuralPatterns: ["root"],
  completionTaskTypes: ["command-prefix"],
  complexity: "level-2-simple-expression",
  structuralFamilyId: "root:sqrt:single-argument",
  split: "train",
  normalizationNotes: ["single-line"],
  ...overrides
});

describe("Phase 2C dataset validation pipeline", () => {
  it("accepts a valid single-line formula with complete provenance", () => {
    const result = validateDatasetRecord({
      raw: rawRecord(),
      normalized: normalizedRecord()
    });

    expect(result).toMatchObject({
      normalizedRecordId: "norm-valid-001",
      status: "accepted",
      renderValid: true,
      supportedByProfile: true,
      rejectionReasons: [],
      exactDuplicateOf: null,
      structuralDuplicateOf: null
    });
    expect(result.diagnostics).toEqual([]);
  });

  it("rejects multi-line and empty expressions before renderer validation", () => {
    const pipeline = createDatasetValidationPipeline();

    const multiLine = pipeline.validate({
      raw: rawRecord({ id: "raw-multiline", rawFormula: "x\n+y" }),
      normalized: normalizedRecord({
        id: "norm-multiline",
        rawRecordId: "raw-multiline",
        expression: "x\n+y",
        normalizedExpression: "x\n+y"
      })
    });
    const empty = pipeline.validate({
      raw: rawRecord({ id: "raw-empty", rawFormula: "" }),
      normalized: normalizedRecord({
        id: "norm-empty",
        rawRecordId: "raw-empty",
        expression: "",
        normalizedExpression: "",
        structuralFamilyId: "empty"
      })
    });

    expect(multiLine.rejectionReasons).toContain("not-single-line");
    expect(multiLine.renderValid).toBe(false);
    expect(multiLine.diagnostics.map((diagnostic) => diagnostic.code)).toContain(
      "dataset-not-single-line"
    );
    expect(empty.rejectionReasons).toContain("empty-expression");
    expect(empty.diagnostics.map((diagnostic) => diagnostic.code)).toContain(
      "dataset-empty-expression"
    );
  });

  it("accepts built-in KaTeX commands outside the curated core", () => {
    const result = validateDatasetRecord({
      raw: rawRecord({ id: "raw-extended", rawFormula: "\\overline{x} \\le \\dfrac{a}{b}" }),
      normalized: normalizedRecord({
        id: "norm-extended",
        rawRecordId: "raw-extended",
        expression: "\\overline{x} \\le \\dfrac{a}{b}",
        normalizedExpression: "\\overline{x} \\le \\dfrac{a}{b}",
        structuralFamilyId: "accent:overline:le:dfrac"
      })
    });

    expect(result.status).toBe("accepted");
    expect(result.supportedByProfile).toBe(true);
  });

  it("rejects user-defined macros that are not part of the pinned profile", () => {
    const formula = "\\def\\RR{\\mathbb{R}} x \\in \\RR";
    const result = validateDatasetRecord({
      raw: rawRecord({ id: "raw-unsupported", rawFormula: formula }),
      normalized: normalizedRecord({
        id: "norm-unsupported",
        rawRecordId: "raw-unsupported",
        expression: formula,
        normalizedExpression: formula,
        structuralFamilyId: "macro:user-defined"
      })
    });

    expect(result.status).toBe("rejected");
    expect(result.renderValid).toBe(true);
    expect(result.supportedByProfile).toBe(false);
    expect(result.rejectionReasons).toContain("unsupported-katex-command");
    expect(result.diagnostics).toContainEqual(
      expect.objectContaining({
        code: "dataset-unsupported-command",
        severity: "error"
      })
    );
  });

  it("allows supported environments and escaped control symbols", () => {
    const result = validateDatasetRecord({
      raw: rawRecord({
        id: "raw-environment",
        rawFormula: "\\begin{matrix} a\\_1 \\\\ b\\_2 \\end{matrix}"
      }),
      normalized: normalizedRecord({
        id: "norm-environment",
        rawRecordId: "raw-environment",
        expression: "\\begin{matrix} a\\_1 \\\\ b\\_2 \\end{matrix}",
        normalizedExpression: "\\begin{matrix} a\\_1 \\\\ b\\_2 \\end{matrix}",
        commandFamilies: ["environments"],
        structuralPatterns: ["environment"],
        structuralFamilyId: "environment:matrix:two-row"
      })
    });

    expect(result.status).toBe("accepted");
    expect(result.renderValid).toBe(true);
    expect(result.supportedByProfile).toBe(true);
  });

  it("rejects invalid KaTeX for records intended to be valid", () => {
    const result = validateDatasetRecord({
      raw: rawRecord({ id: "raw-invalid", rawFormula: "\\frac{" }),
      normalized: normalizedRecord({
        id: "norm-invalid",
        rawRecordId: "raw-invalid",
        expression: "\\frac{",
        normalizedExpression: "\\frac{",
        structuralFamilyId: "fraction:incomplete"
      })
    });

    expect(result.status).toBe("rejected");
    expect(result.renderValid).toBe(false);
    expect(result.rejectionReasons).toContain("invalid-katex");
    expect(result.diagnostics.map((diagnostic) => diagnostic.code)).toContain(
      "katex-parse-error"
    );
  });

  it("allows intentionally invalid fixtures to stay evaluation-only needs-review records", () => {
    const result = validateDatasetRecord({
      raw: rawRecord({ id: "raw-intended-invalid", rawFormula: "\\frac{" }),
      normalized: normalizedRecord({
        id: "norm-intended-invalid",
        rawRecordId: "raw-intended-invalid",
        expression: "\\frac{",
        normalizedExpression: "\\frac{",
        intendedValidity: "invalid-incomplete",
        split: "evaluation-only",
        structuralFamilyId: "fraction:incomplete"
      })
    });

    expect(result.status).toBe("needs-review");
    expect(result.renderValid).toBe(false);
    expect(result.rejectionReasons).toEqual([]);
    expect(result.diagnostics.map((diagnostic) => diagnostic.code)).toContain(
      "katex-parse-error"
    );
  });

  it("tracks exact and structural duplicates across a batch", () => {
    const pipeline = createDatasetValidationPipeline();

    const first = pipeline.validate({
      raw: rawRecord(),
      normalized: normalizedRecord()
    });
    const exactDuplicate = pipeline.validate({
      raw: rawRecord({ id: "raw-valid-002" }),
      normalized: normalizedRecord({
        id: "norm-valid-002",
        rawRecordId: "raw-valid-002"
      })
    });
    const structuralDuplicate = pipeline.validate({
      raw: rawRecord({ id: "raw-valid-003", rawFormula: "\\sqrt{y}" }),
      normalized: normalizedRecord({
        id: "norm-valid-003",
        rawRecordId: "raw-valid-003",
        expression: "\\sqrt{y}",
        normalizedExpression: "\\sqrt{y}"
      })
    });

    expect(first.status).toBe("accepted");
    expect(exactDuplicate).toMatchObject({
      status: "rejected",
      exactDuplicateOf: "norm-valid-001",
      structuralDuplicateOf: "norm-valid-001"
    });
    expect(exactDuplicate.rejectionReasons).toEqual(
      expect.arrayContaining(["duplicate-exact", "duplicate-structural"])
    );
    expect(structuralDuplicate).toMatchObject({
      status: "rejected",
      exactDuplicateOf: null,
      structuralDuplicateOf: "norm-valid-001"
    });
    expect(structuralDuplicate.rejectionReasons).toContain("duplicate-structural");
  });

  it("detects split leakage for structural families", () => {
    const pipeline = createDatasetValidationPipeline();

    pipeline.validate({
      raw: rawRecord(),
      normalized: normalizedRecord({ split: "train" })
    });
    const leaked = pipeline.validate({
      raw: rawRecord({ id: "raw-valid-004", rawFormula: "\\sqrt{z}" }),
      normalized: normalizedRecord({
        id: "norm-valid-004",
        rawRecordId: "raw-valid-004",
        expression: "\\sqrt{z}",
        normalizedExpression: "\\sqrt{z}",
        split: "validation"
      })
    });

    expect(leaked.status).toBe("rejected");
    expect(leaked.rejectionReasons).toContain("duplicate-structural");
    expect(leaked.diagnostics).toContainEqual(
      expect.objectContaining({
        code: "dataset-structural-split-leakage",
        severity: "error"
      })
    );
  });

  it("allows up to maxPerStructuralFamily variants in the same split while still blocking split leakage", () => {
    const pipeline = createDatasetValidationPipeline({
      maxPerStructuralFamily: 3
    });

    const first = pipeline.validate({
      raw: rawRecord({ id: "raw-fam-1", rawFormula: "\\sqrt{x}" }),
      normalized: normalizedRecord({
        id: "norm-fam-1",
        rawRecordId: "raw-fam-1",
        expression: "\\sqrt{x}",
        normalizedExpression: "\\sqrt{x}",
        split: "train"
      })
    });
    const secondSameSplit = pipeline.validate({
      raw: rawRecord({ id: "raw-fam-2", rawFormula: "\\sqrt{y}" }),
      normalized: normalizedRecord({
        id: "norm-fam-2",
        rawRecordId: "raw-fam-2",
        expression: "\\sqrt{y}",
        normalizedExpression: "\\sqrt{y}",
        split: "train"
      })
    });
    const leakedSplit = pipeline.validate({
      raw: rawRecord({ id: "raw-fam-leak", rawFormula: "\\sqrt{z}" }),
      normalized: normalizedRecord({
        id: "norm-fam-leak",
        rawRecordId: "raw-fam-leak",
        expression: "\\sqrt{z}",
        normalizedExpression: "\\sqrt{z}",
        split: "test"
      })
    });
    const thirdSameSplit = pipeline.validate({
      raw: rawRecord({ id: "raw-fam-3", rawFormula: "\\sqrt{w}" }),
      normalized: normalizedRecord({
        id: "norm-fam-3",
        rawRecordId: "raw-fam-3",
        expression: "\\sqrt{w}",
        normalizedExpression: "\\sqrt{w}",
        split: "train"
      })
    });
    const fourthOverCap = pipeline.validate({
      raw: rawRecord({ id: "raw-fam-4", rawFormula: "\\sqrt{u}" }),
      normalized: normalizedRecord({
        id: "norm-fam-4",
        rawRecordId: "raw-fam-4",
        expression: "\\sqrt{u}",
        normalizedExpression: "\\sqrt{u}",
        split: "train"
      })
    });

    expect(first.status).toBe("accepted");
    expect(first.structuralDuplicateOf).toBeNull();
    expect(secondSameSplit.status).toBe("accepted");
    expect(secondSameSplit.structuralDuplicateOf).toBeNull();

    expect(leakedSplit.status).toBe("rejected");
    expect(leakedSplit.rejectionReasons).toEqual(["duplicate-structural"]);
    expect(leakedSplit.structuralDuplicateOf).toBe("norm-fam-1");
    expect(
      leakedSplit.diagnostics.map((diagnostic) => diagnostic.code)
    ).toEqual(["dataset-structural-split-leakage"]);

    expect(thirdSameSplit.status).toBe("accepted");
    expect(thirdSameSplit.structuralDuplicateOf).toBeNull();

    expect(fourthOverCap.status).toBe("rejected");
    expect(fourthOverCap.rejectionReasons).toEqual(["duplicate-structural"]);
    expect(fourthOverCap.structuralDuplicateOf).toBe("norm-fam-1");
    expect(
      fourthOverCap.diagnostics.map((diagnostic) => diagnostic.code)
    ).toEqual(["dataset-structural-duplicate"]);
  });

  it("reports structuralDuplicateOf: null for all accepted variants within the allowable family cap", () => {
    const pipeline = createDatasetValidationPipeline({
      maxPerStructuralFamily: 3
    });

    const samples = ["x_1", "x_2", "x_3"].map((variable, index) =>
      pipeline.validate({
        raw: rawRecord({
          id: `raw-acc-${index}`,
          rawFormula: `\\sqrt{${variable}}`
        }),
        normalized: normalizedRecord({
          id: `norm-acc-${index}`,
          rawRecordId: `raw-acc-${index}`,
          expression: `\\sqrt{${variable}}`,
          normalizedExpression: `\\sqrt{${variable}}`,
          structuralFamilyId: "root:sqrt:indexed",
          split: "train"
        })
      })
    );

    for (const sample of samples) {
      expect(sample.status).toBe("accepted");
      expect(sample.structuralDuplicateOf).toBeNull();
    }
  });

  it("rejects formulas and contexts with snake_case and subscripted PII keywords", () => {
    const testCases = [
      { formula: "\\text{user_password}", label: "snake_case inside \\text" },
      { formula: "x_{emp\\_salary}", label: "escaped snake_case in subscript" },
      { formula: "x_{emp_salary}", label: "raw snake_case in subscript" },
      { formula: "base\\_salary", label: "escaped snake_case formula" },
      {
        formula: "+1-555-555-5555",
        label: "international phone number with leading plus"
      }
    ];

    for (const { formula, label } of testCases) {
      const result = validateDatasetRecord({
        raw: rawRecord({ id: `raw-pii-${label}`, rawFormula: formula }),
        normalized: normalizedRecord({
          id: `norm-pii-${label}`,
          rawRecordId: `raw-pii-${label}`,
          expression: formula,
          normalizedExpression: formula
        })
      });

      expect(result.status, label).toBe("rejected");
      expect(result.rejectionReasons, label).toContain(
        "personal-or-private-content"
      );
      expect(
        result.diagnostics.map((diagnostic) => diagnostic.code),
        label
      ).toContain("dataset-personal-content");
    }

    const contextResult = validateDatasetRecord({
      raw: rawRecord({
        id: "raw-pii-context",
        rawFormula: "x + y",
        surroundingText:
          "Please contact +1-555-555-5555 regarding user_password"
      }),
      normalized: normalizedRecord({
        id: "norm-pii-context",
        rawRecordId: "raw-pii-context",
        expression: "x + y",
        normalizedExpression: "x + y"
      })
    });

    expect(contextResult.status).toBe("rejected");
    expect(contextResult.rejectionReasons).toContain(
      "personal-or-private-content"
    );
    expect(
      contextResult.diagnostics.map((diagnostic) => diagnostic.code)
    ).toContain("dataset-personal-content");
  });

  it("does not reject benign math prose mentioning 'private key' or 'John's theorem'", () => {
    const result = validateDatasetRecord({
      raw: rawRecord({
        id: "raw-benign-prose",
        rawFormula: "k_{pub}",
        surroundingText: "By John's theorem, the private key is derived from the prime factors."
      }),
      normalized: normalizedRecord({
        id: "norm-benign-prose",
        rawRecordId: "raw-benign-prose",
        expression: "k_{pub}",
        normalizedExpression: "k_{pub}"
      })
    });

    expect(result.status).toBe("accepted");
  });

  it("rejects incomplete provenance and personal source records", () => {
    const result = validateDatasetRecord({
      raw: rawRecord({
        sourceKind: "interaction-replay-fixtures",
        sourceName: "",
        sourceLicense: "",
        rawFormula: "john\\_salary"
      }),
      normalized: normalizedRecord({
        expression: "john\\_salary",
        normalizedExpression: "john\\_salary"
      })
    });

    expect(result.status).toBe("rejected");
    expect(result.rejectionReasons).toEqual(
      expect.arrayContaining([
        "personal-or-private-content",
        "source-provenance-incomplete"
      ])
    );
  });

  it("rejects malformed JSON-shaped records without throwing", () => {
    const result = validateDatasetRecord({
      raw: {
        id: "raw-malformed",
        sourceKind: "documentation-derived",
        sourceName: "KaTeX supported functions documentation",
        sourceUrl: "https://katex.org/docs/supported",
        sourceLicense: undefined,
        rawFormula: "\\sqrt{x}",
        extractionMethod: "manual-curation",
        collectedAt: "2026-09-06"
      } as unknown as RawFormulaRecord,
      normalized: {
        id: "norm-malformed",
        rawRecordId: "raw-malformed",
        expression: "\\sqrt{x}",
        normalizedExpression: "\\sqrt{x}",
        intendedValidity: "valid",
        domains: [],
        commandFamilies: "structures",
        structuralPatterns: ["root"],
        completionTaskTypes: [],
        complexity: "level-2-simple-expression",
        structuralFamilyId: "root:sqrt:single-argument",
        split: "train"
      } as unknown as NormalizedFormulaRecord
    });

    expect(result.status).toBe("rejected");
    expect(result.rejectionReasons).toEqual(
      expect.arrayContaining([
        "outside-taxonomy-scope",
        "source-provenance-incomplete"
      ])
    );
    expect(result.diagnostics).toEqual(
      expect.arrayContaining([
        expect.objectContaining({ code: "dataset-array-field-invalid" }),
        expect.objectContaining({ code: "dataset-provenance-incomplete" })
      ])
    );
  });

  it("validates all Phase 2A valid seed formulas under the expanded profile", async () => {
    const { readFileSync } = await import("node:fs");
    const { fileURLToPath } = await import("node:url");
    const root = fileURLToPath(new URL("../../..", import.meta.url));
    const seedFixtures = JSON.parse(
      readFileSync(`${root}/data/phase-2a/seed-fixtures.json`, "utf8")
    ) as {
      formulas: Array<{
        id: string;
        source: string;
        domains: string[];
        commandFamilies: string[];
        structuralPatterns: string[];
        completionTaskTypes: string[];
        complexity: string;
        intendedValidity?: "valid" | "invalid-incomplete";
      }>;
    };

    const pipeline = createDatasetValidationPipeline({
      maxPerStructuralFamily: 10
    });

    for (const seed of seedFixtures.formulas) {
      const intendedValidity = seed.intendedValidity ?? "valid";
      const result = pipeline.validate({
        raw: rawRecord({
          id: `raw-${seed.id}`,
          rawFormula: seed.source
        }),
        normalized: normalizedRecord({
          id: `norm-${seed.id}`,
          rawRecordId: `raw-${seed.id}`,
          expression: seed.source,
          normalizedExpression: seed.source,
          intendedValidity,
          domains: seed.domains,
          commandFamilies: seed.commandFamilies,
          structuralPatterns: seed.structuralPatterns,
          completionTaskTypes: seed.completionTaskTypes,
          complexity: seed.complexity,
          structuralFamilyId: `seed:${seed.id}`,
          split: intendedValidity === "valid" ? "train" : "evaluation-only"
        })
      });

      if (intendedValidity === "valid") {
        expect(result.status, `seed ${seed.id} (${seed.source})`).toBe("accepted");
        expect(result.supportedByProfile, `seed ${seed.id} profile support`).toBe(true);
        expect(result.renderValid, `seed ${seed.id} renderValid`).toBe(true);
      } else {
        expect(result.status, `seed ${seed.id}`).toBe("needs-review");
      }
    }
  });
});
