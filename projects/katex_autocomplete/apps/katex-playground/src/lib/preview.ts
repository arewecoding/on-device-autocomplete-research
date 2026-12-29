/**
 * The KaTeX preview, set to match what the engine was asked.
 *
 * @module
 */
import katex, { type KatexOptions } from "katex";

export interface PreviewSettings {
  readonly display: "inline" | "display";
  readonly strictness: "default" | "error";
  readonly macros?: readonly {
    readonly name: string;
    readonly expansion: string;
  }[];
}

export interface Preview {
  readonly html: string;
  /** KaTeX's message; `html` then shows it, escaped. */
  readonly error?: string;
}

/** A new object each time: KaTeX writes `\gdef` results into `macros`. */
export const katexOptions = (settings: PreviewSettings): KatexOptions => ({
  displayMode: settings.display === "display",
  // "ignore" accepts the same set as "warn", without the console noise.
  strict: settings.strictness === "error" ? "error" : "ignore",
  maxExpand: 1000,
  trust: false,
  throwOnError: true,
  macros: Object.fromEntries(
    (settings.macros ?? []).map((macro) => [macro.name, macro.expansion])
  )
});

const escapeHtml = (value: string): string =>
  value
    .replace(/&/g, "&amp;")
    .replace(/</g, "&lt;")
    .replace(/>/g, "&gt;")
    .replace(/"/g, "&quot;")
    .replace(/'/g, "&#39;");

export const renderPreview = (
  source: string,
  settings: PreviewSettings
): Preview => {
  try {
    return { html: katex.renderToString(source, katexOptions(settings)) };
  } catch (error) {
    const message = error instanceof Error ? error.message : String(error);

    return { html: `<pre>${escapeHtml(message)}</pre>`, error: message };
  }
};
