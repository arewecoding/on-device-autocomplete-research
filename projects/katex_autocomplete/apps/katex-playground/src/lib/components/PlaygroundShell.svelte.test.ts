// @vitest-environment jsdom

import {
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
  within
} from "@testing-library/svelte";
import { afterEach, beforeAll, describe, expect, it, vi } from "vitest";

import {
  createEngine,
  KatexError,
  type EngineOptions,
  type KatexEngine
} from "@arewecoding/katex-complete-wasm";
import { initNode } from "@arewecoding/katex-complete-wasm/node";

import type { LoadEngine } from "$lib/engine/session";

import PlaygroundShell from "./PlaygroundShell.svelte";

beforeAll(async () => {
  await initNode();
});

afterEach(() => {
  cleanup();
});

/** The real engine, with every `complete` request recorded. */
const recording = () => {
  const requests: Parameters<KatexEngine["complete"]>[0][] = [];
  const built: EngineOptions[] = [];
  const loadEngine: LoadEngine = async (options) => {
    const engine = createEngine(options);

    built.push(options);

    return {
      complete: (request) => {
        requests.push(request);
        return engine.complete(request);
      },
      check: (request) => engine.check(request),
      analyze: (request) => engine.analyze(request),
      dispose: () => engine.dispose()
    };
  };

  return { requests, built, loadEngine };
};

const ready = async () => {
  await waitFor(() => {
    expect(screen.getByRole("status").textContent).toContain("Ready");
  });
};

const mount = async (source = "", cursor?: number) => {
  const recorded = recording();

  render(PlaygroundShell, {
    loadEngine: recorded.loadEngine,
    initialSource: source,
    ...(cursor === undefined ? {} : { initialSelectionStart: cursor })
  });
  await ready();

  const editor = screen.getByRole<HTMLTextAreaElement>("textbox", {
    name: "KaTeX source"
  });

  return { ...recorded, editor };
};

/** Types at the caret, as one input event. */
const type = async (editor: HTMLTextAreaElement, text: string) => {
  editor.setRangeText(
    text,
    editor.selectionStart,
    editor.selectionEnd,
    "end"
  );
  await fireEvent.input(editor);
};

const press = (
  editor: HTMLTextAreaElement,
  key: string,
  extra: KeyboardEventInit = {}
) => fireEvent.keyDown(editor, { key, ...extra });

const list = () =>
  screen.queryByRole("listbox", { name: "Completion suggestions" });

const options = () => within(list()!).getAllByRole("option");

const selection = (editor: HTMLTextAreaElement) => [
  editor.selectionStart,
  editor.selectionEnd
];

const panel = (name: string) => screen.getByRole("region", { name });

const choose = (name: string, value: string) =>
  fireEvent.change(screen.getByLabelText(name), { target: { value } });

const previewHtml = () => screen.getByTestId("preview-html").innerHTML;

describe("PlaygroundShell", () => {
  it("opens the list while typing", async () => {
    const { editor } = await mount();

    expect(list()).toBeNull();
    await type(editor, "\\sq");

    expect(options()[0]?.textContent).toContain("\\sqrt");
  });

  it("moves with the arrows, which lets Enter accept", async () => {
    const { editor } = await mount("\\al");

    await press(editor, "ArrowDown");
    expect(options()[1]?.getAttribute("aria-selected")).toBe("true");

    await press(editor, "ArrowUp");
    // `false` from fireEvent means that the default was prevented.
    expect(await press(editor, "Enter")).toBe(false);
    expect(editor.value).toBe("\\alpha");
    expect(list()).toBeNull();
  });

  it("leaves Enter alone without a preselection", async () => {
    const { editor } = await mount("x_");

    expect(list()).not.toBeNull();
    expect(await press(editor, "Enter")).toBe(true);
    expect(editor.value).toBe("x_");
  });

  it("closes the list, then ends the session, with Escape", async () => {
    const { editor } = await mount("\\fr");

    await press(editor, "Tab");
    await type(editor, "\\al");
    expect(list()).not.toBeNull();

    expect(await press(editor, "Escape")).toBe(false);
    expect(list()).toBeNull();
    expect(await press(editor, "Escape")).toBe(false);
    // Nothing is left to take Tab.
    expect(await press(editor, "Tab")).toBe(true);
  });

  it("walks the tab stops of an accepted snippet", async () => {
    const { editor } = await mount("\\fr");

    await press(editor, "Tab");
    expect(editor.value).toBe("\\frac{}{}");
    expect(selection(editor)).toEqual([6, 6]);

    await type(editor, "\\alp");
    await press(editor, "Tab");
    expect(editor.value).toBe("\\frac{\\alpha}{}");

    // The exact command returns itself, and does not take Tab again.
    await press(editor, "Tab");
    expect(selection(editor)).toEqual([14, 14]);

    // Back on the first stop, which grew around what was typed in it.
    await press(editor, "Tab", { shiftKey: true });
    expect(selection(editor)).toEqual([6, 12]);
  });

  it("accepts a row by click", async () => {
    const { editor } = await mount("\\sq");

    await fireEvent.click(within(options()[0]!).getByRole("button"));

    expect(editor.value).toBe("\\sqrt{}");
    expect(selection(editor)).toEqual([6, 6]);
  });

  it("inserts through execCommand when the document has it", async () => {
    const { editor } = await mount("\\sq");
    const execCommand = vi.fn((_command: string, _ui: boolean, text: string) => {
      editor.setRangeText(
        text,
        editor.selectionStart,
        editor.selectionEnd,
        "end"
      );
      void fireEvent.input(editor);
      return true;
    });

    Object.assign(document, { execCommand });
    try {
      await press(editor, "Tab");
    } finally {
      Reflect.deleteProperty(document, "execCommand");
    }

    expect(execCommand).toHaveBeenCalledWith("insertText", false, "\\sqrt{}");
    expect(editor.value).toBe("\\sqrt{}");
    expect(selection(editor)).toEqual([6, 6]);
    expect(list()).toBeNull();
  });

  it("asks again after a caret move without an input event", async () => {
    const { editor, requests } = await mount("\\sq");
    const count = requests.length;

    editor.focus();
    editor.setSelectionRange(1, 1);
    await fireEvent.select(editor);

    expect(requests).toHaveLength(count + 1);
    expect(requests.at(-1)?.selection).toEqual({ start: 1, end: 1 });
    expect(list()).toBeNull();

    // Nothing differs, so nothing runs.
    await fireEvent.keyUp(editor, { key: "Home" });
    await fireEvent.pointerUp(editor);
    expect(requests).toHaveLength(count + 1);
  });

  it("opens the list with Ctrl+Space", async () => {
    const { editor, requests } = await mount("\\sq");

    await press(editor, "Escape");
    await press(editor, " ", { ctrlKey: true });

    expect(list()).not.toBeNull();
    expect(requests.at(-1)?.trigger).toBe("invoked");
  });

  it("runs once after a composition, and ignores its keys", async () => {
    const { editor, requests } = await mount();
    const count = requests.length;

    await fireEvent.compositionStart(editor);
    editor.value = "\\sq";
    editor.setSelectionRange(3, 3);
    await fireEvent.input(editor, { isComposing: true });
    expect(await press(editor, "Tab", { isComposing: true })).toBe(true);
    expect(requests).toHaveLength(count);

    await fireEvent.compositionEnd(editor);

    expect(requests).toHaveLength(count + 1);
    expect(list()).not.toBeNull();
  });

  it("applies the closer with Ctrl+Enter and with its button", async () => {
    const { editor } = await mount("\\frac{a");

    expect(list()).toBeNull();
    await press(editor, "Enter", { ctrlKey: true });
    expect(editor.value).toBe("\\frac{a}{}");

    await choose("Preset", "left");
    await fireEvent.click(
      screen.getByRole("button", { name: "Close with \\right)" })
    );
    expect(editor.value).toBe("\\left(\\right)");
  });

  it("wraps a selection", async () => {
    const { editor } = await mount("abc");

    editor.focus();
    editor.setSelectionRange(0, 3);
    await fireEvent.select(editor);
    await press(editor, " ", { ctrlKey: true });
    await press(editor, "Tab");

    expect(editor.value).toBe("(abc)");
  });

  it("changes check and preview with Strictness", async () => {
    const { editor } = await mount();

    await type(editor, "é");
    await waitFor(() => expect(previewHtml()).toContain("katex"));
    expect(panel("Check").textContent).toContain("No problems found.");

    await choose("Strictness", "error");

    await waitFor(() => {
      expect(panel("Check").textContent).toContain("invalidCharacter");
      expect(previewHtml()).toContain("<pre>");
    });
    expect(panel("Preview").textContent).not.toContain("disagree");
  });

  it("changes check and preview with the math mode", async () => {
    await mount("\\tag{1} x");

    expect(panel("Check").textContent).toContain("displayOnly");

    await choose("Math mode", "display");

    expect(panel("Check").textContent).toContain("No problems found.");
    await waitFor(() => expect(previewHtml()).toContain("katex-display"));
  });

  it("marks where KaTeX and check disagree", async () => {
    await mount("\\def\\x{1}\\x");

    await choose("Definitions", "refuse");

    await waitFor(() => {
      expect(panel("Check").textContent).toContain("definitionRefused");
      expect(panel("Preview").textContent).toContain("disagree");
    });
  });

  it("builds macros into the engine and keeps it on a macro error", async () => {
    const { built } = await mount("\\RR");
    const setMacros = async (value: string) => {
      const box = screen.getByRole("textbox", { name: "Macros" });

      await fireEvent.input(box, { target: { value } });
      await fireEvent.change(box);
    };

    expect(panel("Check").textContent).toContain("unknownCommand");

    await setMacros("\\RR=\\mathbb{R}");
    await waitFor(() => {
      expect(panel("Check").textContent).toContain("No problems found.");
    });

    await setMacros("\\x={");
    await waitFor(() => screen.getByText(/invalidMacro:/));

    expect(panel("Check").textContent).toContain("No problems found.");
    expect(built.at(-1)?.macros).toEqual([
      { name: "\\RR", expansion: "\\mathbb{R}" }
    ]);
  });

  it("limits the candidate count", async () => {
    const { requests } = await mount("\\s");

    await choose("Candidate count", "99");
    expect(requests.at(-1)?.maxCandidates).toBe(50);

    await choose("Candidate count", "2");
    expect(requests.at(-1)?.maxCandidates).toBe(2);
    expect(
      within(panel("Completions")).getAllByRole("listitem")
    ).toHaveLength(2);
  });

  it("selects the span of a clicked diagnostic", async () => {
    const { editor, requests } = await mount("a}b");

    await fireEvent.click(
      within(panel("Check")).getByRole("button", { name: /unmatchedCloser/ })
    );

    expect(selection(editor)).toEqual([1, 2]);
    expect(requests.at(-1)?.selection).toEqual({ start: 1, end: 2 });
  });

  it("selects a span that follows astral characters", async () => {
    const { editor } = await mount("\\text{𝑥}}");

    await fireEvent.click(
      within(panel("Check")).getByRole("button", { name: /unmatchedCloser/ })
    );

    expect(selection(editor)).toEqual([9, 10]);
  });

  it("puts the caret back when an accept is undone", async () => {
    const { editor } = await mount("x+\\fr");

    await press(editor, "Tab");
    // As Chromium undoes: the old text, with the replaced range selected.
    editor.value = "x+\\fr";
    editor.setSelectionRange(2, 5);
    await fireEvent.input(editor, { inputType: "historyUndo" });

    expect(selection(editor)).toEqual([5, 5]);
  });

  it("returns to the chosen mode after a preset that sets one", async () => {
    await mount();
    const mode = screen.getByLabelText<HTMLSelectElement>("Math mode");

    await choose("Preset", "aligned");
    expect(mode.value).toBe("display");

    await choose("Preset", "sqrt");
    expect(mode.value).toBe("inline");
  });

  it("says which word the closers replace", async () => {
    await mount("\\alpha+\\be");

    expect(panel("At the cursor").textContent?.replace(/\s+/g, " ")).toContain(
      "(replaces \\be at 7–10)"
    );
  });

  it("offers a reload when the engine crashes", async () => {
    const loadEngine: LoadEngine = async (wanted) => {
      const engine = createEngine(wanted);

      return {
        complete: (request) => {
          if (request.source.includes("boom")) {
            throw new KatexError("crashed", "the engine trapped");
          }
          return engine.complete(request);
        },
        check: (request) => engine.check(request),
        analyze: (request) => engine.analyze(request),
        dispose: () => engine.dispose()
      };
    };

    render(PlaygroundShell, { loadEngine, initialSource: "" });
    await ready();
    await type(
      screen.getByRole<HTMLTextAreaElement>("textbox", {
        name: "KaTeX source"
      }),
      "boom"
    );

    expect(screen.getByRole("status").textContent).toContain("crashed");
    expect(screen.getByRole("button", { name: "Reload" })).toBeTruthy();
  });

  it("recovers on Retry although the macro box holds a bad macro", async () => {
    let fail = false;
    const loadEngine: LoadEngine = async (wanted) => {
      const engine = createEngine(wanted);

      return {
        complete: (request) => {
          if (fail) {
            fail = false;
            throw new Error("one bad call");
          }
          return engine.complete(request);
        },
        check: (request) => engine.check(request),
        analyze: (request) => engine.analyze(request),
        dispose: () => engine.dispose()
      };
    };

    render(PlaygroundShell, { loadEngine });
    await ready();
    const box = screen.getByRole("textbox", { name: "Macros" });
    await fireEvent.input(box, { target: { value: "\\x={" } });
    await fireEvent.change(box);
    await screen.findByText(/invalidMacro:/);

    fail = true;
    await choose("Preset", "greek");
    await fireEvent.click(screen.getByRole("button", { name: "Retry" }));

    await ready();
    expect(screen.getByText(/invalidMacro:/)).toBeTruthy();
  });

  it("clamps a candidate count of 0 to 1", async () => {
    const { requests } = await mount("\\s");

    await choose("Candidate count", "0");

    expect(requests.at(-1)?.maxCandidates).toBe(1);
  });

  it("shows the analysis, the timing and the JSON", async () => {
    await mount("\\frac{a");

    expect(panel("At the cursor").textContent).toContain("\\frac argument 0");
    expect(screen.getByLabelText("Timing").textContent).toMatch(
      /load .+ ms, new .+ ms/
    );

    await fireEvent.click(
      screen.getByRole("button", { name: "Measure this input" })
    );
    expect(screen.getByLabelText("Timing").textContent).toContain(
      "mean of 200 calls"
    );

    await fireEvent.click(
      screen.getByRole("button", { name: "Show request/response JSON" })
    );
    expect(screen.getByText(/"source": "\\\\frac\{a"/)).toBeTruthy();
  });

  it("offers a retry when the engine does not load", async () => {
    let attempts = 0;
    const loadEngine: LoadEngine = async (wanted) => {
      attempts += 1;
      if (attempts === 1) {
        throw new Error("no wasm here");
      }
      return createEngine(wanted);
    };

    render(PlaygroundShell, { loadEngine });

    expect((await screen.findByRole("alert")).textContent).toContain(
      "no wasm here"
    );

    await fireEvent.click(screen.getByRole("button", { name: "Retry" }));
    await ready();
    expect(list()).not.toBeNull();
  });
});
