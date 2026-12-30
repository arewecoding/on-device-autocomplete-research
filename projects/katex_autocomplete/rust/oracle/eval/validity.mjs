// Asks the real KaTeX about edited prefixes that our grammar has closed
// (docs/rust-release-design.md, section 4.5). `katex-eval score` writes the
// work list; a text is invalid if KaTeX rejects it under either strictness
// setting. It runs in worker threads, as completion-check.mjs does.
import { availableParallelism } from "node:os";
import { Worker, isMainThread, parentPort } from "node:worker_threads";

import katex from "katex";

import { SETTINGS, parseStrict } from "../strict.mjs";

/** The version of the KaTeX that judges. */
export const KATEX_VERSION = katex.version;

const STRICT = SETTINGS.map(
  (setting) => parseStrict([`--strict=${setting}`]).strict,
);

/** Why KaTeX refuses the source, or null. */
function refusal({ text, display }) {
  for (const strict of STRICT) {
    try {
      katex.renderToString(text, {
        displayMode: display,
        strict,
        throwOnError: true,
        trust: false,
      });
    } catch (error) {
      return error.message;
    }
  }
  return null;
}

if (!isMainThread) {
  // KaTeX warns and prints (\message) through the console.
  console.log = console.warn = console.error = () => {};
  parentPort.on("message", (items) =>
    parentPort.postMessage(items.map(refusal)),
  );
}

/**
 * Judges a list of `{text, display}` items. Returns the refused ones, each
 * with KaTeX's `reason`, in the order of the list.
 */
export async function judge(items) {
  const size = Math.max(1, Math.min(availableParallelism() - 2, 8));
  const share = Math.ceil(items.length / size);
  const chunks = [];
  for (let at = 0; at < items.length; at += share) {
    chunks.push(items.slice(at, at + share));
  }
  const reasons = await Promise.all(
    chunks.map(
      (chunk) =>
        new Promise((resolve, reject) => {
          const worker = new Worker(new URL(import.meta.url));
          worker.on("error", reject);
          worker.on("exit", (code) =>
            reject(new Error(`a KaTeX worker ended with ${code}`)),
          );
          worker.on("message", (result) => {
            resolve(result);
            void worker.terminate();
          });
          worker.postMessage(chunk);
        }),
    ),
  );
  return reasons
    .flat()
    .flatMap((reason, index) =>
      reason === null ? [] : [{ ...items[index], reason }],
    );
}
