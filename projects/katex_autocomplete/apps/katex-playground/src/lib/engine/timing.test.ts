import { describe, expect, it } from "vitest";

import { addSample, formatMs, summarize, TIMING_WINDOW } from "./timing";

describe("timing", () => {
  it("keeps the last samples of the window", () => {
    let samples: number[] = [];

    for (let index = 1; index <= TIMING_WINDOW + 5; index += 1) {
      samples = addSample(samples, index);
    }

    expect(samples).toHaveLength(TIMING_WINDOW);
    expect(samples[0]).toBe(6);
  });

  it("summarizes with nearest ranks", () => {
    const samples = Array.from({ length: 100 }, (_, index) => 100 - index);

    expect(summarize(samples)).toEqual({
      last: 1,
      p50: 50,
      p99: 99,
      count: 100
    });
    expect(summarize([])).toBeNull();
  });

  it("never shows zero", () => {
    expect(formatMs(0)).toBe("<0.1");
    expect(formatMs(0.09)).toBe("<0.1");
    expect(formatMs(0.3)).toBe("0.3");
  });
});
