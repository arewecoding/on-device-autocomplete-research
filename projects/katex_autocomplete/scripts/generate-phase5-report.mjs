import { execFileSync } from "node:child_process";
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const scriptDirectory = dirname(fileURLToPath(import.meta.url));
const workspaceRoot = resolve(scriptDirectory, "..");
const reportDirectory = join(workspaceRoot, "evaluation", "reports");
const jsonReportPath = join(reportDirectory, "phase-5-baseline.json");
const markdownReportPath = join(reportDirectory, "phase-5-baseline.md");
const completionFixturePath = join(
  workspaceRoot,
  "evaluation",
  "completion-fixtures.json"
);
const retrievalFixturePath = join(
  workspaceRoot,
  "evaluation",
  "retrieval-fixtures.json"
);

const ensureBuildArtifacts = () => {
  execFileSync(
    process.execPath,
    // Only what is imported below: the whole workspace would need the built
    // .wasm, and so Rust, to lint. `--force`, because `tsc -b` trusts its
    // tsbuildinfo and does not emit a deleted dist/ again.
    [
      "./node_modules/typescript/bin/tsc",
      "-b",
      "--force",
      "packages/katex-completion-core",
      "--pretty",
      "false"
    ],
    {
      cwd: workspaceRoot,
      stdio: "pipe"
    }
  );
};

const readJson = (path) => JSON.parse(readFileSync(path, "utf8"));

const stringifyJson = (value) => `${JSON.stringify(value, null, 2)}\n`;

const buildMarkdown = (report) => {
  const completion = report.completion;
  const retrieval = report.retrieval;

  return `# Phase 5 Baseline Report

Status: checked-in local baseline for the standalone KaTeX completion engine

## Completion metrics

| Metric | Value |
|---|---:|
| sample size | ${completion.sampleSize} |
| coverage | ${completion.coverage} |
| abstention rate | ${completion.abstentionRate} |
| valid rate | ${completion.validRate} |
| MRR | ${completion.mrr} |
| recall@1 | ${completion.recallAt1} |
| recall@3 | ${completion.recallAt3} |
| recall@5 | ${completion.recallAt5} |
| average keystrokes saved | ${completion.averageKeystrokesSaved} |

## Retrieval metrics

| Metric | Value |
|---|---:|
| sample size | ${retrieval.sampleSize} |
| MRR | ${retrieval.mrr} |
| recall@1 | ${retrieval.recallAt1} |
| recall@3 | ${retrieval.recallAt3} |
| recall@5 | ${retrieval.recallAt5} |

## Fixture inventory

- completion fixtures: ${report.fixtureInventory.completion}
- retrieval records: ${report.fixtureInventory.retrievalRecords}
- retrieval queries: ${report.fixtureInventory.retrievalQueries}

## Notes

- This baseline is deterministic and generated from checked-in fixtures.
- It measures the current non-neural engine only.
- The numbers are useful as regression guards, not as a claim of production readiness.
`;
};

const main = async () => {
  ensureBuildArtifacts();

  const coreModule = await import(
    pathToFileURL(
      join(
        workspaceRoot,
        "packages",
        "katex-completion-core",
        "dist",
        "index.js"
      )
    ).href
  );

  const completionFixtures = readJson(completionFixturePath);
  const retrievalFixtures = readJson(retrievalFixturePath);

  const engine = coreModule.createCompletionEngine();
  const store = new coreModule.InMemoryFormulaStore();

  for (const record of retrievalFixtures.records) {
    await store.upsert(record);
  }

  const retriever = new coreModule.InMemoryFormulaRetriever(store);
  await retriever.rebuild(coreModule.loadRetrievalRecords(store.values()));

  const completion = await coreModule.evaluateCompletionFixtures(
    engine,
    completionFixtures
  );
  const retrieval = await coreModule.evaluateRetrievalFixtures(
    retriever,
    retrievalFixtures.queries
  );

  const report = {
    phase: "phase-5-evaluation",
    workspace: "@arewecoding/katex-autocomplete-workspace",
    engine: "deterministic-nonneural-baseline",
    completion,
    retrieval,
    fixtureInventory: {
      completion: completionFixtures.length,
      retrievalRecords: retrievalFixtures.records.length,
      retrievalQueries: retrievalFixtures.queries.length
    }
  };

  const jsonOutput = stringifyJson(report);
  const markdownOutput = buildMarkdown(report);

  if (process.argv.includes("--check")) {
    // Checkouts with core.autocrlf have CRLF line endings.
    const readReport = (path) =>
      readFileSync(path, "utf8").replace(/\r\n/g, "\n");
    const currentJson = readReport(jsonReportPath);
    const currentMarkdown = readReport(markdownReportPath);
    const matches =
      currentJson === jsonOutput && currentMarkdown === markdownOutput;

    if (!matches) {
      console.error("phase 5 baseline report is out of date");
      process.exitCode = 1;
    }
    return;
  }

  mkdirSync(reportDirectory, { recursive: true });
  writeFileSync(jsonReportPath, jsonOutput);
  writeFileSync(markdownReportPath, markdownOutput);
};

await main();
