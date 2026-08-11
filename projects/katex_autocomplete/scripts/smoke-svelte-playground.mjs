import { createCompletionEngine } from "@arewecoding/katex-completion-core";

const engine = createCompletionEngine();

const main = async () => {
  const result = await engine.complete({
    requestId: "smoke-playground",
    documentVersion: 1,
    source: "\\sq",
    selection: {
      start: 3,
      end: 3
    },
    scope: {
      kind: "document",
      scopeId: "smoke"
    },
    maxCandidates: 5
  });

  if (result.candidates[0]?.textEdit.newText !== "\\sqrt{}") {
    throw new Error("Standalone Svelte playground smoke check did not return \\sqrt{}.");
  }

  process.stdout.write("svelte playground smoke checks passed\n");
};

await main();
