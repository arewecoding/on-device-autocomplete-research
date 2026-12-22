import { KATEX_PROFILE_ENTRIES } from "@arewecoding/katex-language-profile";

import { analyzeFormula } from "./analyzer.js";
import type {
  AnalysisState,
  CompletionCandidate,
  CompletionEngine,
  CompletionOptions,
  CompletionRequest,
  CompletionResponse,
  CompletionSnippet,
  FormulaRetriever,
  TextRange
} from "./contracts.js";
import { validateFormula } from "./validator.js";

export type CompletionEngineOptions = {
  readonly retriever?: FormulaRetriever;
};

type CandidateDraft = {
  readonly id: string;
  readonly label: string;
  readonly kind: CompletionCandidate["kind"];
  readonly source?: CompletionCandidate["source"];
  readonly score: number;
  readonly scoreEvidence: CompletionCandidate["scoreEvidence"];
  readonly textEdit: CompletionCandidate["textEdit"];
  readonly snippet?: CompletionSnippet;
  readonly detail: string;
};

type CommandResolution = {
  readonly activeCommandPrefix?: string | undefined;
  readonly replacementRange: TextRange;
};

type OpenElement =
  | {
      readonly kind: "group";
      readonly start: number;
      readonly groupKind: "brace" | "bracket";
      readonly introducedByCommand?: string | undefined;
    }
  | {
      readonly kind: "environment";
      readonly start: number;
      readonly name: string;
    };

const MAX_CANDIDATES = 5;

// A command typed out in full (\le, \R) is what the user meant, even when
// longer commands share its prefix.
const EXACT_MATCH_SCORE = 0.97;

// Curated (core) profile entries always outrank generated (extended) ones, so
// the full KaTeX catalog adds reach without burying the common commands.
const profileScore = (isCore: boolean, usesSnippet: boolean): number => {
  if (isCore) {
    return usesSnippet ? 0.95 : 0.88;
  }
  return usesSnippet ? 0.86 : 0.85;
};

const isAsciiLetter = (value: string): boolean => /^[A-Za-z]$/.test(value);

const SPECIAL_COMMAND_ARGUMENT_COUNTS = new Map<string, number>([
  ["\\begin", 1],
  ["\\end", 1]
]);

const COMMAND_ARGUMENT_COUNTS = new Map(
  KATEX_PROFILE_ENTRIES.filter((entry) => entry.kind === "command").map((entry) => [
    entry.name,
    entry.argumentSlots.length
  ])
);

const getExpectedArgumentCount = (commandName: string): number =>
  COMMAND_ARGUMENT_COUNTS.get(commandName) ??
  SPECIAL_COMMAND_ARGUMENT_COUNTS.get(commandName) ??
  0;

const countPrecedingBackslashes = (source: string, index: number): number => {
  let count = 0;
  let pos = index - 1;
  while (pos >= 0 && source[pos] === "\\") {
    count += 1;
    pos -= 1;
  }
  return count;
};

const resolveCommandContext = (
  request: CompletionRequest,
  analysis: AnalysisState
): CommandResolution => {
  const { source, selection } = request;

  if (selection.start !== selection.end) {
    const selectedText = source.slice(selection.start, selection.end);

    if (selectedText.startsWith("\\") && /^\\[A-Za-z]+$/.test(selectedText)) {
      const preceding = countPrecedingBackslashes(source, selection.start);
      if (preceding % 2 === 0) {
        return {
          activeCommandPrefix: selectedText,
          replacementRange: {
            start: selection.start,
            end: selection.end
          }
        };
      }
    }

    if (/^[A-Za-z]+$/.test(selectedText)) {
      const preceding = countPrecedingBackslashes(source, selection.start);
      if (preceding % 2 === 1) {
        return {
          activeCommandPrefix: `\\${selectedText}`,
          replacementRange: {
            start: selection.start - 1,
            end: selection.end
          }
        };
      }
    }

    return {
      activeCommandPrefix: undefined,
      replacementRange: analysis.replacementRange
    };
  }

  if (analysis.activeCommandRange !== undefined && analysis.activeCommand !== undefined) {
    const preceding = countPrecedingBackslashes(
      source,
      analysis.activeCommandRange.start
    );
    if (preceding % 2 === 1) {
      return {
        activeCommandPrefix: analysis.activeCommand,
        replacementRange: {
          start: analysis.activeCommandRange.start - 1,
          end: analysis.activeCommandRange.end
        }
      };
    }
  }

  const caret = selection.start;
  let tokenStart = caret;
  let tokenEnd = caret;

  while (tokenStart > 0 && isAsciiLetter(source[tokenStart - 1] ?? "")) {
    tokenStart -= 1;
  }
  while (tokenEnd < source.length && isAsciiLetter(source[tokenEnd] ?? "")) {
    tokenEnd += 1;
  }

  if (tokenStart < tokenEnd && tokenStart > 0) {
    const preceding = countPrecedingBackslashes(source, tokenStart);
    if (preceding % 2 === 1) {
      const commandName = `\\${source.slice(tokenStart, tokenEnd)}`;
      return {
        activeCommandPrefix: commandName,
        replacementRange: {
          start: tokenStart - 1,
          end: tokenEnd
        }
      };
    }
  }

  return {
    activeCommandPrefix: undefined,
    replacementRange: analysis.replacementRange
  };
};

const applyTextEdit = (
  source: string,
  range: TextRange,
  newText: string
): string => `${source.slice(0, range.start)}${newText}${source.slice(range.end)}`;

const makeCandidate = (
  draft: CandidateDraft
): CompletionCandidate => ({
  ...draft,
  source: draft.source ?? "deterministic"
});

const dedupeCandidates = (
  candidates: readonly CompletionCandidate[]
): readonly CompletionCandidate[] => {
  const seen = new Set<string>();
  const unique: CompletionCandidate[] = [];

  for (const candidate of candidates) {
    const key = `${candidate.textEdit.range.start}:${candidate.textEdit.range.end}:${candidate.textEdit.newText}`;
    if (seen.has(key)) {
      continue;
    }
    seen.add(key);
    unique.push(candidate);
  }

  return unique;
};

const withOptionalProperty = <T extends object, K extends string, V>(
  target: T,
  key: K,
  value: V | undefined
): T & Partial<Record<K, V>> =>
  value === undefined
    ? target
    : {
        ...target,
        [key]: value
      };

const compareCandidates = (
  left: CompletionCandidate,
  right: CompletionCandidate
): number => {
  if (left.score !== right.score) {
    return right.score - left.score;
  }

  if (left.label.length !== right.label.length) {
    return left.label.length - right.label.length;
  }

  return left.label.localeCompare(right.label);
};

const makeScriptCandidate = (
  request: CompletionRequest
): CompletionCandidate | undefined => {
  const analysis = analyzeFormula(request.source, request.selection);
  const pendingScript = analysis.pendingScript;
  if (pendingScript === undefined) {
    return undefined;
  }

  const braces = pendingScript.kind === "subscript" ? "_{}" : "^{}";
  const operatorStart = pendingScript.operatorOffset;
  const range = {
    start: operatorStart,
    end: operatorStart + 1
  };

  const draft: CandidateDraft = {
    id: `script-${pendingScript.kind}`,
    label: braces,
    kind: "snippet",
    score: 0.94,
    scoreEvidence: {
      pendingScript: 1,
      structuralFit: 1
    },
    textEdit: {
      range,
      newText: braces
    },
    snippet: {
      template: braces === "_{}" ? "_{${1}}" : "^{${1}}",
      tabStops: [2]
    },
    detail: `Insert a ${pendingScript.kind} placeholder`
  };

  return makeCandidate(draft);
};

const makeSelectionWrapCandidate = (
  request: CompletionRequest
): CompletionCandidate | undefined => {
  if (request.selection.start === request.selection.end) {
    return undefined;
  }

  const selected = request.source.slice(request.selection.start, request.selection.end);
  if (selected.length === 0) {
    return undefined;
  }

  return makeCandidate({
    id: "wrap-parentheses",
    label: `(${selected})`,
    kind: "snippet",
    score: 0.68,
    scoreEvidence: {
      explicitSelection: 1,
      safeWrapper: 0.8
    },
    textEdit: {
      range: request.selection,
      newText: `(${selected})`
    },
    detail: "Wrap the selected expression in parentheses"
  });
};

const makeProfileCandidates = (
  request: CompletionRequest
): readonly CompletionCandidate[] => {
  const analysis = analyzeFormula(request.source, request.selection);
  const { activeCommandPrefix, replacementRange } = resolveCommandContext(
    request,
    analysis
  );

  if (activeCommandPrefix === undefined || activeCommandPrefix.length < 2) {
    return [];
  }

  const prefixBody = activeCommandPrefix.slice(1).toLowerCase();
  const matches = KATEX_PROFILE_ENTRIES.filter((entry) => {
    if (!entry.completionEligible) {
      return false;
    }
    if (entry.kind === "environment") {
      return entry.name.toLowerCase().startsWith(prefixBody);
    }
    return entry.name.slice(1).toLowerCase().startsWith(prefixBody);
  });

  return matches
    .map((entry) => {
      const label = entry.kind === "environment" ? `\\begin{${entry.name}}` : entry.name;
      const usesSnippet = entry.snippetTemplate !== undefined;
      const range = replacementRange;
      const newText = entry.insertText;
      const snippet =
        entry.snippetTemplate === undefined
          ? undefined
          : {
              template: entry.snippetTemplate,
              tabStops: entry.argumentSlots.map((_, index) => {
                const placeholder = `\${${index + 1}}`;
                const templateUpToPlaceholder = entry.snippetTemplate!.slice(
                  0,
                  Math.max(0, entry.snippetTemplate!.indexOf(placeholder))
                );
                const strippedUpToPlaceholder = templateUpToPlaceholder.replace(
                  /\$\{\d+\}/g,
                  ""
                );
                return strippedUpToPlaceholder.length;
              })
            };

      const isCore = entry.tier === "core";
      const isExactMatch = entry.kind === "command" && entry.name === activeCommandPrefix;
      let draft: CandidateDraft = {
        id: `profile-${entry.kind}-${entry.name}`,
        label: usesSnippet ? entry.insertText : label,
        kind: usesSnippet ? "snippet" : "command",
        score: isExactMatch ? EXACT_MATCH_SCORE : profileScore(isCore, usesSnippet),
        scoreEvidence: {
          prefixMatch: 1,
          snippetBoost: usesSnippet ? 1 : 0,
          kindWeight: entry.kind === "environment" ? 0.6 : 0.8,
          coreTier: isCore ? 1 : 0,
          exactMatch: isExactMatch ? 1 : 0
        },
        textEdit: {
          range,
          newText
        },
        detail:
          entry.kind === "environment"
            ? `Insert the ${entry.name} environment template`
            : `Complete the supported ${entry.name} command`
      };
      draft = withOptionalProperty(draft, "snippet", snippet);

      return makeCandidate(draft);
    })
    .sort(compareCandidates);
};

type TrackedCommand = {
  readonly name: string;
  readonly expectedArgumentCount: number;
  completedArgumentCount: number;
  pendingGroupDepth: number;
};

const trackCommandContexts = (
  source: string
): {
  contexts: TrackedCommand[];
  openBraceContextIndices: (number | null)[];
} => {
  const contexts: TrackedCommand[] = [];
  const openBraceContextIndices: (number | null)[] = [];

  for (let i = 0; i < source.length; i += 1) {
    const char = source[i];
    if (char === "\\") {
      const nextChar = source[i + 1] ?? "";
      if (nextChar === "\\") {
        i += 1;
        continue;
      }
      let body = "";
      let lookahead = i + 1;
      while (lookahead < source.length && isAsciiLetter(source[lookahead] ?? "")) {
        body += source[lookahead];
        lookahead += 1;
      }
      if (body.length === 0 && nextChar.length > 0) {
        body = nextChar;
        lookahead += 1;
      }
      const commandName = `\\${body}`;
      const expected = getExpectedArgumentCount(commandName);
      if (expected > 0) {
        contexts.push({
          name: commandName,
          expectedArgumentCount: expected,
          completedArgumentCount: 0,
          pendingGroupDepth: 0
        });
      }
      i = Math.max(i, lookahead - 1);
      continue;
    }

    if (char === "{") {
      let assignableIndex: number | null = null;
      for (let c = contexts.length - 1; c >= 0; c -= 1) {
        const ctx = contexts[c];
        if (
          ctx !== undefined &&
          ctx.pendingGroupDepth === 0 &&
          ctx.completedArgumentCount < ctx.expectedArgumentCount
        ) {
          assignableIndex = c;
          break;
        }
      }

      if (assignableIndex !== null) {
        const ctx = contexts[assignableIndex]!;
        ctx.completedArgumentCount += 1;
        ctx.pendingGroupDepth += 1;
        openBraceContextIndices.push(assignableIndex);
      } else {
        openBraceContextIndices.push(null);
      }
      continue;
    }

    if (char === "}") {
      const contextIndex = openBraceContextIndices.pop();
      if (contextIndex !== undefined && contextIndex !== null) {
        const ctx = contexts[contextIndex];
        if (ctx !== undefined) {
          ctx.pendingGroupDepth = Math.max(0, ctx.pendingGroupDepth - 1);
        }
      }
      continue;
    }
  }

  return { contexts, openBraceContextIndices };
};

const buildHypotheticalClosures = (hypotheticalSource: string): string => {
  const analysis = analyzeFormula(hypotheticalSource, {
    start: hypotheticalSource.length,
    end: hypotheticalSource.length
  });

  let suffix = "";
  if (analysis.pendingScript !== undefined) {
    suffix += "{}";
  }

  const { contexts, openBraceContextIndices } = trackCommandContexts(hypotheticalSource);

  const openElements: OpenElement[] = [
    ...analysis.openGroups.map((group) => ({
      kind: "group" as const,
      start: group.start,
      groupKind: group.kind,
      introducedByCommand: group.introducedByCommand
    })),
    ...analysis.environmentStack.map((env) => ({
      kind: "environment" as const,
      start: env.start,
      name: env.name
    }))
  ];

  openElements.sort((a, b) => b.start - a.start);

  for (const element of openElements) {
    if (element.kind === "group") {
      if (element.groupKind === "bracket") {
        suffix += "]";
      } else {
        suffix += "}";
        const contextIndex = openBraceContextIndices.pop();
        if (contextIndex !== undefined && contextIndex !== null) {
          const ctx = contexts[contextIndex];
          if (ctx !== undefined) {
            ctx.pendingGroupDepth = Math.max(0, ctx.pendingGroupDepth - 1);
            if (ctx.pendingGroupDepth === 0) {
              const needed = Math.max(
                0,
                ctx.expectedArgumentCount - ctx.completedArgumentCount
              );
              if (needed > 0) {
                suffix += "{}".repeat(needed);
                ctx.completedArgumentCount += needed;
              }
            }
          }
        }
      }
    } else {
      suffix += ` \\end{${element.name}}`;
    }
  }

  for (let c = contexts.length - 1; c >= 0; c -= 1) {
    const ctx = contexts[c];
    if (ctx !== undefined && ctx.pendingGroupDepth === 0) {
      const needed = Math.max(
        0,
        ctx.expectedArgumentCount - ctx.completedArgumentCount
      );
      if (needed > 0) {
        suffix += "{}".repeat(needed);
        ctx.completedArgumentCount += needed;
      }
    }
  }

  let closedSource = `${hypotheticalSource}${suffix}`;

  for (let pass = 0; pass < 3; pass += 1) {
    const result = validateFormula(closedSource);
    if (result.valid) {
      break;
    }
    const isMissingArg = result.diagnostics.some(
      (diag) =>
        diag.code === "katex-parse-error" &&
        (diag.message.includes("Unexpected end of input in a macro argument") ||
          diag.message.includes("expected '}' at end of input"))
    );
    if (isMissingArg) {
      closedSource += "{}";
    } else {
      break;
    }
  }

  return closedSource;
};

const isHypotheticallyValid = (
  hypotheticalSource: string,
  request: CompletionRequest
): boolean => {
  const validationOptions =
    request.macros === undefined ? {} : { macros: request.macros };
  if (validateFormula(hypotheticalSource, validationOptions).valid) {
    return true;
  }

  let closedSource = buildHypotheticalClosures(hypotheticalSource);
  if (closedSource !== hypotheticalSource) {
    if (validateFormula(closedSource, validationOptions).valid) {
      return true;
    }
  }

  for (let pass = 0; pass < 3; pass += 1) {
    const result = validateFormula(closedSource, validationOptions);
    if (result.valid) {
      return true;
    }
    const isMissingArg = result.diagnostics.some(
      (diag) =>
        diag.code === "katex-parse-error" &&
        (diag.message.includes("Unexpected end of input in a macro argument") ||
          diag.message.includes("expected '}' at end of input"))
    );
    if (isMissingArg) {
      closedSource += "{}";
    } else {
      break;
    }
  }

  return validateFormula(closedSource, validationOptions).valid;
};

const makeRetrievalCandidates = async (
  request: CompletionRequest,
  retriever: FormulaRetriever | undefined
): Promise<readonly CompletionCandidate[]> => {
  if (retriever === undefined) {
    return [];
  }

  const analysis = analyzeFormula(request.source, request.selection);
  const { activeCommandPrefix, replacementRange } = resolveCommandContext(
    request,
    analysis
  );

  const prefixText =
    activeCommandPrefix ??
    request.source.slice(replacementRange.start, replacementRange.end);

  if (prefixText.trim().length === 0) {
    return [];
  }

  const hits = await retriever.search({
    scope: request.scope,
    prefix: prefixText,
    source: request.source,
    limit: request.maxCandidates ?? MAX_CANDIDATES
  });

  const matchingHits = hits.filter((hit) => (hit.evidence.prefix ?? 0) > 0);

  return matchingHits.map((hit) =>
    makeCandidate({
      id: `memory-${hit.record.id}`,
      label: hit.record.label ?? hit.record.source,
      kind: hit.record.kind,
      source: "memory",
      score: Number(Math.min(0.93, 0.55 + hit.score * 0.4).toFixed(4)),
      scoreEvidence: hit.evidence,
      textEdit: {
        range: replacementRange,
        newText: hit.record.source
      },
      detail:
        hit.record.label !== undefined
          ? `Reuse remembered ${hit.record.kind}: ${hit.record.label}`
          : `Reuse remembered ${hit.record.kind} from ${hit.record.scope.kind}`
    })
  );
};

// Validates in rank order and stops once `limit` candidates pass, so a large
// prefix match (\s matches ~100 commands) costs only as many KaTeX renders as
// it takes to fill the list, and valid lower-ranked candidates are never cut
// before validation.
const takeValidCandidates = (
  request: CompletionRequest,
  candidates: readonly CompletionCandidate[],
  limit: number
): readonly CompletionCandidate[] => {
  const valid: CompletionCandidate[] = [];
  for (const candidate of candidates) {
    if (valid.length >= limit) {
      break;
    }
    if (
      isHypotheticallyValid(
        applyTextEdit(request.source, candidate.textEdit.range, candidate.textEdit.newText),
        request
      )
    ) {
      valid.push(candidate);
    }
  }
  return valid;
};

export const createCompletionEngine = (
  engineOptions: CompletionEngineOptions = {}
): CompletionEngine => ({
  analyze: analyzeFormula,
  validate: validateFormula,
  async complete(
    request: CompletionRequest,
    options: CompletionOptions = {}
  ): Promise<CompletionResponse> {
    if (options.signal?.aborted === true) {
      throw new Error("Completion request aborted.");
    }

    const initialCandidates: CompletionCandidate[] = [];
    const selectionCandidate = makeSelectionWrapCandidate(request);
    if (selectionCandidate !== undefined) {
      initialCandidates.push(selectionCandidate);
    }

    const scriptCandidate = makeScriptCandidate(request);
    if (scriptCandidate !== undefined) {
      initialCandidates.push(scriptCandidate);
    }

    initialCandidates.push(...makeProfileCandidates(request));
    initialCandidates.push(
      ...(await makeRetrievalCandidates(request, engineOptions.retriever))
    );

    const validCandidates = takeValidCandidates(
      request,
      [...dedupeCandidates(initialCandidates)].sort(compareCandidates),
      request.maxCandidates ?? MAX_CANDIDATES
    );

    return {
      requestId: request.requestId,
      documentVersion: request.documentVersion,
      selection: request.selection,
      candidates: validCandidates,
      diagnostics: []
    };
  }
});
