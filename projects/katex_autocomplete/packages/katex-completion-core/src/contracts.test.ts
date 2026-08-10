import { describe, expect, it } from "vitest";

import { CONTRACT_FIXTURES } from "./fixtures.js";

describe("contract fixtures", () => {
  it("cover the expected Phase 0 completion scenarios", () => {
    expect(CONTRACT_FIXTURES.map((fixture) => fixture.id)).toEqual([
      "command-prefix",
      "structural-snippet",
      "selection-replacement",
      "mid-formula-edit",
      "memory-backed-evidence",
      "abstention"
    ]);
  });

  it("keep every response aligned with the originating request", () => {
    for (const fixture of CONTRACT_FIXTURES) {
      expect(fixture.response.requestId).toBe(fixture.request.requestId);
      expect(fixture.response.documentVersion).toBe(fixture.request.documentVersion);
      expect(fixture.response.selection).toEqual(fixture.request.selection);
      expect(fixture.response.candidates.length).toBeLessThanOrEqual(5);
    }
  });

  it("keeps candidate edits inside the documented replacement range", () => {
    for (const fixture of CONTRACT_FIXTURES) {
      for (const candidate of fixture.response.candidates) {
        expect(candidate.textEdit.range.start).toBeGreaterThanOrEqual(
          fixture.analysis.replacementRange.start
        );
        expect(candidate.textEdit.range.end).toBeLessThanOrEqual(
          fixture.analysis.replacementRange.end
        );
      }
    }
  });

  it("uses abstention to represent no-suggestion situations", () => {
    const abstentionFixture = CONTRACT_FIXTURES.find(
      (fixture) => fixture.id === "abstention"
    );

    expect(abstentionFixture).toBeDefined();
    expect(abstentionFixture?.response.candidates).toHaveLength(0);
  });

  it("documents optional memory evidence without making it mandatory", () => {
    const memoryFixture = CONTRACT_FIXTURES.find(
      (fixture) => fixture.id === "memory-backed-evidence"
    );

    expect(memoryFixture?.memoryRecords?.[0]?.label).toBe("loss definition");
    expect(memoryFixture?.response.candidates[0]?.source).toBe("memory");
  });
});
