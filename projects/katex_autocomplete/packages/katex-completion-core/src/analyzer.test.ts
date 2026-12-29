import { describe, expect, it } from "vitest";

import { analyzeFormula } from "./analyzer.js";

describe("analyzeFormula", () => {
  it("detects an active command prefix and replacement range", () => {
    const analysis = analyzeFormula("\\sq", {
      start: 3,
      end: 3
    });

    expect(analysis.activeCommand).toBe("\\sq");
    expect(analysis.activeCommandRange).toEqual({
      start: 1,
      end: 3
    });
    expect(analysis.replacementRange).toEqual({
      start: 1,
      end: 3
    });
  });

  it("does not treat a row break \\\\ before letters as a command prefix", () => {
    const source = "\\begin{matrix} a \\\\b";
    const analysis = analyzeFormula(source, {
      start: source.length,
      end: source.length
    });

    expect(analysis.activeCommand).toBeUndefined();
    expect(analysis.replacementRange).toEqual({
      start: source.length - 1,
      end: source.length
    });
  });

  it("tracks nested arguments and the next expected argument position", () => {
    const source = "\\frac{\\sqrt{x}}{";
    const analysis = analyzeFormula(source, {
      start: source.length,
      end: source.length
    });

    expect(analysis.openGroupCount).toBe(1);
    expect(analysis.argumentExpectation).toEqual({
      command: "\\frac",
      expectedArgumentCount: 2,
      completedArgumentCount: 2,
      nextArgumentIndex: 2,
      isInsideArgument: true
    });
  });

  it("tracks pending scripts before their argument is typed", () => {
    const source = "a_";
    const analysis = analyzeFormula(source, {
      start: source.length,
      end: source.length
    });

    expect(analysis.pendingScript).toEqual({
      kind: "subscript",
      operatorOffset: 1,
      awaitingArgument: true
    });
  });

  it("tracks one-line environments and row index from line breaks", () => {
    const source = "\\begin{matrix} a & b \\\\ c";
    const analysis = analyzeFormula(source, {
      start: source.length,
      end: source.length
    });

    expect(analysis.activeEnvironment).toBe("matrix");
    expect(analysis.rowIndex).toBe(1);
    expect(analysis.environmentStack).toEqual([
      {
        name: "matrix",
        start: 6,
        rowIndex: 1
      }
    ]);
  });

  it("tolerates malformed input and preserves partial state", () => {
    const source = "\\frac{a";
    const analysis = analyzeFormula(source, {
      start: source.length,
      end: source.length
    });

    expect(analysis.openGroupCount).toBe(1);
    expect(analysis.argumentExpectation).toEqual({
      command: "\\frac",
      expectedArgumentCount: 2,
      completedArgumentCount: 1,
      nextArgumentIndex: 1,
      isInsideArgument: true
    });
  });

  it("prefers explicit selections over inferred token replacement", () => {
    const analysis = analyzeFormula("x+y", {
      start: 0,
      end: 3
    });

    expect(analysis.replacementRange).toEqual({
      start: 0,
      end: 3
    });
    expect(analysis.selectionLength).toBe(3);
  });

  it("uses UTF-16 offsets for emoji-containing source", () => {
    const source = "x😀\\alp";
    const analysis = analyzeFormula(source, {
      start: source.length,
      end: source.length
    });

    expect(analysis.activeCommandRange).toEqual({
      start: 4,
      end: 7
    });
    expect(analysis.replacementRange).toEqual({
      start: 4,
      end: 7
    });
  });

  it("bounds analysis to a local scan window for oversized source", () => {
    const prefix = "a".repeat(5000);
    const source = `${prefix}\\sqrt`;
    const analysis = analyzeFormula(source, {
      start: source.length,
      end: source.length
    });

    expect(analysis.truncated).toBe(true);
    expect(analysis.scannedWindow.end - analysis.scannedWindow.start).toBeLessThanOrEqual(
      4096
    );
    expect(analysis.activeCommand).toBe("\\sqrt");
  });

  it("switches into text mode inside text command groups", () => {
    const source = "\\text{hel";
    const analysis = analyzeFormula(source, {
      start: source.length,
      end: source.length
    });

    expect(analysis.mode).toBe("text");
    expect(analysis.inMathMode).toBe(false);
    expect(analysis.openGroups[0]).toMatchObject({
      introducedByCommand: "\\text",
      kind: "brace",
      modeAtOpen: "text"
    });
  });
});
