// @ts-check
// Runs inside VS Code's extension host.
"use strict";

const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const vscode = require("vscode");

/**
 * Polls until `probe` returns a value.
 * @template T
 * @param {string} what
 * @param {() => T | undefined | Promise<T | undefined>} probe
 * @returns {Promise<T>}
 */
async function waitFor(what, probe) {
  const end = Date.now() + 20_000;
  for (;;) {
    const found = await probe();
    if (found !== undefined) return found;
    if (Date.now() > end) throw new Error(`timed out waiting for ${what}`);
    await new Promise((resolve) => setTimeout(resolve, 100));
  }
}

/** @param {string} name */
async function open(name) {
  const folder = vscode.workspace.workspaceFolders?.[0];
  assert(folder, "a workspace is open");
  const uri = vscode.Uri.joinPath(folder.uri, name);
  const document = await vscode.workspace.openTextDocument(uri);
  await vscode.window.showTextDocument(document);
  return document;
}

/**
 * The server's items at a position: its `sortText` is four digits.
 * @param {vscode.TextDocument} document @param {number} character
 */
async function complete(document, character) {
  const list = await vscode.commands.executeCommand(
    "vscode.executeCompletionItemProvider",
    document.uri,
    new vscode.Position(0, character),
  );
  return /** @type {vscode.CompletionList} */ (list).items
    .filter((item) => /^\d{4}$/.test(item.sortText ?? ""))
    .sort((a, b) => String(a.sortText).localeCompare(String(b.sortText)));
}

/** @param {vscode.CompletionItem} item */
function show(item) {
  const label = typeof item.label === "string" ? item.label : item.label.label;
  const insert =
    item.insertText instanceof vscode.SnippetString
      ? item.insertText.value
      : item.insertText;
  return `${item.sortText} ${label} -> ${JSON.stringify(insert)}`;
}

/** `line:code` of the server's diagnostics, sorted. @param {vscode.Uri} uri */
function diagnostics(uri) {
  return vscode.languages
    .getDiagnostics(uri)
    .filter((item) => item.source === "katex")
    .map((item) => `${item.range.start.line}:${String(item.code)}`)
    .sort();
}

/**
 * Waits for exactly these diagnostics.
 * @param {vscode.Uri} uri @param {string[]} expected
 */
async function expectDiagnostics(uri, expected) {
  try {
    await waitFor("diagnostics", () =>
      diagnostics(uri).join() === expected.join() ? true : undefined,
    );
  } catch {
    assert.deepEqual(diagnostics(uri), expected);
  }
  console.log(
    `diagnostics ${path.basename(uri.fsPath)}: ${expected.join(", ")}`,
  );
  for (const item of vscode.languages.getDiagnostics(uri)) {
    console.log(
      `  ${item.range.start.line}:${item.range.start.character}-${item.range.end.character} ${item.message}`,
    );
  }
}

/** @param {vscode.TextDocument} document */
async function expectFraction(document) {
  const items = await waitFor("completion", async () => {
    const found = await complete(document, "A formula: $\\fr".length);
    return found.length > 0 ? found : undefined;
  });
  console.log(
    `completion ${path.basename(document.fileName)} (${document.languageId}) after $\\fr:`,
  );
  for (const item of items) console.log(`  ${show(item)}`);
  assert.equal(items[0].sortText, "0000");
  assert.equal(
    typeof items[0].label === "string" ? items[0].label : items[0].label.label,
    "\\frac",
  );
}

exports.run = async function run() {
  console.log(`VS Code ${vscode.version}`);
  const extension = vscode.extensions.getExtension("local.katex-lsp-dev");
  assert(extension, "the extension is installed");

  const markdown = await open("smoke.md");
  await waitFor("activation on markdown", () =>
    extension.isActive ? true : undefined,
  );
  await expectFraction(markdown);
  console.log(`server: ${extension.exports.serverPath()}`);
  // Line 4 holds both macros: nothing there is flagged.
  await expectDiagnostics(markdown.uri, ["2:unclosed"]);

  const latex = await open("smoke.tex");
  await expectFraction(latex);
  await expectDiagnostics(latex.uri, ["2:unclosed"]);

  const afterBackslash = "A formula: $\\".length;
  const before = (await complete(markdown, afterBackslash)).length;
  assert(before > 2, `expected more than 2 items, got ${before}`);
  const katex = vscode.workspace.getConfiguration("katex");
  const workspace = vscode.ConfigurationTarget.Workspace;
  await katex.update("maxCandidates", 2, workspace);
  await waitFor("two items after maxCandidates: 2", async () =>
    (await complete(markdown, afterBackslash)).length === 2 ? true : undefined,
  );
  console.log(`maxCandidates 2: ${before} items became 2`);

  await katex.update("macros", undefined, workspace);
  await expectDiagnostics(markdown.uri, ["2:unclosed", "4:unknownCommand"]);
  await vscode.workspace
    .getConfiguration("markdown.math")
    .update("macros", undefined, workspace);
  await expectDiagnostics(markdown.uri, [
    "2:unclosed",
    "4:unknownCommand",
    "4:unknownCommand",
  ]);

  // A copy of the binary in the workspace stands for another server.
  const first = extension.exports.serverPath();
  const copy = vscode.Uri.joinPath(
    markdown.uri,
    "..",
    path.basename(first),
  ).fsPath;
  fs.copyFileSync(first, copy);
  await katex.update("server.path", copy, workspace);
  await waitFor("the server at katex.server.path", () =>
    extension.exports.serverPath() === copy ? true : undefined,
  );
  await expectFraction(markdown);
  console.log(`katex.server.path: now ${copy}`);
  console.log("smoke test passed");
};
