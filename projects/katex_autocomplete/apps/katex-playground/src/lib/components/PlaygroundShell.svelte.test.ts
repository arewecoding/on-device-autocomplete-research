// @vitest-environment jsdom

import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { describe, expect, it, vi } from "vitest";

import type {
  PlaygroundHealthResponse,
  PlaygroundInspectResponse
} from "$lib/contracts";
import type { PlaygroundClient } from "$lib/services/playground-client";

import PlaygroundShell from "./PlaygroundShell.svelte";

const HEALTH: PlaygroundHealthResponse = {
  status: "ready",
  localOnly: true,
  workspace: "@arewecoding/katex-autocomplete-workspace",
  runtime: {
    node: "v22.0.0"
  },
  capabilities: {
    positionEncoding: "utf-16",
    textDocumentSync: "full",
    completionProvider: {
      triggerCharacters: ["\\", "_", "^", "{", "}"],
      resolveProvider: false
    },
    diagnosticProvider: {
      interFileDependencies: false,
      workspaceDiagnostics: false
    }
  }
};

const createResponse = (
  text: string,
  candidateTexts: readonly string[],
  range: { start: number; end: number }
): PlaygroundInspectResponse => ({
  request: {
    source: text,
    selection: {
      start: range.end,
      end: range.end
    },
    scope: {
      kind: "document",
      scopeId: "test"
    },
    maxCandidates: 8
  },
  analysis: {
    replacementRange: range,
    activeCommand: text.startsWith("\\") ? text : undefined,
    activeCommandRange: text.startsWith("\\")
      ? {
          start: range.start,
          end: range.end
        }
      : undefined,
    openGroupCount: 0,
    openGroups: [],
    environmentStack: [],
    inMathMode: true,
    mode: "math",
    selectionLength: 0,
    sourceLength: text.length,
    rowIndex: 0,
    scannedWindow: {
      start: 0,
      end: text.length
    },
    truncated: false
  },
  validation: {
    valid: !text.endsWith("{"),
    diagnostics: text.endsWith("{")
      ? [
          {
            severity: "error",
            message: "Unclosed group.",
            range: {
              start: text.length - 1,
              end: text.length
            }
          }
        ]
      : []
  },
  completion: {
    requestId: "test",
    documentVersion: 1,
    selection: {
      start: range.end,
      end: range.end
    },
    diagnostics: [],
    candidates: candidateTexts.map((candidateText, index) => ({
      id: `candidate-${index}`,
      label: candidateText,
      kind: candidateText.includes("{") ? "snippet" : "command",
      source: "deterministic",
      score: 1 - index * 0.1,
      scoreEvidence: {
        prefix: 1
      },
      textEdit: {
        range,
        newText: candidateText
      },
      detail: `detail for ${candidateText}`
    }))
  },
  lsp: {
    diagnostics: [],
    capabilities: HEALTH.capabilities
  },
  preview: {
    html: "<span class=\"katex\">preview</span>"
  },
  metrics: {
    analysisMs: 0.2,
    validationMs: 0.2,
    completionMs: 0.3
  }
});

const createClient = (): PlaygroundClient => ({
  loadHealth: vi.fn(async () => HEALTH),
  inspect: vi.fn(async (request) => {
    if (request.text === "\\sq") {
      return createResponse("\\sq", ["\\sqrt{}", "\\square"], {
        start: 0,
        end: 3
      });
    }

    if (request.text === "\\e") {
      return createResponse("\\e", ["\\epsilon", "\\eta", "\\exists"], {
        start: 0,
        end: 2
      });
    }

    if (request.text === "\\fra + 1") {
      return createResponse("\\fra + 1", ["\\frac{}{}"], {
        start: 0,
        end: 4
      });
    }

    return createResponse(request.text, [], {
      start: request.selectionStart ?? request.cursor ?? request.text.length,
      end: request.selectionEnd ?? request.cursor ?? request.text.length
    });
  })
});

describe("PlaygroundShell", () => {
  it("opens a dropdown on a matching prefix", async () => {
    render(PlaygroundShell, {
      client: createClient(),
      initialSource: "\\sq"
    });

    expect(await screen.findByRole("listbox", { name: "Completion suggestions" })).toBeTruthy();
    expect(screen.getByRole("option", { name: /\\sqrt/ })).toBeTruthy();
  });

  it("changes the active item with arrow navigation", async () => {
    render(PlaygroundShell, {
      client: createClient(),
      initialSource: "\\e"
    });

    const textbox = (await screen.findByRole("textbox", {
      name: "KaTeX source"
    })) as HTMLTextAreaElement;
    await screen.findByRole("listbox", { name: "Completion suggestions" });

    await fireEvent.keyDown(textbox, { key: "ArrowDown" });

    const options = screen.getAllByRole("option");
    expect(options[1]?.getAttribute("aria-selected")).toBe("true");
  });

  it("accepts the active suggestion with Tab", async () => {
    render(PlaygroundShell, {
      client: createClient(),
      initialSource: "\\sq"
    });

    const textbox = (await screen.findByRole("textbox", {
      name: "KaTeX source"
    })) as HTMLTextAreaElement;
    await screen.findByRole("listbox", { name: "Completion suggestions" });

    await fireEvent.keyDown(textbox, { key: "Tab" });

    await waitFor(() => {
      expect(textbox.value).toBe("\\sqrt{}");
    });
  });

  it("dismisses the dropdown with Escape", async () => {
    render(PlaygroundShell, {
      client: createClient(),
      initialSource: "\\sq"
    });

    const textbox = (await screen.findByRole("textbox", {
      name: "KaTeX source"
    })) as HTMLTextAreaElement;
    await screen.findByRole("listbox", { name: "Completion suggestions" });

    await fireEvent.keyDown(textbox, { key: "Escape" });

    await waitFor(() => {
      expect(screen.queryByRole("listbox", { name: "Completion suggestions" })).toBeNull();
    });
  });

  it("applies engine ranges for selection-aware replacement", async () => {
    render(PlaygroundShell, {
      client: createClient(),
      initialSource: "\\fra + 1",
      initialSelectionStart: 4,
      initialSelectionEnd: 4
    });

    const textbox = (await screen.findByRole("textbox", {
      name: "KaTeX source"
    })) as HTMLTextAreaElement;
    await screen.findByRole("listbox", { name: "Completion suggestions" });

    await fireEvent.keyDown(textbox, { key: "Tab" });

    await waitFor(() => {
      expect(textbox.value).toBe("\\frac{}{} + 1");
    });
  });
});
