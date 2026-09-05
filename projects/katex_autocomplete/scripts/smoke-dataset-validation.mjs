import { readFileSync } from "node:fs";

import { createDatasetValidationPipeline } from "@arewecoding/katex-completion-core";

const fixtureBundle = JSON.parse(
  readFileSync("data/phase-2c/validation-fixtures.json", "utf8")
);

const pipeline = createDatasetValidationPipeline({
  validatedAt: "2026-09-06T00:00:00.000Z"
});

const results = fixtureBundle.records.map((record) => pipeline.validate(record));

const acceptedSqrt = results.find(
  (result) => result.normalizedRecordId === "norm-phase2c-sqrt-001"
);
if (acceptedSqrt?.status !== "accepted" || !acceptedSqrt.renderValid) {
  throw new Error("Dataset validation smoke check failed to accept \\sqrt{x}.");
}

const rejectedOverline = results.find(
  (result) => result.normalizedRecordId === "norm-phase2c-overline-001"
);
if (
  rejectedOverline?.status !== "rejected" ||
  !rejectedOverline.rejectionReasons.includes("unsupported-katex-command")
) {
  throw new Error(
    "Dataset validation smoke check failed to reject the unsupported profile command."
  );
}

process.stdout.write("dataset validation smoke checks passed\n");
