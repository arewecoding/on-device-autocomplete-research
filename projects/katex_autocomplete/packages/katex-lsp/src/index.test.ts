import { describe, expect, it } from "vitest";

import { createLspSession, STANDALONE_LSP_CAPABILITIES } from "./index.js";

describe("standalone LSP session", () => {
  it("returns deterministic completion items for an open document", async () => {
    const session = createLspSession();
    session.openDocument({
      uri: "file:///note.katex",
      version: 1,
      text: "\\sq",
      scope: {
        kind: "document",
        scopeId: "note-1"
      }
    });

    const result = await session.getCompletion("file:///note.katex", {
      line: 0,
      character: 3
    });

    expect(result.documentVersion).toBe(1);
    expect(result.items[0]?.textEdit.newText).toBe("\\sqrt{}");
  });

  it("maps validation problems into diagnostics", () => {
    const session = createLspSession();
    session.openDocument({
      uri: "file:///broken.katex",
      version: 1,
      text: "\\frac{",
      scope: {
        kind: "document",
        scopeId: "note-2"
      }
    });

    const diagnostics = session.getDiagnostics("file:///broken.katex");

    expect(diagnostics.length).toBeGreaterThan(0);
    expect(diagnostics[0]?.severity).toBe("error");
  });

  it("rejects stale document updates", () => {
    const session = createLspSession();
    session.openDocument({
      uri: "file:///stale.katex",
      version: 2,
      text: "\\sq",
      scope: {
        kind: "document",
        scopeId: "note-3"
      }
    });

    expect(() =>
      session.updateDocument({
        uri: "file:///stale.katex",
        version: 2,
        text: "\\sqrt",
        scope: {
          kind: "document",
          scopeId: "note-3"
        }
      })
    ).toThrow(/stale document version/i);
  });

  it("reports single-line-only diagnostics for multiline documents", () => {
    const session = createLspSession();
    session.openDocument({
      uri: "file:///multiline.katex",
      version: 1,
      text: "\\alpha\n\\beta",
      scope: {
        kind: "document",
        scopeId: "note-4"
      }
    });

    const diagnostics = session.getDiagnostics("file:///multiline.katex");
    expect(
      diagnostics.some((diagnostic) => diagnostic.code === "single-line-only")
    ).toBe(true);
  });

  it("forwards document macros into validation and completion flows", async () => {
    const session = createLspSession();
    session.openDocument({
      uri: "file:///macro.katex",
      version: 1,
      text: "\\RR + \\sq",
      scope: {
        kind: "document",
        scopeId: "note-5"
      },
      macros: [
        {
          name: "\\RR",
          expansion: "\\mathbb{R}"
        }
      ]
    });

    const diagnostics = session.getDiagnostics("file:///macro.katex");
    const result = await session.getCompletion("file:///macro.katex", {
      line: 0,
      character: 9
    });

    expect(diagnostics.every((diagnostic) => diagnostic.code !== "unknown-command")).toBe(true);
    expect(result.items[0]?.textEdit.newText).toBe("\\sqrt{}");
  });

  it("removes document state after close", () => {
    const session = createLspSession();
    session.openDocument({
      uri: "file:///close-me.katex",
      version: 1,
      text: "\\sq",
      scope: {
        kind: "document",
        scopeId: "note-6"
      }
    });

    session.closeDocument("file:///close-me.katex");

    expect(session.getDocument("file:///close-me.katex")).toBeNull();
    expect(() => session.getDiagnostics("file:///close-me.katex")).toThrow(/not open/i);
  });

  it("exposes stable standalone capabilities", () => {
    const session = createLspSession();

    expect(session.capabilities()).toEqual(STANDALONE_LSP_CAPABILITIES);
    expect(STANDALONE_LSP_CAPABILITIES.positionEncoding).toBe("utf-16");
  });
});
