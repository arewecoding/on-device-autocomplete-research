import { readFileSync } from "node:fs";

import { ingestFormulaSourceManifest } from "@arewecoding/katex-completion-core";

const manifest = JSON.parse(
  readFileSync("data/phase-2d/source-manifest.json", "utf8")
);

const result = ingestFormulaSourceManifest(manifest, {
  validatedAt: "2026-09-06T00:00:00.000Z"
});

const normalizedExpressionById = new Map(
  result.normalizedRecords.map((record) => [record.id, record.normalizedExpression])
);

const acceptedExpressions = result.validationResults
  .filter((record) => record.status === "accepted")
  .map((record) => normalizedExpressionById.get(record.normalizedRecordId));

const expectedExpressions = ["e^{i\\pi}+1=0", "\\sqrt{x}", "\\frac{a}{b}"];

if (JSON.stringify(acceptedExpressions) !== JSON.stringify(expectedExpressions)) {
  throw new Error(
    `Dataset ingestion smoke check expected ${JSON.stringify(
      expectedExpressions
    )}, got ${JSON.stringify(acceptedExpressions)}.`
  );
}

process.stdout.write(
  `dataset ingestion smoke checks passed (${result.rawRecords.length} raw, ${result.validationResults.length} validated)\n`
);
