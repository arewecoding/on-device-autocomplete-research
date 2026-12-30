// @ts-check
// Development client for katex-lsp (docs/rust-lsp-design.md, section 15.1).
"use strict";

const fs = require("node:fs");
const path = require("node:path");
const vscode = require("vscode");
const { LanguageClient } = require("vscode-languageclient/node");

const BINARY = process.platform === "win32" ? "katex-lsp.exe" : "katex-lsp";
const SERVER_KEYS = [
  "strictness",
  "definitions",
  "macros",
  "maxCandidates",
  "diagnostics.enable",
  "diagnostics.delay",
  "markdown.mathFences",
  "markdown.brackets",
  "latex.harvestMacros",
  "logLevel",
];

/** @type {LanguageClient | undefined} */
let client;
/** The server path and settings the client was last given. */
let applied = "";
/** Starts and restarts, one after another. */
let queue = Promise.resolve();

/** The `katex.*` settings as the object of design section 11. */
function serverSettings() {
  const config = vscode.workspace.getConfiguration("katex");
  /** @type {Record<string, any>} */
  const settings = {};
  for (const key of SERVER_KEYS) {
    const [group, name] = key.split(".");
    if (name === undefined) settings[group] = config.get(key);
    else (settings[group] ??= {})[name] = config.get(key);
  }
  // The preview's macros too, so that squiggles agree with it; katex.macros wins.
  const preview = vscode.workspace
    .getConfiguration("markdown.math")
    .get("macros");
  settings.macros = { ...(preview ?? {}), ...(settings.macros ?? {}) };
  return settings;
}

/**
 * First hit wins: the setting, KATEX_LSP_PATH, this repository's build, PATH.
 * @param {string} extensionPath
 * @returns {string | undefined}
 */
function serverPath(extensionPath) {
  const set = vscode.workspace
    .getConfiguration("katex")
    .get("server.path", "")
    .trim();
  const chosen = set || process.env.KATEX_LSP_PATH;
  if (chosen) return chosen;
  const builds = ["release", "debug"].map((profile) =>
    path.resolve(extensionPath, "../../rust/target", profile, BINARY),
  );
  const onPath = (process.env.PATH ?? "")
    .split(path.delimiter)
    .filter(Boolean)
    .map((folder) => path.join(folder, BINARY));
  return [...builds, ...onPath].find((file) => fs.existsSync(file));
}

/** Starts the client, or restarts it if its path or settings changed. @param {string} extensionPath */
async function apply(extensionPath) {
  const command = serverPath(extensionPath);
  const next = JSON.stringify([command, serverSettings()]);
  if (next === applied && client?.isRunning()) return;
  applied = next;
  if (client?.isRunning() && command !== undefined) {
    serverOptions.command = command;
    await client.restart(); // reads the command and initializationOptions again
    return;
  }
  await stop();
  if (command === undefined) {
    void vscode.window.showErrorMessage(
      "katex-lsp was not found. Run `cargo build --release -p katex-complete-lsp` in the rust folder, or set katex.server.path.",
    );
    return;
  }
  serverOptions.command = command;
  // The id `katex` makes the client read `katex.trace.server`.
  client = new LanguageClient("katex", "KaTeX", serverOptions, {
    documentSelector: ["markdown", "latex", "tex"].map((language) => ({
      language,
    })),
    initializationOptions: serverSettings,
  });
  await client.start();
}

/** No `transport`, so no `--stdio` is appended. Server stderr goes to the output channel. */
const serverOptions = { command: "" };

async function stop() {
  const old = client;
  client = undefined;
  // Disposing a client that failed to start rejects.
  await old?.dispose().catch(() => {});
}

/** @param {vscode.ExtensionContext} context */
function activate(context) {
  const schedule = () => {
    queue = queue
      .then(() => apply(context.extensionPath))
      .catch((error) => {
        console.error("katex-lsp:", error);
      });
  };
  context.subscriptions.push(
    vscode.workspace.onDidChangeConfiguration((event) => {
      if (
        event.affectsConfiguration("katex") ||
        event.affectsConfiguration("markdown.math.macros")
      ) {
        schedule();
      }
    }),
  );
  schedule();
  // For the smoke test.
  return { serverPath: () => serverOptions.command };
}

function deactivate() {
  return queue.then(stop);
}

module.exports = { activate, deactivate };
