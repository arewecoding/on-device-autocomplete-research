import { describe, expect, it } from "vitest";

import { planAccept, type Insertable } from "./edits";
import {
  acceptInSession,
  moveCaret,
  nextStop,
  previousStop,
  startSession,
  updateSession,
  type SnippetSession
} from "./snippet-session";

const at = (position: number) => ({ start: position, end: position });

const frac = (start: number, end: number): Insertable => ({
  edit: { range: { start, end }, newText: "\\frac{}{}" },
  tabStops: [
    { index: 1, range: at(6) },
    { index: 2, range: at(8) }
  ]
});

const started = (): SnippetSession => {
  const session = startSession(planAccept("\\fra", frac(0, 4)));

  if (!session) {
    throw new Error("no session");
  }

  return session;
};

/** Types into the value as a textarea would, and follows the session. */
const type = (
  session: SnippetSession | null,
  value: string,
  start: number,
  end: number,
  text: string
) => {
  const next = value.slice(0, start) + text + value.slice(end);

  return {
    value: next,
    session: updateSession(session, value, next, at(start + text.length))
  };
};

describe("tab stops", () => {
  it("starts only for a candidate with stops", () => {
    const plain = planAccept("", {
      edit: { range: at(0), newText: "\\alpha" },
      tabStops: []
    });

    expect(startSession(plain)).toBeNull();
    expect(started().active).toBe(0);
  });

  it("visits the stops in order, then the end, and goes back", () => {
    const first = started();

    expect(previousStop(first)).toBeNull();

    const second = nextStop(first);
    expect(second.selection).toEqual(at(8));
    expect(previousStop(second.session!)?.selection).toEqual(at(6));

    const end = nextStop(second.session!);
    expect(end).toEqual({ session: null, selection: at(9) });
  });

  it("shifts later stops as a stop is filled, astral text included", () => {
    const typed = type(started(), "\\frac{}{}", 6, 6, "\u{1d465}");

    expect(typed.session?.stops).toEqual([{ start: 6, end: 8 }, at(10)]);
    expect(typed.session?.bounds).toEqual({ start: 0, end: 11 });
    expect(nextStop(typed.session!).selection).toEqual(at(10));
  });

  it("keeps a typed brace that repeats the next one inside the stop", () => {
    const typed = type(started(), "\\frac{}{}", 6, 6, "}");

    expect(typed.session?.stops).toEqual([{ start: 6, end: 7 }, at(9)]);
  });

  it("types over a filler", () => {
    const plan = planAccept("", {
      edit: { range: at(0), newText: "\\hspace{1em}" },
      tabStops: [{ index: 1, range: { start: 8, end: 11 } }]
    });
    const typed = type(startSession(plan), plan.value, 8, 11, "2");

    expect(typed.session?.stops).toEqual([{ start: 8, end: 9 }]);
    expect(nextStop(typed.session!).selection).toEqual(at(10));
  });

  it("ends when the caret leaves the inserted text", () => {
    const session = started();

    expect(moveCaret(session, at(9))).toBe(session);
    expect(moveCaret(session, at(10))).toBeNull();
    expect(moveCaret(session, { start: 0, end: 10 })).toBeNull();
  });

  it("ends on an edit outside the inserted text", () => {
    const session = startSession(planAccept("a \\fra b", frac(2, 6)));

    expect(type(session, "a \\frac{}{} b", 0, 0, "x").session).toBeNull();
    expect(type(session, "a \\frac{}{} b", 11, 11, "x").session).toBeNull();
    expect(type(session, "a \\frac{}{} b", 2, 2, "x").session).toBeNull();
    expect(type(session, "a \\frac{}{} b", 10, 12, "").session).toBeNull();
  });

  it("stays when the active stop is at the end of the text", () => {
    const plan = planAccept("x", {
      edit: { range: at(1), newText: "^" },
      tabStops: [{ index: 1, range: at(1) }]
    });
    const typed = type(startSession(plan), plan.value, 2, 2, "2");

    expect(typed.session?.stops).toEqual([{ start: 2, end: 3 }]);
  });

  it("puts the stops of an inner accept before the remaining ones", () => {
    const typed = type(started(), "\\frac{}{}", 6, 6, "\\fra");
    const inner = planAccept(typed.value, frac(6, 10));
    let session = acceptInSession(typed.session, inner);

    expect(inner.value).toBe("\\frac{\\frac{}{}}{}");
    expect(inner.selection).toEqual(at(12));
    expect(session?.active).toBe(1);
    expect(session?.stops).toEqual([
      { start: 6, end: 15 },
      at(12),
      at(14),
      at(17)
    ]);

    // Typing in an inner stop grows the outer one around it.
    const filled = type(session, inner.value, 12, 12, "ab");
    session = filled.session;
    expect(session?.stops).toEqual([
      { start: 6, end: 17 },
      { start: 12, end: 14 },
      at(16),
      at(19)
    ]);

    const second = nextStop(session!);
    expect(second.selection).toEqual(at(16));
    expect(nextStop(second.session!).selection).toEqual(at(19));
  });

  it("keeps the outer session over an accept without stops", () => {
    const typed = type(started(), "\\frac{}{}", 6, 6, "\\alp");
    const inner = planAccept(typed.value, {
      edit: { range: { start: 6, end: 10 }, newText: "\\alpha" },
      tabStops: []
    });
    const session = acceptInSession(typed.session, inner);

    expect(moveCaret(session!, inner.selection)).toBe(session);
    expect(nextStop(session!).selection).toEqual(at(14));
  });

  it("starts over when an accept is outside the session", () => {
    const value = "\\frac{}{} \\fra";
    const session = acceptInSession(started(), planAccept(value, frac(10, 14)));

    expect(session?.bounds).toEqual({ start: 10, end: 19 });
    expect(session?.stops).toHaveLength(2);
  });

  it("follows the caret into another stop", () => {
    const moved = moveCaret(started(), at(8));

    expect(moved?.active).toBe(1);

    const typed = type(moved, "\\frac{}{}", 8, 8, "y");

    expect(nextStop(typed.session!)).toEqual({
      session: null,
      selection: at(10)
    });
  });

  it("orders an inner accept by the stop the caret moved into", () => {
    const typed = type(
      moveCaret(started(), at(8)),
      "\\frac{}{}",
      8,
      8,
      "\\fra"
    );
    const inner = planAccept(typed.value, frac(8, 12));
    const session = acceptInSession(typed.session, inner);

    expect(session?.stops).toEqual([
      at(6),
      { start: 8, end: 17 },
      at(14),
      at(16)
    ]);
    expect(session?.active).toBe(2);
    expect(nextStop(nextStop(session!).session!)).toEqual({
      session: null,
      selection: at(18)
    });
  });

  it("ends when the accept is undone", () => {
    for (const selection of [at(4), { start: 0, end: 4 }]) {
      expect(
        updateSession(started(), "\\frac{}{}", "\\fra", selection)
      ).toBeNull();
    }
  });

  it("stays when a stop is emptied of its inner stops", () => {
    const typed = type(started(), "\\frac{}{}", 6, 6, "\\fra");
    const inner = planAccept(typed.value, frac(6, 10));
    const session = acceptInSession(typed.session, inner);
    const cleared = type(session, inner.value, 6, 15, "z");

    expect(cleared.session?.stops[0]).toEqual({ start: 6, end: 7 });
  });
});
