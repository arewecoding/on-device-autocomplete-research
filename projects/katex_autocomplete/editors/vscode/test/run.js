// @ts-check
// Local smoke test (design 15.1): `npm test`. It uses the installed VS Code
// and never downloads one. Build the server first.
"use strict";

const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { runTests } = require("@vscode/test-electron");

const vscodeExecutablePath =
  process.env.KATEX_VSCODE_PATH ??
  path.join(
    process.env.LOCALAPPDATA ?? "",
    "Programs",
    "Microsoft VS Code",
    "Code.exe",
  );

/** Synthetic files; suite.js relies on the line numbers. */
const FILES = {
  "smoke.md": "A formula: $\\fr\n\n$\\frac{a}{b$\n\n$\\RR$ and $\\NN$\n",
  "smoke.tex": "A formula: $\\fr\n\n$\\frac{a}{b$\n",
  ".vscode/settings.json": JSON.stringify(
    {
      "katex.macros": { "\\RR": "\\mathbb{R}" },
      "markdown.math.macros": { "\\NN": "\\mathbb{N}" },
      "katex.diagnostics.delay": 0,
    },
    null,
    2,
  ),
};

async function main() {
  // Without this check the runner would download VS Code.
  if (!fs.existsSync(vscodeExecutablePath)) {
    throw new Error(
      `VS Code not found at ${vscodeExecutablePath}; set KATEX_VSCODE_PATH`,
    );
  }
  // Set when this runs from VS Code's own terminal; Code.exe would act as Node.
  delete process.env.ELECTRON_RUN_AS_NODE;
  const scratch = fs.mkdtempSync(path.join(os.tmpdir(), "katex-smoke-"));
  const workspace = path.join(scratch, "workspace");
  for (const [name, text] of Object.entries(FILES)) {
    const file = path.join(workspace, name);
    fs.mkdirSync(path.dirname(file), { recursive: true });
    fs.writeFileSync(file, text);
  }
  try {
    await runTests({
      vscodeExecutablePath,
      extensionDevelopmentPath: path.resolve(__dirname, ".."),
      extensionTestsPath: path.resolve(__dirname, "suite.js"),
      launchArgs: [
        workspace,
        `--user-data-dir=${path.join(scratch, "user-data")}`,
        `--extensions-dir=${path.join(scratch, "extensions")}`,
        "--disable-extensions",
        "--disable-telemetry",
      ],
    });
  } finally {
    try {
      fs.rmSync(scratch, {
        recursive: true,
        force: true,
        maxRetries: 10,
        retryDelay: 200,
      });
    } catch {
      console.warn(`could not remove ${scratch}`);
    }
  }
}

main().catch((error) => {
  console.error(error);
  process.exit(1);
});
