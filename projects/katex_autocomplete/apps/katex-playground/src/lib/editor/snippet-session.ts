/**
 * The tab-stop session: the stops of an accepted snippet, as absolute UTF-16
 * ranges. `null` means that there is no session.
 *
 * @module
 */
import { diffText, type Acceptance, type Change, type Span } from "./edits";

export interface SnippetSession {
  /** The inserted text; leaving it ends the session. */
  readonly bounds: Span;
  /** In visiting order. */
  readonly stops: readonly Span[];
  /** The index in `stops` of the stop last moved to. */
  readonly active: number;
}

export interface SessionMove {
  readonly session: SnippetSession | null;
  /** What to select. */
  readonly selection: Span;
}

/** A session on the first stop, which `acceptance.selection` selects. */
export const startSession = (acceptance: Acceptance): SnippetSession | null =>
  acceptance.stops.length === 0
    ? null
    : { bounds: acceptance.inserted, stops: acceptance.stops, active: 0 };

const contains = (outer: Span, start: number, end: number): boolean =>
  outer.start <= start && end <= outer.end;

/**
 * Shifts the stops over an edit. It ends on an edit outside the bounds, and on
 * one that removes a whole stop with its surroundings, as undoing the accept
 * does.
 */
export const editSession = (
  session: SnippetSession,
  change: Change
): SnippetSession | null => {
  const { start, previousEnd, nextEnd } = change;
  const { bounds, stops, active } = session;
  const delta = nextEnd - previousEnd;
  const current = stops[active];

  if (!contains(bounds, start, previousEnd)) {
    return null;
  }

  // Typing just before or after the inserted text leaves it, unless the
  // active stop is at that edge.
  const atEdge =
    start === previousEnd && (start === bounds.start || start === bounds.end);

  if (atEdge && !(current && contains(current, start, previousEnd))) {
    return null;
  }

  const grower =
    current && contains(current, start, previousEnd)
      ? active
      : stops.findIndex((stop) => contains(stop, start, previousEnd));
  const grown = stops[grower];
  const swallows = (stop: Span): boolean =>
    start < stop.start && stop.end < previousEnd;

  if (!grown && stops.some(swallows)) {
    return null;
  }

  const shifted = stops.map((stop, index) => {
    // The edited stop grows, and so does every stop around it.
    if (grown && contains(stop, grown.start, grown.end)) {
      return { start: stop.start, end: stop.end + delta };
    }

    const before = stop.end <= start;
    const after = stop.start >= previousEnd;

    // An empty stop at the point of an insertion is both.
    if (before && !(after && index > active)) {
      return stop;
    }

    if (after) {
      return { start: stop.start + delta, end: stop.end + delta };
    }

    return {
      start: Math.min(stop.start, start),
      end: stop.end >= previousEnd ? stop.end + delta : nextEnd
    };
  });

  return {
    bounds: { start: bounds.start, end: bounds.end + delta },
    stops: shifted,
    active
  };
};

/**
 * The stop the selection is in: the active one, unless the selection left it or
 * is in a stop nested in it. Outside every stop the active one stays.
 */
const stopAt = (session: SnippetSession, { start, end }: Span): number => {
  const { stops, active } = session;
  const current = stops[active];
  const held = current && contains(current, start, end) ? current : null;
  let found = active;
  let size = Infinity;

  stops.forEach((stop, index) => {
    const inner = !held || (held.start < stop.start && stop.end < held.end);

    if (inner && contains(stop, start, end) && stop.end - stop.start < size) {
      found = index;
      size = stop.end - stop.start;
    }
  });

  return found;
};

/**
 * Follows the selection to its stop, so that Tab goes on from there. Ends the
 * session if the selection is not within the inserted text.
 */
export const moveCaret = (
  session: SnippetSession,
  selection: Span
): SnippetSession | null => {
  if (!contains(session.bounds, selection.start, selection.end)) {
    return null;
  }

  const active = stopAt(session, selection);

  return active === session.active ? session : { ...session, active };
};

/** The session after the editor changed by anything but an accept. */
export const updateSession = (
  session: SnippetSession | null,
  previous: string,
  next: string,
  selection: Span
): SnippetSession | null => {
  if (!session) {
    return null;
  }

  const change = diffText(previous, next, selection.end);
  const edited = change ? editSession(session, change) : session;

  return edited ? moveCaret(edited, selection) : null;
};

/**
 * The session after an accept. Inside a session the new stops go before the
 * remaining ones; an accept that leaves it starts over.
 */
export const acceptInSession = (
  session: SnippetSession | null,
  acceptance: Acceptance
): SnippetSession | null => {
  const outer = session ? editSession(session, acceptance.change) : null;

  if (!outer) {
    return startSession(acceptance);
  }

  if (acceptance.stops.length === 0) {
    return outer;
  }

  const next = outer.active + 1;

  return {
    bounds: outer.bounds,
    stops: [
      ...outer.stops.slice(0, next),
      ...acceptance.stops,
      ...outer.stops.slice(next)
    ],
    active: next
  };
};

/** Tab: the next stop, or the end of the inserted text, which ends it. */
export const nextStop = (session: SnippetSession): SessionMove => {
  const active = session.active + 1;
  const stop = session.stops[active];

  if (!stop) {
    const { end } = session.bounds;

    return { session: null, selection: { start: end, end } };
  }

  return { session: { ...session, active }, selection: stop };
};

export const hasPreviousStop = (session: SnippetSession): boolean =>
  session.active > 0;

/** Shift+Tab: the previous stop, or `null` on the first one. */
export const previousStop = (session: SnippetSession): SessionMove | null => {
  const active = session.active - 1;
  const stop = session.stops[active];

  return stop ? { session: { ...session, active }, selection: stop } : null;
};
