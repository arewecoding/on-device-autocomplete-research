import type {
  CompletionEngine,
  CompletionRequest,
  FormulaRecord,
  FormulaRetriever,
  FormulaSearchQuery
} from "./contracts.js";

export type CompletionEvalFixture = {
  readonly id: string;
  readonly title: string;
  readonly request: CompletionRequest;
  readonly expectedTopK: readonly string[];
  readonly expectedFirst: string | null;
};

export type RetrievalEvalFixture = {
  readonly id: string;
  readonly query: FormulaSearchQuery;
  readonly relevantRecordIds: readonly string[];
};

export type CompletionEvalMetrics = {
  readonly sampleSize: number;
  readonly coverage: number;
  readonly abstentionRate: number;
  readonly validRate: number;
  readonly mrr: number;
  readonly recallAt1: number;
  readonly recallAt3: number;
  readonly recallAt5: number;
  readonly averageKeystrokesSaved: number;
};

export type RetrievalEvalMetrics = {
  readonly sampleSize: number;
  readonly mrr: number;
  readonly recallAt1: number;
  readonly recallAt3: number;
  readonly recallAt5: number;
};

const round = (value: number): number => Number(value.toFixed(4));

const divide = (numerator: number, denominator: number): number =>
  denominator === 0 ? 0 : numerator / denominator;

const reciprocalRank = (
  expected: readonly string[],
  actual: readonly string[]
): number => {
  for (let index = 0; index < actual.length; index += 1) {
    if (expected.includes(actual[index] ?? "")) {
      return 1 / (index + 1);
    }
  }
  return 0;
};

const recallAtK = (
  expected: readonly string[],
  actual: readonly string[],
  k: number
): number => actual.slice(0, k).some((candidate) => expected.includes(candidate)) ? 1 : 0;

export const evaluateCompletionFixtures = async (
  engine: CompletionEngine,
  fixtures: readonly CompletionEvalFixture[]
): Promise<CompletionEvalMetrics> => {
  if (fixtures.length === 0) {
    return {
      sampleSize: 0,
      coverage: 0,
      abstentionRate: 0,
      validRate: 0,
      mrr: 0,
      recallAt1: 0,
      recallAt3: 0,
      recallAt5: 0,
      averageKeystrokesSaved: 0
    };
  }

  let shownCount = 0;
  let validCount = 0;
  let mrrTotal = 0;
  let recall1 = 0;
  let recall3 = 0;
  let recall5 = 0;
  let keystrokesSavedTotal = 0;

  for (const fixture of fixtures) {
    const response = await engine.complete(fixture.request);
    const emittedTexts = response.candidates.map((candidate) => candidate.textEdit.newText);

    if (response.candidates.length > 0) {
      shownCount += 1;
    }

    if (fixture.expectedTopK.length === 0) {
      if (response.candidates.length === 0) {
        validCount += 1;
      }
      continue;
    }

    if (
      response.candidates.length > 0 &&
      response.candidates.every((candidate) => candidate.textEdit.newText.length > 0)
    ) {
      validCount += 1;
    }

    mrrTotal += reciprocalRank(fixture.expectedTopK, emittedTexts);
    recall1 += recallAtK(fixture.expectedTopK, emittedTexts, 1);
    recall3 += recallAtK(fixture.expectedTopK, emittedTexts, 3);
    recall5 += recallAtK(fixture.expectedTopK, emittedTexts, 5);

    if (fixture.expectedFirst !== null && emittedTexts[0] === fixture.expectedFirst) {
      const replacedLength =
        fixture.request.selection.end - fixture.request.selection.start;
      keystrokesSavedTotal += Math.max(
        0,
        fixture.expectedFirst.length - replacedLength
      );
    }
  }

  return {
    sampleSize: fixtures.length,
    coverage: round(divide(shownCount, fixtures.length)),
    abstentionRate: round(divide(fixtures.length - shownCount, fixtures.length)),
    validRate: round(divide(validCount, fixtures.length)),
    mrr: round(divide(mrrTotal, fixtures.length)),
    recallAt1: round(divide(recall1, fixtures.length)),
    recallAt3: round(divide(recall3, fixtures.length)),
    recallAt5: round(divide(recall5, fixtures.length)),
    averageKeystrokesSaved: round(divide(keystrokesSavedTotal, fixtures.length))
  };
};

export const evaluateRetrievalFixtures = async (
  retriever: FormulaRetriever,
  fixtures: readonly RetrievalEvalFixture[]
): Promise<RetrievalEvalMetrics> => {
  if (fixtures.length === 0) {
    return {
      sampleSize: 0,
      mrr: 0,
      recallAt1: 0,
      recallAt3: 0,
      recallAt5: 0
    };
  }

  let mrrTotal = 0;
  let recall1 = 0;
  let recall3 = 0;
  let recall5 = 0;

  for (const fixture of fixtures) {
    const results = await retriever.search(fixture.query);
    const ids = results.map((result) => result.record.id);

    mrrTotal += reciprocalRank(fixture.relevantRecordIds, ids);
    recall1 += recallAtK(fixture.relevantRecordIds, ids, 1);
    recall3 += recallAtK(fixture.relevantRecordIds, ids, 3);
    recall5 += recallAtK(fixture.relevantRecordIds, ids, 5);
  }

  return {
    sampleSize: fixtures.length,
    mrr: round(divide(mrrTotal, fixtures.length)),
    recallAt1: round(divide(recall1, fixtures.length)),
    recallAt3: round(divide(recall3, fixtures.length)),
    recallAt5: round(divide(recall5, fixtures.length))
  };
};

export const loadRetrievalRecords = (
  records: readonly FormulaRecord[]
): readonly FormulaRecord[] => [...records];
