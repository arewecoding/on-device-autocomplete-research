import { describe, expect, it } from "vitest";

import {
  classifyChange,
  CLOSED_LIST,
  decideKey,
  listFor,
  type KeyContext,
  type KeyInput
} from "./keys";
import type { SnippetSession } from "./snippet-session";

const press = (key: string, extra: Partial<KeyInput> = {}): KeyInput => ({
  key,
  shiftKey: false,
  ctrlKey: false,
  altKey: false,
  metaKey: false,
  isComposing: false,
  ...extra
});

const open = { open: true, active: 0, navigated: false };

const session: SnippetSession = {
  bounds: { start: 0, end: 9 },
  stops: [
    { start: 6, end: 6 },
    { start: 8, end: 8 }
  ],
  active: 0
};

const context = (extra: Partial<KeyContext> = {}): KeyContext => ({
  list: open,
  candidateCount: 3,
  preselect: false,
  hasClose: false,
  session: null,
  ...extra
});

const closed = (extra: Partial<KeyContext> = {}) =>
  context({ list: CLOSED_LIST, ...extra });

const byDefault = { type: "default" };

describe("Tab", () => {
  it("accepts the active row whenever the list is open", () => {
    expect(decideKey(press("Tab"), context())).toEqual({
      type: "accept",
      index: 0
    });
    expect(
      decideKey(
        press("Tab"),
        context({ list: { ...open, active: 2 }, session })
      )
    ).toEqual({ type: "accept", index: 2 });
  });

  it("walks the session when the list is closed, else leaves", () => {
    expect(decideKey(press("Tab"), closed({ session }))).toEqual({
      type: "nextStop"
    });
    expect(decideKey(press("Tab"), closed())).toEqual(byDefault);
  });

  it("goes back with Shift only, and never accepts", () => {
    const back = press("Tab", { shiftKey: true });

    expect(decideKey(back, context())).toEqual(byDefault);
    expect(decideKey(back, closed({ session }))).toEqual(byDefault);
    expect(
      decideKey(back, closed({ session: { ...session, active: 1 } }))
    ).toEqual({ type: "previousStop" });
  });
});

describe("a response that changed under the open list", () => {
  it("stays within the rows that exist", () => {
    const past = context({ list: { ...open, active: 5 }, preselect: true });
    const last = { type: "accept", index: 2 };

    expect(decideKey(press("Tab"), past)).toEqual(last);
    expect(decideKey(press("Enter"), past)).toEqual(last);
    expect(decideKey(press("ArrowDown"), past)).toMatchObject({
      list: { active: 0 }
    });
  });

  it("treats a list without rows as closed", () => {
    const empty = context({ candidateCount: 0, preselect: true });

    for (const key of ["Tab", "Enter", "ArrowDown", "Escape"]) {
      expect(decideKey(press(key), empty)).toEqual(byDefault);
    }
  });
});

describe("Enter", () => {
  it("accepts only on preselect or after navigating", () => {
    expect(decideKey(press("Enter"), context())).toEqual(byDefault);
    expect(decideKey(press("Enter"), context({ preselect: true }))).toEqual({
      type: "accept",
      index: 0
    });
    expect(
      decideKey(
        press("Enter"),
        context({ list: { open: true, active: 1, navigated: true } })
      )
    ).toEqual({ type: "accept", index: 1 });
  });

  it("is a newline with Shift or with the list closed", () => {
    expect(
      decideKey(
        press("Enter", { shiftKey: true }),
        context({ preselect: true })
      )
    ).toEqual(byDefault);
    expect(decideKey(press("Enter"), closed({ preselect: true }))).toEqual(
      byDefault
    );
  });

  it("applies the closer with Ctrl, list open or not", () => {
    const key = press("Enter", { ctrlKey: true });

    expect(decideKey(key, closed({ hasClose: true }))).toEqual({
      type: "applyCloser"
    });
    expect(decideKey(key, context({ hasClose: true }))).toEqual({
      type: "applyCloser"
    });
    expect(decideKey(key, context({ preselect: true }))).toEqual(byDefault);
  });
});

describe("arrows, Escape and Ctrl+Space", () => {
  it("moves with wrapping and marks the list navigated", () => {
    expect(decideKey(press("ArrowUp"), context())).toEqual({
      type: "move",
      list: { open: true, active: 2, navigated: true }
    });
    expect(
      decideKey(press("ArrowDown"), context({ list: { ...open, active: 2 } }))
    ).toEqual({
      type: "move",
      list: { open: true, active: 0, navigated: true }
    });
    expect(decideKey(press("ArrowDown"), closed())).toEqual(byDefault);
    expect(
      decideKey(press("ArrowDown", { shiftKey: true }), context())
    ).toEqual(byDefault);
  });

  it("closes the list first, then ends the session, then does nothing", () => {
    expect(decideKey(press("Escape"), context({ session }))).toEqual({
      type: "dismissList"
    });
    expect(decideKey(press("Escape"), closed({ session }))).toEqual({
      type: "endSession"
    });
    expect(decideKey(press("Escape"), closed())).toEqual(byDefault);
  });

  it("invokes with Ctrl+Space", () => {
    expect(decideKey(press(" ", { ctrlKey: true }), closed())).toEqual({
      type: "invoke"
    });
    expect(decideKey(press(" "), closed())).toEqual(byDefault);
  });

  it("leaves AltGr and Meta chords alone", () => {
    expect(
      decideKey(press(" ", { ctrlKey: true, altKey: true }), closed())
    ).toEqual(byDefault);
    expect(decideKey(press("Tab", { metaKey: true }), context())).toEqual(
      byDefault
    );
  });
});

describe("composition", () => {
  it("ignores every key while an input method composes", () => {
    const busy = context({ preselect: true, hasClose: true, session });

    for (const key of ["Tab", "Enter", "Escape", "ArrowDown"]) {
      expect(decideKey(press(key, { isComposing: true }), busy)).toEqual(
        byDefault
      );
      expect(decideKey(press(key, { keyCode: 229 }), busy)).toEqual(byDefault);
    }
  });
});

describe("list visibility", () => {
  const response = (...texts: string[]) => ({
    candidates: texts.map((newText) => ({
      edit: { range: { start: 0, end: 6 }, newText }
    }))
  });

  it("opens on an edit with something to offer", () => {
    expect(listFor("edit", "\\alp", response("\\alpha"))).toEqual(open);
  });

  it("does not offer an exact command again, unless invoked", () => {
    const exact = response("\\alpha", "\\Alpha");

    expect(listFor("edit", "\\alpha", exact)).toEqual(CLOSED_LIST);
    expect(listFor("invoke", "\\alpha", exact)).toEqual(open);

    // So Tab goes on to the next stop instead of accepting again.
    expect(decideKey(press("Tab"), closed({ session }))).toEqual({
      type: "nextStop"
    });
  });

  it("compares the replaced text after an astral character", () => {
    const candidates = [
      { edit: { range: { start: 2, end: 5 }, newText: "\\pi" } }
    ];

    expect(listFor("edit", "\u{1d465}\\pi", { candidates })).toEqual(
      CLOSED_LIST
    );
  });

  it("stays closed with only a closer", () => {
    const onlyClose = { candidates: [], close: { edit: {} } };

    expect(listFor("edit", "{a", onlyClose)).toEqual(CLOSED_LIST);
    expect(listFor("invoke", "{a", onlyClose)).toEqual(CLOSED_LIST);
  });

  it("closes on accept, dismiss and a caret move", () => {
    for (const cause of ["accept", "dismiss", "caret"] as const) {
      expect(listFor(cause, "\\alp", response("\\alpha"))).toEqual(CLOSED_LIST);
    }
  });

  it("sorts changes into edits, caret moves and nothing", () => {
    const before = { value: "ab", selection: { start: 1, end: 1 } };

    expect(classifyChange(before, { ...before })).toBe("none");
    expect(
      classifyChange(before, { ...before, selection: { start: 1, end: 2 } })
    ).toBe("caret");
    expect(classifyChange(before, { ...before, value: "abc" })).toBe("edit");
  });
});
