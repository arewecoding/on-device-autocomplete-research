import katex from "katex";
import {
  KATEX_BLOCKED_PROFILE_ENTRIES,
  KATEX_VALIDATION_POLICY
} from "@arewecoding/katex-language-profile";

import type {
  CompletionDiagnostic,
  HostMacro,
  ValidationOptions,
  ValidationResult
} from "./contracts.js";

const MAX_SOURCE_LENGTH = KATEX_VALIDATION_POLICY.maxSourceLength;
const BLOCKED_ENTRY_NAMES = KATEX_BLOCKED_PROFILE_ENTRIES.map((entry) => entry.name);

const makeDiagnostic = (
  message: string,
  code: string,
  sourceLength: number
): CompletionDiagnostic => ({
  severity: "error",
  message,
  code,
  range: {
    start: 0,
    end: sourceLength
  }
});

const containsBlockedCommand = (source: string): string | undefined =>
  BLOCKED_ENTRY_NAMES.find((name) => {
    const escaped = name.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
    return new RegExp(`${escaped}(?![A-Za-z])`).test(source);
  });

const validateMacros = (macros: readonly HostMacro[] | undefined): CompletionDiagnostic[] => {
  if (macros === undefined || macros.length === 0) {
    return [];
  }

  const diagnostics: CompletionDiagnostic[] = [];

  for (const macro of macros) {
    if (!macro.name.startsWith("\\")) {
      diagnostics.push(
        makeDiagnostic(
          `Macro name '${macro.name}' must start with a backslash.`,
          "macro-name",
          macro.name.length
        )
      );
    }

    if (macro.expansion.includes("\n")) {
      diagnostics.push(
        makeDiagnostic(
          `Macro '${macro.name}' contains a newline, which is not allowed in the single-line engine.`,
          "macro-newline",
          macro.expansion.length
        )
      );
    }
  }

  return diagnostics;
};

export const validateFormula = (
  source: string,
  options: ValidationOptions = {}
): ValidationResult => {
  const diagnostics: CompletionDiagnostic[] = [];

  if (source.length > MAX_SOURCE_LENGTH) {
    diagnostics.push(
      makeDiagnostic(
        `Formula exceeds the maximum supported length of ${MAX_SOURCE_LENGTH} code units.`,
        "source-too-long",
        source.length
      )
    );
  }

  if (source.includes("\n") || source.includes("\r")) {
    diagnostics.push(
      makeDiagnostic(
        "Formula must stay on a single physical line.",
        "source-newline",
        source.length
      )
    );
  }

  const blockedCommand = containsBlockedCommand(source);
  if (blockedCommand !== undefined) {
    diagnostics.push(
      makeDiagnostic(
        `Formula uses blocked command '${blockedCommand}' under the standalone engine policy.`,
        "blocked-command",
        source.length
      )
    );
  }

  diagnostics.push(...validateMacros(options.macros));

  if (diagnostics.length > 0) {
    return {
      valid: false,
      diagnostics
    };
  }

  try {
    const katexOptions = {
      throwOnError: KATEX_VALIDATION_POLICY.throwOnError,
      trust: KATEX_VALIDATION_POLICY.trust,
      strict: KATEX_VALIDATION_POLICY.strict,
      maxExpand: KATEX_VALIDATION_POLICY.maxExpand,
      maxSize: KATEX_VALIDATION_POLICY.maxSize
    } satisfies Parameters<typeof katex.renderToString>[1];

    const macros =
      options.macros === undefined
        ? undefined
        : Object.fromEntries(
            options.macros.map((macro) => [macro.name, macro.expansion])
          );

    katex.renderToString(
      source,
      macros === undefined
        ? katexOptions
        : {
            ...katexOptions,
            macros
          }
    );

    return {
      valid: true,
      diagnostics: []
    };
  } catch (error) {
    const message = error instanceof Error ? error.message : "Unknown KaTeX validation error.";
    return {
      valid: false,
      diagnostics: [makeDiagnostic(message, "katex-parse-error", source.length)]
    };
  }
};
