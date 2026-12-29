import { execFileSync } from "node:child_process";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

const scriptDirectory = dirname(fileURLToPath(import.meta.url));
const workspaceRoot = resolve(scriptDirectory, "..");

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
      "packages/katex-completion-cli",
      "packages/katex-lsp",
      "--pretty",
      "false"
    ],
    {
      cwd: workspaceRoot,
      stdio: "pipe"
    }
  );
};

const importDist = async (packageName) =>
  import(
    pathToFileURL(join(workspaceRoot, "packages", packageName, "dist", "index.js")).href
  );

const fail = (message) => {
  throw new Error(message);
};

const main = async () => {
  ensureBuildArtifacts();

  const cliModule = await importDist("katex-completion-cli");
  const lspModule = await importDist("katex-lsp");

  const stdout = [];
  const stderr = [];
  const cliExitCode = await cliModule.runCli(
    ["complete", "--source", "\\sq", "--cursor", "3", "--json"],
    {
      stdout: (text) => stdout.push(text),
      stderr: (text) => stderr.push(text)
    }
  );

  if (cliExitCode !== 0) {
    fail(`CLI smoke test failed with exit code ${cliExitCode}: ${stderr.join("\n")}`);
  }

  const cliPayload = JSON.parse(stdout[0] ?? "{}");
  if (cliPayload.candidates?.[0]?.textEdit?.newText !== "\\sqrt{}") {
    fail("CLI smoke test did not emit the expected \\sqrt{} completion.");
  }

  const session = lspModule.createLspSession();
  session.openDocument({
    uri: "file:///smoke.katex",
    version: 1,
    text: "\\sq",
    scope: {
      kind: "document",
      scopeId: "smoke"
    }
  });

  const completion = await session.getCompletion("file:///smoke.katex", {
    line: 0,
    character: 3
  });

  if (completion.items[0]?.textEdit?.newText !== "\\sqrt{}") {
    fail("LSP smoke test did not emit the expected \\sqrt{} completion.");
  }

  process.stdout.write("adapter smoke checks passed\n");
};

await main();
