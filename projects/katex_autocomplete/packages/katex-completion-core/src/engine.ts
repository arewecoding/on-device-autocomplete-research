import { KATEX_PROFILE_ENTRIES } from "@arewecoding/katex-language-profile";

import { analyzeFormula } from "./analyzer.js";
import type {
  CompletionCandidate,
  CompletionEngine,
  CompletionOptions,
  CompletionRequest,
  CompletionResponse,
  CompletionSnippet,
  TextRange
} from "./contracts.js";
import { validateFormula } from "./validator.js";

type CandidateDraft = {
  readonly id: string;
  readonly label: string;
  readonly kind: CompletionCandidate["kind"];
  readonly score: number;
  readonly scoreEvidence: CompletionCandidate["scoreEvidence"];
  readonly textEdit: CompletionCandidate["textEdit"];
  readonly snippet?: CompletionSnippet;
  readonly detail: string;
};

const MAX_CANDIDATES = 5;

const applyTextEdit = (
  source: string,
  range: TextRange,
  newText: string
): string => `${source.slice(0, range.start)}${newText}${source.slice(range.end)}`;

const makeCandidate = (
  draft: CandidateDraft
): CompletionCandidate => ({
  ...draft,
  source: "deterministic"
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
      tabStops: [range.start + 2]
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
  const selectedText = request.source.slice(
    request.selection.start,
    request.selection.end
  );
  const selectedCommandPrefix =
    request.selection.start > 0 &&
    request.source[request.selection.start - 1] === "\\" &&
    /^[A-Za-z]+$/.test(selectedText)
      ? `\\${selectedText}`
      : undefined;
  const activeCommandPrefix = analysis.activeCommand ?? selectedCommandPrefix;
  const maxCandidates = request.maxCandidates ?? MAX_CANDIDATES;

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
      const range = analysis.replacementRange;
      const newText = entry.kind === "environment" ? entry.insertText : entry.insertText;
      const snippet =
        entry.snippetTemplate === undefined
          ? undefined
          : {
              template: entry.snippetTemplate,
              tabStops: entry.argumentSlots.map((_, index) => {
                const placeholder = `\${${index + 1}}`;
                return Math.max(0, entry.snippetTemplate!.indexOf(placeholder));
              })
            };

      let draft: CandidateDraft = {
        id: `profile-${entry.kind}-${entry.name}`,
        label: usesSnippet ? entry.insertText : label,
        kind: usesSnippet ? "snippet" : "command",
        score: usesSnippet ? 0.95 : 0.88,
        scoreEvidence: {
          prefixMatch: 1,
          snippetBoost: usesSnippet ? 1 : 0,
          kindWeight: entry.kind === "environment" ? 0.6 : 0.8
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
    .sort(compareCandidates)
    .slice(0, maxCandidates);
};

const filterValidCandidates = (
  request: CompletionRequest,
  candidates: readonly CompletionCandidate[]
): readonly CompletionCandidate[] =>
  candidates.filter((candidate) =>
    validateFormula(
      applyTextEdit(
        request.source,
        candidate.textEdit.range,
        candidate.textEdit.newText
      ),
      request.macros === undefined ? {} : { macros: request.macros }
    ).valid
  );

export const createCompletionEngine = (): CompletionEngine => ({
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

    const validCandidates = filterValidCandidates(request, [
      ...dedupeCandidates(initialCandidates)
    ].sort(compareCandidates)).slice(0, request.maxCandidates ?? MAX_CANDIDATES);

    return {
      requestId: request.requestId,
      documentVersion: request.documentVersion,
      selection: request.selection,
      candidates: validCandidates,
      diagnostics: []
    };
  }
});
