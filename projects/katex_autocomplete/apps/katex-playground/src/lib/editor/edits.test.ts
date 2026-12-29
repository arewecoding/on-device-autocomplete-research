import { describe, expect, it } from "vitest";

import { clampSpan, diffText, planAccept, toBoundary } from "./edits";

const X = "\u{1d465}"; // two UTF-16 units
const Y = "\u{1d466}"; // same high surrogate

describe("boundaries", () => {
  it("clamps and never splits a surrogate pair", () => {
    expect(toBoundary(`a${X}b`, -3)).toBe(0);
    expect(toBoundary(`a${X}b`, 99)).toBe(4);
    expect(toBoundary(`a${X}b`, 2)).toBe(1);
    expect(toBoundary(`a${X}b`, 3)).toBe(3);
    expect(clampSpan("abc", { start: 2, end: 1 })).toEqual({
      start: 2,
      end: 2
    });
  });
});

describe("planAccept", () => {
  it("replaces a range after astral text and places absolute stops", () => {
    const value = `\\text{${X}}\\fra + 1`;
    const plan = planAccept(value, {
      edit: { range: { start: 9, end: 13 }, newText: "\\frac{}{}" },
      tabStops: [
        { index: 2, range: { start: 8, end: 8 } },
        { index: 1, range: { start: 6, end: 6 } }
      ]
    });

    expect(plan.value).toBe(`\\text{${X}}\\frac{}{} + 1`);
    expect(plan.inserted).toEqual({ start: 9, end: 18 });
    expect(plan.stops).toEqual([
      { start: 15, end: 15 },
      { start: 17, end: 17 }
    ]);
    expect(plan.selection).toEqual({ start: 15, end: 15 });
    expect(plan.change).toEqual({ start: 9, previousEnd: 13, nextEnd: 18 });
  });

  it("puts the caret after the text when there is no stop", () => {
    const plan = planAccept("\\al", {
      edit: { range: { start: 0, end: 3 }, newText: "\\alpha" },
      tabStops: []
    });

    expect(plan.selection).toEqual({ start: 6, end: 6 });
  });

  it("selects a filler, and counts an astral character in newText", () => {
    const plan = planAccept("", {
      edit: { range: { start: 0, end: 0 }, newText: `${X}\\hspace{1em}` },
      tabStops: [{ index: 1, range: { start: 10, end: 13 } }]
    });

    expect(plan.value.slice(plan.selection.start, plan.selection.end)).toBe(
      "1em"
    );
  });

  it("applies a closer and a wrap of the selection", () => {
    expect(
      planAccept("{a", {
        edit: { range: { start: 2, end: 2 }, newText: "}" },
        tabStops: []
      }).value
    ).toBe("{a}");
    expect(
      planAccept(`a${X}b`, {
        edit: { range: { start: 1, end: 3 }, newText: `\\sqrt{${X}}` },
        tabStops: []
      }).value
    ).toBe(`a\\sqrt{${X}}b`);
  });
});

describe("diffText", () => {
  it("is null for equal values", () => {
    expect(diffText("a", "a")).toBeNull();
  });

  it("finds insertions, deletions and replacements", () => {
    expect(diffText("ac", "abc", 2)).toEqual({
      start: 1,
      previousEnd: 1,
      nextEnd: 2
    });
    expect(diffText("abc", "ac", 1)).toEqual({
      start: 1,
      previousEnd: 2,
      nextEnd: 1
    });
    expect(diffText("a1emb", "a2b", 2)).toEqual({
      start: 1,
      previousEnd: 4,
      nextEnd: 2
    });
  });

  it("uses the caret to place a repeated character", () => {
    expect(diffText("{}", "{}}", 2)).toEqual({
      start: 1,
      previousEnd: 1,
      nextEnd: 2
    });
    expect(diffText("aa", "aaa", 1)).toEqual({
      start: 0,
      previousEnd: 0,
      nextEnd: 1
    });
  });

  it("never splits a surrogate pair", () => {
    expect(diffText(`a${X}`, `a${Y}`)).toEqual({
      start: 1,
      previousEnd: 3,
      nextEnd: 3
    });
    // U+1D465 and U+1F465 share the low half.
    expect(diffText(`${X}b`, "\u{1f465}b", 2)).toEqual({
      start: 0,
      previousEnd: 2,
      nextEnd: 2
    });
  });
});
