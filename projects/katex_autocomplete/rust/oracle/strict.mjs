// The `--strict=error|default` flag of the oracle scripts.

// The KaTeX `strict` option behind each setting. "warn" is KaTeX's default,
// which Lattice renders with.
const OPTIONS = { error: "error", default: "warn" };

/** The names a fixture's `strict` field may take. */
export const SETTINGS = Object.keys(OPTIONS);

/**
 * Splits the arguments into the chosen setting (`error` without a flag), its
 * KaTeX option and the remaining arguments. Exits on a bad flag.
 */
export function parseStrict(args = process.argv.slice(2)) {
  let setting = "error";
  const rest = [];
  for (const argument of args) {
    if (!argument.startsWith("--strict")) {
      rest.push(argument);
      continue;
    }
    setting = argument.slice("--strict=".length);
    if (!argument.startsWith("--strict=") || !Object.hasOwn(OPTIONS, setting)) {
      process.stderr.write(
        `bad flag ${argument}: use --strict=${SETTINGS.join("|")}\n`,
      );
      process.exit(1);
    }
  }
  return { setting, strict: OPTIONS[setting], rest };
}
