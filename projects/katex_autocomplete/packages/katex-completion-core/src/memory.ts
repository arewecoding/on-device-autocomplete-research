import type {
  FeedbackEvent,
  FeedbackStore,
  FormulaRecord,
  FormulaRetriever,
  FormulaScope,
  FormulaSearchHit,
  FormulaSearchQuery,
  FormulaStore
} from "./contracts.js";

export type DerivedFormulaFeatures = {
  readonly normalizedSource: string;
  readonly tokens: readonly string[];
  readonly commands: readonly string[];
  readonly structuralFingerprint: string;
};

const normalizeSource = (source: string): string =>
  source.trim().replace(/\s+/g, " ");

const tokenizeSource = (source: string): readonly string[] =>
  normalizeSource(source)
    .split(/[^A-Za-z0-9\\]+/)
    .map((token) => token.trim())
    .filter((token) => token.length > 0);

const extractCommands = (source: string): readonly string[] =>
  Array.from(new Set(source.match(/\\[A-Za-z]+/g) ?? [])).sort();

const buildStructuralFingerprint = (source: string): string => {
  const commands = extractCommands(source);
  const openBraceCount = (source.match(/\{/g) ?? []).length;
  const closeBraceCount = (source.match(/\}/g) ?? []).length;
  const openBracketCount = (source.match(/\[/g) ?? []).length;
  const closeBracketCount = (source.match(/\]/g) ?? []).length;

  return [
    `commands:${commands.join(",")}`,
    `braces:${openBraceCount}:${closeBraceCount}`,
    `brackets:${openBracketCount}:${closeBracketCount}`
  ].join("|");
};

export const deriveFormulaFeatures = (
  record: FormulaRecord
): DerivedFormulaFeatures => ({
  normalizedSource: normalizeSource(record.source),
  tokens: tokenizeSource(record.source),
  commands: extractCommands(record.source),
  structuralFingerprint: buildStructuralFingerprint(record.source)
});

const scopesMatch = (left: FormulaScope, right: FormulaScope): boolean =>
  left.kind === right.kind && left.scopeId === right.scopeId;

const kindsMatch = (
  kinds: readonly FormulaRecord["kind"][] | undefined,
  record: FormulaRecord
): boolean => kinds === undefined || kinds.includes(record.kind);

const lexicalSimilarity = (
  queryTokens: readonly string[],
  recordTokens: readonly string[]
): number => {
  if (queryTokens.length === 0 || recordTokens.length === 0) {
    return 0;
  }

  const recordTokenSet = new Set(recordTokens);
  const overlap = queryTokens.filter((token) => recordTokenSet.has(token)).length;
  return overlap / Math.max(queryTokens.length, recordTokenSet.size);
};

const structuralSimilarity = (
  queryCommands: readonly string[],
  recordCommands: readonly string[]
): number => {
  if (queryCommands.length === 0 || recordCommands.length === 0) {
    return 0;
  }

  const recordCommandSet = new Set(recordCommands);
  const overlap = queryCommands.filter((command) => recordCommandSet.has(command)).length;
  return overlap / Math.max(queryCommands.length, recordCommandSet.size);
};

const prefixSimilarity = (prefix: string | undefined, record: FormulaRecord): number => {
  if (prefix === undefined || prefix.length === 0) {
    return 0;
  }

  const normalizedPrefix = normalizeSource(prefix).toLowerCase();
  const normalizedSourceText = normalizeSource(record.source).toLowerCase();
  return normalizedSourceText.startsWith(normalizedPrefix) ? 1 : 0;
};

const usageSignal = (record: FormulaRecord): number =>
  Math.min(1, (record.usageCount ?? 0) / 10);

const scoreRecord = (
  query: FormulaSearchQuery,
  record: FormulaRecord
): FormulaSearchHit => {
  const queryTokens = tokenizeSource(query.source ?? query.prefix ?? "");
  const recordFeatures = deriveFormulaFeatures(record);
  const prefixScore = prefixSimilarity(query.prefix, record);
  const lexicalScore = lexicalSimilarity(queryTokens, recordFeatures.tokens);
  const structuralScore = structuralSimilarity(
    extractCommands(query.source ?? query.prefix ?? ""),
    recordFeatures.commands
  );
  const scopeScore = scopesMatch(query.scope, record.scope) ? 1 : 0;
  const usageScore = usageSignal(record);

  const score =
    prefixScore * 0.4 +
    lexicalScore * 0.25 +
    structuralScore * 0.2 +
    scopeScore * 0.1 +
    usageScore * 0.05;

  return {
    record,
    score,
    evidence: {
      prefix: prefixScore,
      lexical: lexicalScore,
      structural: structuralScore,
      scope: scopeScore,
      usage: usageScore
    }
  };
};

export class InMemoryFormulaStore implements FormulaStore {
  readonly #records = new Map<string, FormulaRecord>();

  async upsert(record: FormulaRecord): Promise<void> {
    this.#records.set(record.id, record);
  }

  async remove(recordId: string): Promise<void> {
    this.#records.delete(recordId);
  }

  async get(recordId: string): Promise<FormulaRecord | null> {
    return this.#records.get(recordId) ?? null;
  }

  async list(scope: FormulaScope): Promise<readonly FormulaRecord[]> {
    return [...this.#records.values()].filter((record) => scopesMatch(record.scope, scope));
  }

  values(): readonly FormulaRecord[] {
    return [...this.#records.values()];
  }
}

export class InMemoryFormulaRetriever implements FormulaRetriever {
  readonly #store: InMemoryFormulaStore;
  #records: readonly FormulaRecord[] = [];

  constructor(store: InMemoryFormulaStore) {
    this.#store = store;
  }

  async search(query: FormulaSearchQuery): Promise<readonly FormulaSearchHit[]> {
    const records = this.#records.length > 0 ? this.#records : this.#store.values();

    return records
      .filter((record) => scopesMatch(record.scope, query.scope))
      .filter((record) => kindsMatch(query.kinds, record))
      .map((record) => scoreRecord(query, record))
      .filter((hit) => hit.score > 0)
      .sort((left, right) => {
        if (left.score !== right.score) {
          return right.score - left.score;
        }

        const leftUsage = left.record.usageCount ?? 0;
        const rightUsage = right.record.usageCount ?? 0;
        if (leftUsage !== rightUsage) {
          return rightUsage - leftUsage;
        }

        return left.record.id.localeCompare(right.record.id);
      })
      .slice(0, query.limit);
  }

  async rebuild(records: readonly FormulaRecord[]): Promise<void> {
    this.#records = [...records];
  }
}

export class InMemoryFeedbackStore implements FeedbackStore {
  readonly #store: InMemoryFormulaStore;

  constructor(store: InMemoryFormulaStore) {
    this.#store = store;
  }

  async record(event: FeedbackEvent): Promise<void> {
    if (event.recordId === undefined || event.eventType !== "accepted") {
      return;
    }

    const record = await this.#store.get(event.recordId);
    if (record === null) {
      return;
    }

    await this.#store.upsert({
      ...record,
      usageCount: (record.usageCount ?? 0) + 1,
      updatedAt: event.occurredAt
    });
  }
}
