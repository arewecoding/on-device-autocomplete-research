/**
 * Loading in Node, where the `.wasm` cannot be fetched from a `file:` URL.
 *
 * @module
 */
import { readFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { init, initSync, KatexError } from "./index.js";

/**
 * Reads `../wasm/katex_complete_bg.wasm` beside this file and calls `initSync`.
 * If an `init` is still loading, it waits for that one.
 *
 * @throws {KatexError} "notInitialized" if the file cannot be read or loaded.
 */
export async function initNode(): Promise<void> {
  // Not `new URL(..., import.meta.url)`, which Vite rewrites under jsdom.
  const here = dirname(fileURLToPath(import.meta.url));
  const file = join(here, "..", "wasm", "katex_complete_bg.wasm");
  let bytes: Uint8Array<ArrayBuffer>;
  try {
    bytes = await readFile(file);
  } catch (cause) {
    throw new KatexError("notInitialized", `cannot read ${file}`, { cause });
  }
  try {
    initSync(bytes);
  } catch {
    // `init` shares a load under way; if that one fails, load these bytes.
    await init(bytes).catch(() => initSync(bytes));
  }
}
