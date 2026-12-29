import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

import { describe, expect, it } from "vitest";

import {
  DATASET_REJECTION_REASONS,
  DATASET_SOURCE_KINDS,
  DATASET_SPLITS,
  FORMULA_EXTRACTION_METHODS,
  INTENDED_FORMULA_VALIDITIES,
  INTERACTION_EVENT_TYPES,
  INTERACTION_SUGGESTION_SOURCES,
  VALIDATION_STATUSES
} from "./dataset-contracts.js";

const workspaceRoot = fileURLToPath(new URL("../../..", import.meta.url));

const readJson = <T>(relativePath: string): T =>
  JSON.parse(readFileSync(`${workspaceRoot}/${relativePath}`, "utf8")) as T;

type JsonSchema = {
  $id: string;
  title: string;
  type: "object";
  required: string[];
  properties: Record<string, JsonSchemaProperty>;
  additionalProperties: boolean;
};

type JsonSchemaProperty = {
  type?: string | string[];
  enum?: unknown[];
  minLength?: number;
  minimum?: number;
  minItems?: number;
  required?: string[];
  properties?: Record<string, JsonSchemaProperty>;
  items?: JsonSchemaProperty;
  additionalProperties?: boolean | JsonSchemaProperty;
};

type DatasetContracts = {
  version: "phase-2b/v1";
  scope: {
    personalNotes: "excluded";
    lineScope: "single-line";
    purpose: string;
  };
  schemas: Array<{
    id: string;
    path: string;
    role: string;
  }>;
  datasetStages: string[];
  splitPolicy: {
    allowedSplits: string[];
    leakageKey: string;
    evaluationOnlySources: string[];
  };
  provenancePolicy: {
    requiredFields: string[];
    personalDataPolicy: "reject";
  };
  rejectionReasons: string[];
};

type CoverageMatrix = {
  domainBuckets: Array<{ id: string }>;
  commandFamilies: Array<{ id: string }>;
  structuralPatterns: Array<{ id: string }>;
  completionTaskTypes: Array<{ id: string }>;
  complexityLevels: Array<{ id: string }>;
};

type FixtureBundle = {
  version: "phase-2b/v1";
  rawRecords: Array<Record<string, unknown>>;
  normalizedRecords: Array<Record<string, unknown>>;
  validationResults: Array<Record<string, unknown>>;
  syntheticTasks: Array<Record<string, unknown>>;
  interactionEvents: Array<Record<string, unknown>>;
};

const expectFixtureSatisfiesRequiredFields = (
  schema: JsonSchema,
  fixture: Record<string, unknown>
) => {
  for (const field of schema.required) {
    expect(Object.keys(fixture)).toContain(field);
  }
};

const expectSchemaEnum = (
  schema: JsonSchema,
  propertyName: string,
  expectedValues: readonly string[]
) => {
  expect(schema.properties[propertyName]?.enum).toEqual([...expectedValues]);
};

const expectFixtureMatchesSchemaProperty = (
  property: JsonSchemaProperty,
  value: unknown,
  path: string
) => {
  if (property.type !== undefined) {
    const allowedTypes = Array.isArray(property.type)
      ? property.type
      : [property.type];
    const actualType =
      value === null ? "null" : Array.isArray(value) ? "array" : typeof value;
    const typeMatches =
      allowedTypes.includes(actualType) ||
      (allowedTypes.includes("integer") &&
        typeof value === "number" &&
        Number.isInteger(value));
    expect(typeMatches, `${path} type`).toBe(true);
  }

  if (property.enum !== undefined) {
    expect(property.enum, `${path} enum`).toContain(value);
  }

  if (typeof value === "string" && property.minLength !== undefined) {
    expect(value.length, `${path} minLength`).toBeGreaterThanOrEqual(
      property.minLength
    );
  }

  if (typeof value === "number" && property.minimum !== undefined) {
    expect(value, `${path} minimum`).toBeGreaterThanOrEqual(property.minimum);
  }

  if (
    Number.isInteger(value) &&
    property.type === "integer" &&
    property.minimum !== undefined
  ) {
    expect(value, `${path} integer minimum`).toBeGreaterThanOrEqual(
      property.minimum
    );
  }

  if (Array.isArray(value)) {
    if (property.minItems !== undefined) {
      expect(value.length, `${path} minItems`).toBeGreaterThanOrEqual(
        property.minItems
      );
    }
    if (property.items !== undefined) {
      value.forEach((item, index) =>
        expectFixtureMatchesSchemaProperty(
          property.items!,
          item,
          `${path}[${index}]`
        )
      );
    }
  }

  if (
    value !== null &&
    typeof value === "object" &&
    !Array.isArray(value) &&
    property.properties !== undefined
  ) {
    const objectValue = value as Record<string, unknown>;
    if (property.additionalProperties === false) {
      expect(Object.keys(objectValue), `${path} additionalProperties`).toEqual(
        expect.arrayContaining(Object.keys(property.properties))
      );
      expect(Object.keys(property.properties), `${path} known properties`).toEqual(
        expect.arrayContaining(Object.keys(objectValue))
      );
    }
    for (const field of property.required ?? []) {
      expect(Object.keys(objectValue), `${path}.${field} required`).toContain(
        field
      );
    }
    for (const [field, fieldValue] of Object.entries(objectValue)) {
      const childProperty = property.properties[field];
      expect(childProperty, `${path}.${field} schema`).toBeDefined();
      expectFixtureMatchesSchemaProperty(
        childProperty,
        fieldValue,
        `${path}.${field}`
      );
    }
  }
};

const expectFixtureMatchesSchema = (
  schema: JsonSchema,
  fixture: Record<string, unknown>
) => {
  expectFixtureSatisfiesRequiredFields(schema, fixture);
  if (schema.additionalProperties === false) {
    expect(Object.keys(schema.properties)).toEqual(
      expect.arrayContaining(Object.keys(fixture))
    );
  }
  for (const [field, value] of Object.entries(fixture)) {
    expect(schema.properties[field], `${field} schema`).toBeDefined();
    expectFixtureMatchesSchemaProperty(schema.properties[field], value, field);
  }
};

describe("Phase 2B dataset contracts", () => {
  const contracts = readJson<DatasetContracts>(
    "data/phase-2b/dataset-contracts.json"
  );
  const fixtures = readJson<FixtureBundle>(
    "data/phase-2b/contract-fixtures.json"
  );
  const phase2a = readJson<CoverageMatrix>(
    "data/phase-2a/coverage-matrix.json"
  );

  it("defines a safe single-line non-personal dataset boundary", () => {
    expect(contracts.version).toBe("phase-2b/v1");
    expect(contracts.scope.personalNotes).toBe("excluded");
    expect(contracts.scope.lineScope).toBe("single-line");
    expect(contracts.scope.purpose).toMatch(/contract/i);
    expect(contracts.provenancePolicy.personalDataPolicy).toBe("reject");
  });

  it("publishes the required JSON Schema contracts", () => {
    const requiredSchemas = new Set([
      "raw-formula-record",
      "normalized-formula-record",
      "validation-result",
      "synthetic-generation-task",
      "interaction-event",
    ]);

    expect(new Set(contracts.schemas.map((schema) => schema.id))).toEqual(
      requiredSchemas
    );

    for (const schemaRef of contracts.schemas) {
      const schema = readJson<JsonSchema>(schemaRef.path);
      expect(schema.$id).toContain(schemaRef.id);
      expect(schema.type).toBe("object");
      expect(schema.additionalProperties).toBe(false);
      expect(schema.required.length).toBeGreaterThan(3);
      expect(Object.keys(schema.properties)).toEqual(
        expect.arrayContaining(schema.required)
      );
    }
  });

  it("keeps future train/eval data split-safe and auditable", () => {
    expect(contracts.datasetStages).toEqual([
      "raw",
      "normalized",
      "validated",
      "split-assigned",
      "evaluation-ready",
    ]);
    expect(contracts.splitPolicy.allowedSplits).toEqual([
      "train",
      "validation",
      "test",
      "evaluation-only",
    ]);
    expect(contracts.splitPolicy.leakageKey).toBe("structuralFamilyId");
    expect(contracts.splitPolicy.evaluationOnlySources).toEqual(
      expect.arrayContaining([
        "curated-hand-fixtures",
        "documentation-derived",
        "interaction-replay-fixtures",
      ])
    );
    expect([...DATASET_SOURCE_KINDS]).toEqual(
      expect.arrayContaining(contracts.splitPolicy.evaluationOnlySources)
    );
    expect(contracts.rejectionReasons).toEqual(
      expect.arrayContaining([
        "personal-or-private-content",
        "not-single-line",
        "unsupported-katex-command",
        "invalid-katex",
        "duplicate-exact",
        "duplicate-structural",
      ])
    );
  });

  it("keeps JSON Schema vocabularies aligned with TypeScript contracts", () => {
    const rawSchema = readJson<JsonSchema>(
      "data/phase-2b/schemas/raw-formula-record.schema.json"
    );
    const normalizedSchema = readJson<JsonSchema>(
      "data/phase-2b/schemas/normalized-formula-record.schema.json"
    );
    const validationSchema = readJson<JsonSchema>(
      "data/phase-2b/schemas/validation-result.schema.json"
    );
    const syntheticTaskSchema = readJson<JsonSchema>(
      "data/phase-2b/schemas/synthetic-generation-task.schema.json"
    );
    const interactionSchema = readJson<JsonSchema>(
      "data/phase-2b/schemas/interaction-event.schema.json"
    );

    expectSchemaEnum(rawSchema, "sourceKind", DATASET_SOURCE_KINDS);
    expectSchemaEnum(rawSchema, "extractionMethod", FORMULA_EXTRACTION_METHODS);
    expectSchemaEnum(
      normalizedSchema,
      "intendedValidity",
      INTENDED_FORMULA_VALIDITIES
    );
    expectSchemaEnum(normalizedSchema, "split", DATASET_SPLITS);
    expectSchemaEnum(validationSchema, "status", VALIDATION_STATUSES);
    expect(validationSchema.properties.rejectionReasons.items?.enum).toEqual([
      ...DATASET_REJECTION_REASONS
    ]);
    expectSchemaEnum(syntheticTaskSchema, "providerPolicy", [
      "provider-neutral"
    ]);
    expectSchemaEnum(interactionSchema, "eventType", INTERACTION_EVENT_TYPES);
    expect(interactionSchema.properties.suggestion.properties?.source.enum).toEqual(
      [...INTERACTION_SUGGESTION_SOURCES]
    );
  });

  it("ships representative fixtures for every schema family", () => {
    const schemaById = new Map(
      contracts.schemas.map((schemaRef) => [
        schemaRef.id,
        readJson<JsonSchema>(schemaRef.path)
      ])
    );

    expect(fixtures.version).toBe("phase-2b/v1");
    expectFixtureMatchesSchema(
      schemaById.get("raw-formula-record")!,
      fixtures.rawRecords[0]
    );
    expect(fixtures.rawRecords[0]).toMatchObject({
      id: "raw-docs-sqrt-001",
      sourceKind: "documentation-derived",
      rawFormula: "\\sqrt{x}",
    });
    expectFixtureMatchesSchema(
      schemaById.get("normalized-formula-record")!,
      fixtures.normalizedRecords[0]
    );
    expect(fixtures.normalizedRecords[0]).toMatchObject({
      id: "norm-docs-sqrt-001",
      expression: "\\sqrt{x}",
      intendedValidity: "valid",
      split: "evaluation-only",
    });
    expectFixtureMatchesSchema(
      schemaById.get("validation-result")!,
      fixtures.validationResults[0]
    );
    expect(fixtures.validationResults[0]).toMatchObject({
      normalizedRecordId: "norm-docs-sqrt-001",
      status: "accepted",
      renderValid: true,
    });
    expectFixtureMatchesSchema(
      schemaById.get("synthetic-generation-task")!,
      fixtures.syntheticTasks[0]
    );
    expect(fixtures.syntheticTasks[0]).toMatchObject({
      id: "task-greek-ambiguous-prefixes",
      providerPolicy: "provider-neutral",
      targetCount: 20,
    });
    expectFixtureMatchesSchema(
      schemaById.get("interaction-event")!,
      fixtures.interactionEvents[0]
    );
    expect(fixtures.interactionEvents[0]).toMatchObject({
      eventType: "suggestion-accepted",
      privacyMode: "local-only",
    });
  });

  it("keeps normalized fixture labels aligned with the Phase 2A taxonomy", () => {
    const domains = new Set(phase2a.domainBuckets.map((bucket) => bucket.id));
    const commandFamilies = new Set(
      phase2a.commandFamilies.map((bucket) => bucket.id)
    );
    const structuralPatterns = new Set(
      phase2a.structuralPatterns.map((bucket) => bucket.id)
    );
    const completionTaskTypes = new Set(
      phase2a.completionTaskTypes.map((bucket) => bucket.id)
    );
    const complexityLevels = new Set(
      phase2a.complexityLevels.map((bucket) => bucket.id)
    );

    for (const record of fixtures.normalizedRecords) {
      expect(
        (record.domains as string[]).every((label) => domains.has(label))
      ).toBe(true);
      expect(
        (record.commandFamilies as string[]).every((label) =>
          commandFamilies.has(label)
        )
      ).toBe(true);
      expect(
        (record.structuralPatterns as string[]).every((label) =>
          structuralPatterns.has(label)
        )
      ).toBe(true);
      expect(
        (record.completionTaskTypes as string[]).every((label) =>
          completionTaskTypes.has(label)
        )
      ).toBe(true);
      expect(complexityLevels.has(record.complexity as string)).toBe(true);
    }
  });
});
