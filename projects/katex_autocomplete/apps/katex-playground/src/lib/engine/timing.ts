/**
 * Call times in milliseconds over a rolling window.
 *
 * @module
 */
export const TIMING_WINDOW = 200;

/** The step of `performance.now()` in Chromium is about this. */
const TIMER_STEP_MS = 0.1;

export interface TimingSummary {
  readonly last: number;
  readonly p50: number;
  readonly p99: number;
  readonly count: number;
}

/** A new window; the oldest sample is dropped past {@link TIMING_WINDOW}. */
export const addSample = (
  samples: readonly number[],
  sample: number
): number[] => [...samples.slice(1 - TIMING_WINDOW), sample];

/** Nearest-rank percentiles, or `null` without samples. */
export const summarize = (
  samples: readonly number[]
): TimingSummary | null => {
  if (samples.length === 0) {
    return null;
  }

  const sorted = [...samples].sort((left, right) => left - right);
  const rank = (share: number): number =>
    sorted[Math.ceil(share * sorted.length) - 1] ?? 0;

  return {
    last: samples[samples.length - 1] ?? 0,
    p50: rank(0.5),
    p99: rank(0.99),
    count: samples.length
  };
};

/** Never "0.0": below the timer's step nothing is known but the bound. */
export const formatMs = (milliseconds: number): string =>
  milliseconds < TIMER_STEP_MS ? "<0.1" : milliseconds.toFixed(1);
