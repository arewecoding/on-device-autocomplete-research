// @vitest-environment jsdom

import { fireEvent, render, screen, waitFor } from "@testing-library/svelte";
import { beforeEach, describe, expect, it, vi } from "vitest";

import type {
  PlaygroundHealthResponse,
  PlaygroundInspectResponse
} from "$lib/contracts";
import type { PlaygroundClient } from "$lib/services/playground-client";

import PlaygroundShell from "./PlaygroundShell.svelte";

type InspectRequest = Parameters<PlaygroundClient["inspect"]>[0];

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

const inspectCalls: InspectRequest[] = [];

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
    inspectCalls.push(request);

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

    if (request.text === "\\RR") {
      return {
        ...createResponse("\\RR", [], {
          start: 0,
          end: 3
        }),
        validation: {
          valid: true,
          diagnostics: []
        },
        preview: {
          html: "<span class=\"katex\">R</span>"
        }
      };
    }

    if (request.text === "\\frac{\n") {
      return {
        ...createResponse("\\frac{\n", [], {
          start: 6,
          end: 6
        }),
        validation: {
          valid: false,
          diagnostics: [
            {
              severity: "error" as const,
              message: "Unclosed group.",
              range: {
                start: 5,
                end: 6
              }
            }
          ]
        },
        lsp: {
          diagnostics: [
            {
              severity: "error" as const,
              message: "Standalone KaTeX LSP currently supports exactly one physical line.",
              range: {
                start: { line: 0, character: 6 },
                end: { line: 1, character: 0 }
              }
            }
          ],
          capabilities: HEALTH.capabilities
        },
        preview: {
          html: "<pre>error</pre>",
          error: "Standalone KaTeX LSP currently supports exactly one physical line."
        }
      };
    }

    return createResponse(request.text, [], {
      start: request.selectionStart ?? request.cursor ?? request.text.length,
      end: request.selectionEnd ?? request.cursor ?? request.text.length
    });
  })
});

describe("PlaygroundShell", () => {
  beforeEach(() => {
    inspectCalls.length = 0;
  });

  it("opens a dropdown on a matching prefix", async () => {
    render(PlaygroundShell, {
      client: createClient(),
      initialSource: "\\sq"
    });

    expect(
      await screen.findByRole("listbox", { name: "Completion suggestions" })
    ).toBeTruthy();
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
    const listbox = await screen.findByRole("listbox", {
      name: "Completion suggestions"
    });

    textbox.focus();
    await fireEvent.keyDown(textbox, {
      key: "ArrowDown",
      code: "ArrowDown"
    });

    await waitFor(() => {
      const options = listbox.querySelectorAll('[role="option"]');
      expect(options[1]?.getAttribute("aria-selected")).toBe("true");
    });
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
      expect(
        screen.queryByRole("listbox", { name: "Completion suggestions" })
      ).toBeNull();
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

  it("forwards macros and scope controls to the app client", async () => {
    render(PlaygroundShell, {
      client: createClient(),
      initialSource: "\\RR"
    });

    const macroEditor = (await screen.findByRole("textbox", {
      name: "Optional macros"
    })) as HTMLTextAreaElement;
    const scopeKind = screen.getByRole("combobox", { name: "Scope kind" });
    const scopeId = screen.getByRole("textbox", { name: "Scope ID" });
    const candidateCount = screen.getByRole("spinbutton", {
      name: "Candidate count"
    });

    await fireEvent.input(macroEditor, {
      target: { value: "\\RR=\\mathbb{R}" }
    });
    await fireEvent.blur(macroEditor);
    await fireEvent.change(scopeKind, { target: { value: "workspace" } });
    await fireEvent.input(scopeId, { target: { value: "vault-a" } });
    await fireEvent.blur(scopeId);
    await fireEvent.input(candidateCount, { target: { value: "3" } });
    await fireEvent.blur(candidateCount);

    await waitFor(() => {
      const lastCall = inspectCalls.at(-1);
      expect(lastCall?.scopeKind).toBe("workspace");
      expect(lastCall?.scopeId).toBe("vault-a");
      expect(lastCall?.maxCandidates).toBe(3);
      expect(lastCall?.macros).toEqual([
        {
          name: "\\RR",
          expansion: "\\mathbb{R}"
        }
      ]);
    });
  });

  it("renders validation diagnostics, lsp diagnostics, and updated preview content", async () => {
    render(PlaygroundShell, {
      client: createClient(),
      initialSource: "\\frac{\n"
    });

    expect(await screen.findByText("Unclosed group.")).toBeTruthy();
    expect(
      screen.getAllByText(
        "Standalone KaTeX LSP currently supports exactly one physical line."
      ).length
    ).toBe(2);
    expect(screen.getByText("error")).toBeTruthy();
  });

  it("shows request and response JSON in the debug drawer", async () => {
    render(PlaygroundShell, {
      client: createClient(),
      initialSource: "\\sq"
    });

    const toggle = await screen.findByRole("button", {
      name: "Show request/response JSON"
    });

    await fireEvent.click(toggle);

    expect(screen.getByText("Request")).toBeTruthy();
    expect(screen.getByText("Response")).toBeTruthy();
    expect(screen.getByText(/"text": "\\\\sq"/)).toBeTruthy();
  });
});
