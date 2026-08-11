#!/usr/bin/env node

import { fileURLToPath } from "node:url";

import { createCompletionEngine } from "@arewecoding/katex-completion-core";
import type {
  CompletionEngine,
  CompletionRequest,
  FormulaScope,
  TextSelection
} from "@arewecoding/katex-completion-core";

export type CliOutputMode = "text" | "json";

export type CliCommand = "analyze" | "validate" | "complete" | "help";

export type CliInvocation =
  | {
      readonly command: "analyze" | "complete";
      readonly source: string;
      readonly selection: TextSelection;
      readonly scope: FormulaScope;
      readonly outputMode: CliOutputMode;
      readonly maxCandidates?: number;
    }
  | {
      readonly command: "validate";
      readonly source: string;
      readonly outputMode: CliOutputMode;
    }
  | {
      readonly command: "help";
      readonly outputMode: CliOutputMode;
    };

export type CliEnvironment = {
  readonly stdout: (text: string) => void;
  readonly stderr: (text: string) => void;
  readonly createEngine: () => CompletionEngine;
};

type PartialCliEnvironment = Partial<CliEnvironment>;

const DEFAULT_SCOPE: FormulaScope = {
  kind: "document",
  scopeId: "cli-session"
};

const HELP_TEXT = `katex-autocomplete

Commands:
  analyze   Inspect analyzer state at a cursor or selection
  validate  Validate a single-line KaTeX source string
  complete  Produce deterministic completion candidates

Flags:
  --source <text>          source text to inspect
  --cursor <offset>        cursor offset for analyze/complete
  --selection <start:end>  explicit selection range for analyze/complete
  --scope-kind <kind>      session | document | workspace | global
  --scope-id <id>          scope identifier (default: cli-session)
  --max-candidates <n>     cap completion results
  --json                   emit JSON instead of text
`;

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

const failParse = (message: string): never => {
  throw new Error(message);
};

const parseInteger = (value: string, flagName: string): number => {
  const parsed = Number(value);
  if (!Number.isInteger(parsed) || parsed < 0) {
    failParse(`${flagName} must be a non-negative integer`);
  }
  return parsed;
};

const parseFlags = (args: readonly string[]): Map<string, string> => {
  const flags = new Map<string, string>();

  for (let index = 0; index < args.length; index += 1) {
    const token = args[index] ?? "";
    if (!token.startsWith("--")) {
      failParse(`unexpected positional argument: ${token}`);
    }

    const name = token.slice(2);
    if (name === "json") {
      flags.set("json", "true");
      continue;
    }

    const value = args[index + 1];
    if (value === undefined || value.startsWith("--")) {
      failParse(`missing value for --${name}`);
    }
    const resolvedValue = value!;
    flags.set(name, resolvedValue);
    index += 1;
  }

  return flags;
};

const parseScope = (flags: Map<string, string>): FormulaScope => {
  const kind = flags.get("scope-kind") ?? DEFAULT_SCOPE.kind;
  if (!["session", "document", "workspace", "global"].includes(kind)) {
    failParse("--scope-kind must be session, document, workspace, or global");
  }

  return {
    kind: kind as FormulaScope["kind"],
    scopeId: flags.get("scope-id") ?? DEFAULT_SCOPE.scopeId
  };
};

const parseSelection = (flags: Map<string, string>): TextSelection => {
  const selectionValue = flags.get("selection");
  if (selectionValue !== undefined) {
    const [startText, endText] = selectionValue.split(":");
    if (startText === undefined || endText === undefined) {
      failParse("--selection must use start:end format");
    }

    const start = parseInteger(startText!, "--selection");
    const end = parseInteger(endText!, "--selection");
    if (end < start) {
      failParse("--selection end must be greater than or equal to start");
    }

    return { start, end };
  }

  const cursorValue = flags.get("cursor");
  if (cursorValue === undefined) {
    failParse("analyze and complete require --cursor or --selection");
  }

  const cursor = parseInteger(cursorValue!, "--cursor");
  return { start: cursor, end: cursor };
};

export const parseCliArgs = (args: readonly string[]): CliInvocation => {
  const [commandToken = "help", ...rest] = args;
  if (!["analyze", "validate", "complete", "help"].includes(commandToken)) {
    failParse(`unknown command: ${commandToken}`);
  }
  const command = commandToken as CliCommand;

  const flags = parseFlags(rest);
  const outputMode: CliOutputMode = flags.has("json") ? "json" : "text";

  if (command === "help") {
    return {
      command,
      outputMode
    };
  }

  if (command === "validate") {
    const source = flags.get("source");
    if (source === undefined) {
      failParse("validate requires --source");
    }

    return {
      command,
      source: source!,
      outputMode
    };
  }

  const source = flags.get("source");
  if (source === undefined) {
    failParse(`${command} requires --source`);
  }

  return withOptionalProperty({
    command,
    source: source!,
    selection: parseSelection(flags),
    scope: parseScope(flags),
    outputMode
  },
  "maxCandidates",
  flags.has("max-candidates")
    ? parseInteger(flags.get("max-candidates")!, "--max-candidates")
    : undefined);
};

const defaultEnvironment = (): CliEnvironment => ({
  stdout: (text) => process.stdout.write(`${text}\n`),
  stderr: (text) => process.stderr.write(`${text}\n`),
  createEngine: () => createCompletionEngine()
});

const formatAsJson = (value: unknown): string => JSON.stringify(value, null, 2);

const formatAsText = (invocation: CliInvocation, result: unknown): string => {
  if (invocation.command === "help") {
    return HELP_TEXT.trimEnd();
  }

  if (invocation.command === "validate") {
    const validation = result as ReturnType<CompletionEngine["validate"]>;
    const lines = [`valid: ${validation.valid}`];
    for (const diagnostic of validation.diagnostics) {
      lines.push(
        `- ${diagnostic.severity} ${diagnostic.range.start}:${diagnostic.range.end} ${diagnostic.message}`
      );
    }
    return lines.join("\n");
  }

  if (invocation.command === "analyze") {
    const analysis = result as ReturnType<CompletionEngine["analyze"]>;
    return [
      `mode: ${analysis.mode}`,
      `replacement range: ${analysis.replacementRange.start}:${analysis.replacementRange.end}`,
      `active command: ${analysis.activeCommand ?? "(none)"}`,
      `open groups: ${analysis.openGroupCount}`,
      `in math mode: ${analysis.inMathMode}`
    ].join("\n");
  }

  const response = result as Awaited<ReturnType<CompletionEngine["complete"]>>;
  const lines = [
    `candidates: ${response.candidates.length}`,
    ...response.candidates.map(
      (candidate, index) =>
        `${index + 1}. ${candidate.label} -> ${candidate.textEdit.newText} (${candidate.kind}, ${candidate.source})`
    )
  ];
  return lines.join("\n");
};

const executeInvocation = async (
  invocation: CliInvocation,
  engine: CompletionEngine
): Promise<unknown> => {
  if (invocation.command === "help") {
    return HELP_TEXT.trimEnd();
  }

  if (invocation.command === "validate") {
    return engine.validate(invocation.source);
  }

  if (invocation.command === "analyze") {
    return engine.analyze(invocation.source, invocation.selection);
  }

  let request: CompletionRequest = {
    requestId: "cli-request",
    documentVersion: 1,
    source: invocation.source,
    selection: invocation.selection,
    scope: invocation.scope
  };
  request = withOptionalProperty(
    request,
    "maxCandidates",
    invocation.maxCandidates
  );

  return engine.complete(request);
};

export const runCli = async (
  args: readonly string[],
  environment: PartialCliEnvironment = defaultEnvironment()
): Promise<number> => {
  try {
    const invocation = parseCliArgs(args);
    const resolvedEnvironment: CliEnvironment = {
      ...defaultEnvironment(),
      ...environment
    };
    const result = await executeInvocation(
      invocation,
      resolvedEnvironment.createEngine()
    );
    const output =
      invocation.outputMode === "json"
        ? formatAsJson(result)
        : formatAsText(invocation, result);
    resolvedEnvironment.stdout(output);
    return 0;
  } catch (error) {
    const resolvedEnvironment: CliEnvironment = {
      ...defaultEnvironment(),
      ...environment
    };
    const message = error instanceof Error ? error.message : String(error);
    resolvedEnvironment.stderr(message);
    resolvedEnvironment.stderr("");
    resolvedEnvironment.stderr(HELP_TEXT.trimEnd());
    return 1;
  }
};

const isDirectExecution =
  process.argv[1] !== undefined &&
  fileURLToPath(import.meta.url) === process.argv[1];

if (isDirectExecution) {
  const exitCode = await runCli(process.argv.slice(2));
  process.exitCode = exitCode;
}
