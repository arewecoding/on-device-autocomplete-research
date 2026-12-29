/**
 * Applying an engine edit to the editor's text, and finding what an input
 * changed. All positions are UTF-16 code units, as in `textarea.value`.
 *
 * The types are structural, so engine responses fit them without an import.
 *
 * @module
 */

export interface Span {
  readonly start: number;
  readonly end: number;
}

export interface Edit {
  readonly range: Span;
  readonly newText: string;
}

export interface TabStop {
  /** The order of the visit, from 1. */
  readonly index: number;
  /** Inside the new text. */
  readonly range: Span;
}

/** What accepting needs from a candidate, or from the closer. */
export interface Insertable {
  readonly edit: Edit;
  readonly tabStops: readonly TabStop[];
}

/** `[start, previousEnd)` of the old text became `[start, nextEnd)`. */
export interface Change {
  readonly start: number;
  readonly previousEnd: number;
  readonly nextEnd: number;
}

/** What accepting a candidate does to the editor. */
export interface Acceptance {
  /** The range of the old value to replace with `newText`. */
  readonly range: Span;
  readonly newText: string;
  /** The value afterwards. */
  readonly value: string;
  /** Where `newText` is in the new value. */
  readonly inserted: Span;
  /** The tab stops in the new value, in visiting order. */
  readonly stops: readonly Span[];
  /** The first tab stop, else the caret after the inserted text. */
  readonly selection: Span;
  readonly change: Change;
}

const isHighSurrogate = (unit: number): boolean =>
  unit >= 0xd800 && unit <= 0xdbff;

const isLowSurrogate = (unit: number): boolean =>
  unit >= 0xdc00 && unit <= 0xdfff;

/** Clamps to the text; a position inside a surrogate pair rounds down. */
export const toBoundary = (value: string, position: number): number => {
  const clamped = Math.min(Math.max(position, 0), value.length);
  const splitsPair =
    isHighSurrogate(value.charCodeAt(clamped - 1)) &&
    isLowSurrogate(value.charCodeAt(clamped));

  return splitsPair ? clamped - 1 : clamped;
};

export const clampSpan = (value: string, span: Span): Span => {
  const start = toBoundary(value, span.start);

  return { start, end: Math.max(start, toBoundary(value, span.end)) };
};

/**
 * The common prefix and suffix diff of two values, or `null` if they are equal.
 *
 * Repeated characters make the place of an edit ambiguous; `caret`, the
 * caret after the edit, settles it: the text after the caret is taken as
 * unchanged as far as it matches.
 */
export const diffText = (
  previous: string,
  next: string,
  caret: number = next.length
): Change | null => {
  if (previous === next) {
    return null;
  }

  const shortest = Math.min(previous.length, next.length);
  const suffixLimit = Math.min(shortest, Math.max(next.length - caret, 0));
  let suffix = 0;

  while (
    suffix < suffixLimit &&
    previous[previous.length - 1 - suffix] === next[next.length - 1 - suffix]
  ) {
    suffix += 1;
  }

  // Two astral characters may share one half; never split a pair.
  if (isLowSurrogate(next.charCodeAt(next.length - suffix))) {
    suffix -= 1;
  }

  let prefix = 0;

  while (prefix < shortest - suffix && previous[prefix] === next[prefix]) {
    prefix += 1;
  }

  if (isHighSurrogate(next.charCodeAt(prefix - 1))) {
    prefix -= 1;
  }

  return {
    start: prefix,
    previousEnd: previous.length - suffix,
    nextEnd: next.length - suffix
  };
};

export const planAccept = (
  value: string,
  candidate: Insertable
): Acceptance => {
  const { newText } = candidate.edit;
  const range = clampSpan(value, candidate.edit.range);
  const inserted = { start: range.start, end: range.start + newText.length };
  const stops = [...candidate.tabStops]
    .sort((left, right) => left.index - right.index)
    .map((stop) => {
      const span = clampSpan(newText, stop.range);

      return { start: range.start + span.start, end: range.start + span.end };
    });

  return {
    range,
    newText,
    value: value.slice(0, range.start) + newText + value.slice(range.end),
    inserted,
    stops,
    selection: stops[0] ?? { start: inserted.end, end: inserted.end },
    change: {
      start: range.start,
      previousEnd: range.end,
      nextEnd: inserted.end
    }
  };
};
