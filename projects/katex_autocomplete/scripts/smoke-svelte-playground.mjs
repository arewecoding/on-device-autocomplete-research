import { createCompletionEngine } from "@arewecoding/katex-completion-core";
import { createLspSession } from "@arewecoding/katex-lsp";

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

  const macroValidation = engine.validate("\\RR", {
    macros: [
      {
        name: "\\RR",
        expansion: "\\mathbb{R}"
      }
    ]
  });

  if (!macroValidation.valid) {
    throw new Error("Standalone Svelte playground smoke check failed for a macro-backed example.");
  }

  const session = createLspSession(engine);
  session.openDocument({
    uri: "file:///smoke.katex",
    version: 1,
    text: "\\frac{\n",
    scope: {
      kind: "document",
      scopeId: "smoke"
    }
  });

  const diagnostics = session.getDiagnostics("file:///smoke.katex");
  if (
    !diagnostics.some((diagnostic) =>
      diagnostic.message.includes("exactly one physical line")
    )
  ) {
    throw new Error("Standalone Svelte playground smoke check failed to surface the single-line LSP diagnostic.");
  }

  process.stdout.write("svelte playground smoke checks passed\n");
};

await main();
