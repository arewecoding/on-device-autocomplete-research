import { KATEX_PROFILE_ENTRIES } from "@arewecoding/katex-language-profile";

import type {
  AnalysisState,
  AnalyzerMode,
  ArgumentExpectation,
  EnvironmentState,
  GroupState,
  PendingScriptState,
  TextRange,
  TextSelection
} from "./contracts.js";

const MAX_ANALYZED_SOURCE_LENGTH = 4096;
const HALF_WINDOW = MAX_ANALYZED_SOURCE_LENGTH / 2;
const TEXT_MODE_COMMANDS = new Set(["\\text"]);
const SPECIAL_COMMAND_ARGUMENT_COUNTS = new Map<string, number>([
  ["\\begin", 1],
  ["\\end", 1]
]);

type CommandContext = {
  name: string;
  expectedArgumentCount: number;
  completedArgumentCount: number;
  pendingGroupDepth: number;
  openArgumentIndex: number | null;
};

type OpenGroupFrame = {
  kind: "brace" | "bracket";
  start: number;
  modeAtOpen: AnalyzerMode;
  localStart: number;
  modeBeforeOpen: AnalyzerMode;
  introducedByCommand?: string;
  commandContextIndex: number | null;
};

const COMMAND_ARGUMENT_COUNTS = new Map(
  KATEX_PROFILE_ENTRIES.filter((entry) => entry.kind === "command").map((entry) => [
    entry.name,
    entry.argumentSlots.length
  ])
);

const isAsciiLetter = (value: string): boolean => /^[A-Za-z]$/.test(value);
const isTokenCharacter = (value: string): boolean => /^[A-Za-z0-9]$/.test(value);
const isWhitespace = (value: string): boolean => /^\s$/.test(value);

const getExpectedArgumentCount = (commandName: string): number =>
  COMMAND_ARGUMENT_COUNTS.get(commandName) ??
  SPECIAL_COMMAND_ARGUMENT_COUNTS.get(commandName) ??
  0;

const clampSelection = (sourceLength: number, selection: TextSelection): TextSelection => ({
  start: Math.max(0, Math.min(selection.start, sourceLength)),
  end: Math.max(0, Math.min(selection.end, sourceLength))
});

const buildScanWindow = (sourceLength: number, caret: number): TextRange => {
  if (sourceLength <= MAX_ANALYZED_SOURCE_LENGTH) {
    return { start: 0, end: sourceLength };
  }

  const desiredStart = Math.max(0, caret - HALF_WINDOW);
  const desiredEnd = Math.min(sourceLength, desiredStart + MAX_ANALYZED_SOURCE_LENGTH);
  const adjustedStart = Math.max(0, desiredEnd - MAX_ANALYZED_SOURCE_LENGTH);

  return {
    start: adjustedStart,
    end: desiredEnd
  };
};

const computeReplacementRange = (
  source: string,
  selection: TextSelection
): { range: TextRange; activeCommand?: string; activeCommandRange?: TextRange } => {
  if (selection.start !== selection.end) {
    return {
      range: {
        start: selection.start,
        end: selection.end
      }
    };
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

  if (tokenStart > 0 && source[tokenStart - 1] === "\\") {
    let backslashCount = 0;
    let lookbehind = tokenStart - 1;
    while (lookbehind >= 0 && source[lookbehind] === "\\") {
      backslashCount += 1;
      lookbehind -= 1;
    }

    if (backslashCount % 2 === 1) {
      return {
        range: {
          start: tokenStart,
          end: tokenEnd
        },
        activeCommand: `\\${source.slice(tokenStart, tokenEnd)}`,
        activeCommandRange: {
          start: tokenStart,
          end: tokenEnd
        }
      };
    }
  }

  tokenStart = caret;
  tokenEnd = caret;

  while (tokenStart > 0 && isTokenCharacter(source[tokenStart - 1] ?? "")) {
    tokenStart -= 1;
  }

  while (tokenEnd < source.length && isTokenCharacter(source[tokenEnd] ?? "")) {
    tokenEnd += 1;
  }

  return {
    range: {
      start: tokenStart,
      end: tokenEnd
    }
  };
};

const materializeGroups = (openGroups: readonly OpenGroupFrame[]): readonly GroupState[] =>
  openGroups.map((group) => {
    const baseGroup: GroupState = {
      kind: group.kind,
      start: group.start,
      modeAtOpen: group.modeAtOpen
    };

    return group.introducedByCommand === undefined
      ? baseGroup
      : {
          ...baseGroup,
          introducedByCommand: group.introducedByCommand
        };
  });

const cloneEnvironments = (
  environmentStack: readonly EnvironmentState[]
): readonly EnvironmentState[] => environmentStack.map((environment) => ({ ...environment }));

const resolveArgumentExpectation = (
  contexts: readonly CommandContext[]
): ArgumentExpectation | undefined => {
  for (let index = contexts.length - 1; index >= 0; index -= 1) {
    const context = contexts[index];
    if (context === undefined) {
      continue;
    }

    if (context.pendingGroupDepth > 0 && context.openArgumentIndex !== null) {
      return {
        command: context.name,
        expectedArgumentCount: context.expectedArgumentCount,
        completedArgumentCount: context.completedArgumentCount,
        nextArgumentIndex: context.openArgumentIndex,
        isInsideArgument: true
      };
    }

    if (context.completedArgumentCount < context.expectedArgumentCount) {
      return {
        command: context.name,
        expectedArgumentCount: context.expectedArgumentCount,
        completedArgumentCount: context.completedArgumentCount,
        nextArgumentIndex: context.completedArgumentCount + 1,
        isInsideArgument: false
      };
    }
  }

  return undefined;
};

const findAssignableCommandContextIndex = (
  contexts: readonly CommandContext[]
): number | null => {
  for (let index = contexts.length - 1; index >= 0; index -= 1) {
    const context = contexts[index];
    if (context === undefined) {
      continue;
    }

    if (
      context.pendingGroupDepth === 0 &&
      context.completedArgumentCount < context.expectedArgumentCount
    ) {
      return index;
    }
  }

  return null;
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

export const analyzeFormula = (
  source: string,
  selection: TextSelection
): AnalysisState => {
  const normalizedSelection = clampSelection(source.length, selection);
  const scannedWindow = buildScanWindow(source.length, normalizedSelection.start);
  const windowSource = source.slice(scannedWindow.start, scannedWindow.end);
  const truncated = scannedWindow.start !== 0 || scannedWindow.end !== source.length;

  const commandContexts: CommandContext[] = [];
  const openGroups: OpenGroupFrame[] = [];
  const environmentStack: EnvironmentState[] = [];
  let mode: AnalyzerMode = "math";
  let pendingScript: PendingScriptState | undefined;

  for (let localIndex = 0; localIndex < windowSource.length; localIndex += 1) {
    const absoluteIndex = scannedWindow.start + localIndex;
    const character = windowSource[localIndex] ?? "";

    if (absoluteIndex >= normalizedSelection.start) {
      break;
    }

    if (character === "\\") {
      const nextCharacter = windowSource[localIndex + 1] ?? "";

      if (nextCharacter === "\\") {
        const lastEnvironment = environmentStack[environmentStack.length - 1];
        if (lastEnvironment !== undefined) {
          environmentStack[environmentStack.length - 1] = {
            ...lastEnvironment,
            rowIndex: lastEnvironment.rowIndex + 1
          };
        }
        pendingScript = undefined;
        localIndex += 1;
        continue;
      }

      let commandBody = "";
      let lookahead = localIndex + 1;
      while (lookahead < windowSource.length && isAsciiLetter(windowSource[lookahead] ?? "")) {
        commandBody += windowSource[lookahead];
        lookahead += 1;
      }

      if (commandBody.length === 0 && nextCharacter.length > 0) {
        commandBody = nextCharacter;
        lookahead += 1;
      }

      const commandName = `\\${commandBody}`;
      const expectedArgumentCount = getExpectedArgumentCount(commandName);
      if (expectedArgumentCount > 0) {
        commandContexts.push({
          name: commandName,
          expectedArgumentCount,
          completedArgumentCount: 0,
          pendingGroupDepth: 0,
          openArgumentIndex: null
        });
      }

      pendingScript = undefined;
      localIndex = Math.max(localIndex, lookahead - 1);
      continue;
    }

    if (character === "{") {
      const commandContextIndex = findAssignableCommandContextIndex(commandContexts);
      let introducedByCommand: string | undefined;

      if (commandContextIndex !== null) {
        const context = commandContexts[commandContextIndex];
        if (context !== undefined) {
          context.completedArgumentCount += 1;
          context.pendingGroupDepth += 1;
          context.openArgumentIndex = context.completedArgumentCount;
          introducedByCommand = context.name;
        }
      }

      const modeAtOpen: AnalyzerMode =
        introducedByCommand !== undefined && TEXT_MODE_COMMANDS.has(introducedByCommand)
          ? "text"
          : mode;

      const group: OpenGroupFrame = {
        kind: "brace",
        start: absoluteIndex,
        modeAtOpen,
        localStart: localIndex,
        modeBeforeOpen: mode,
        commandContextIndex
      };
      if (introducedByCommand !== undefined) {
        group.introducedByCommand = introducedByCommand;
      }
      openGroups.push(group);
      mode = modeAtOpen;
      pendingScript = undefined;
      continue;
    }

    if (character === "}") {
      const matchingIndex = [...openGroups]
        .map((group, index) => ({ group, index }))
        .reverse()
        .find(({ group }) => group.kind === "brace")?.index;

      if (matchingIndex !== undefined) {
        const group = openGroups.splice(matchingIndex, 1)[0];
        if (group !== undefined) {
          mode = group.modeBeforeOpen;

          if (group.commandContextIndex !== null) {
            const context = commandContexts[group.commandContextIndex];
            if (context !== undefined) {
              context.pendingGroupDepth = Math.max(0, context.pendingGroupDepth - 1);
              if (context.pendingGroupDepth === 0) {
                context.openArgumentIndex = null;
              }

              const rawGroupContent = windowSource
                .slice(group.localStart + 1, localIndex)
                .trim();
              if (context.name === "\\begin" && rawGroupContent.length > 0) {
                environmentStack.push({
                  name: rawGroupContent,
                  start: group.start,
                  rowIndex: 0
                });
              }
              if (context.name === "\\end" && rawGroupContent.length > 0) {
                for (
                  let environmentIndex = environmentStack.length - 1;
                  environmentIndex >= 0;
                  environmentIndex -= 1
                ) {
                  if (environmentStack[environmentIndex]?.name === rawGroupContent) {
                    environmentStack.splice(environmentIndex, 1);
                    break;
                  }
                }
              }
            }
          }
        }
      }

      pendingScript = undefined;
      continue;
    }

    if (character === "[") {
      openGroups.push({
        kind: "bracket",
        start: absoluteIndex,
        modeAtOpen: mode,
        localStart: localIndex,
        modeBeforeOpen: mode,
        commandContextIndex: null
      });
      pendingScript = undefined;
      continue;
    }

    if (character === "]") {
      const matchingIndex = [...openGroups]
        .map((group, index) => ({ group, index }))
        .reverse()
        .find(({ group }) => group.kind === "bracket")?.index;

      if (matchingIndex !== undefined) {
        openGroups.splice(matchingIndex, 1);
      }
      pendingScript = undefined;
      continue;
    }

    if (character === "_" || character === "^") {
      pendingScript = {
        kind: character === "_" ? "subscript" : "superscript",
        operatorOffset: absoluteIndex,
        awaitingArgument: true
      };
      continue;
    }

    if (!isWhitespace(character) && pendingScript !== undefined) {
      pendingScript = undefined;
    }
  }

  const { range: replacementRange, activeCommand, activeCommandRange } =
    computeReplacementRange(source, normalizedSelection);
  const argumentExpectation = resolveArgumentExpectation(commandContexts);
  const activeEnvironment = environmentStack[environmentStack.length - 1]?.name;
  const rowIndex = environmentStack[environmentStack.length - 1]?.rowIndex ?? 0;

  let analysis: AnalysisState = {
    replacementRange,
    openGroupCount: openGroups.length,
    openGroups: materializeGroups(openGroups),
    environmentStack: cloneEnvironments(environmentStack),
    inMathMode: mode === "math",
    mode,
    selectionLength: normalizedSelection.end - normalizedSelection.start,
    sourceLength: source.length,
    rowIndex,
    scannedWindow,
    truncated
  };

  analysis = withOptionalProperty(analysis, "activeCommand", activeCommand);
  analysis = withOptionalProperty(analysis, "activeCommandRange", activeCommandRange);
  analysis = withOptionalProperty(analysis, "activeEnvironment", activeEnvironment);
  analysis = withOptionalProperty(analysis, "argumentExpectation", argumentExpectation);
  analysis = withOptionalProperty(analysis, "pendingScript", pendingScript);

  return analysis;
};
