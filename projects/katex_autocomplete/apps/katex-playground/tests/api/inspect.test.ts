import { describe, expect, it } from "vitest";

import { POST } from "../../src/routes/api/inspect/+server.js";

describe("POST /api/inspect", () => {
  it("returns analyzer, validation, preview, and completion data for a local request", async () => {
    const response = await POST({
      request: new Request("http://localhost/api/inspect", {
        method: "POST",
        headers: {
          "Content-Type": "application/json"
        },
        body: JSON.stringify({
          text: "\\sq",
          cursor: 3,
          maxCandidates: 5,
          scopeKind: "document",
          scopeId: "test"
        })
      })
    });
    const payload = await response.json();

    expect(response.status).toBe(200);
    expect(payload.completion.candidates[0].textEdit.newText).toBe("\\sqrt{}");
    expect(payload.analysis.activeCommand).toBe("\\sq");
    expect(payload.preview.error).toContain("Undefined control sequence");
  });

  it("rejects invalid request payloads", async () => {
    const response = await POST({
      request: new Request("http://localhost/api/inspect", {
        method: "POST",
        headers: {
          "Content-Type": "application/json"
        },
        body: JSON.stringify({
          text: 42
        })
      })
    });

    expect(response.status).toBe(400);
  });

  it("rejects malformed JSON bodies with 400", async () => {
    const response = await POST({
      request: new Request("http://localhost/api/inspect", {
        method: "POST",
        headers: {
          "Content-Type": "application/json"
        },
        body: "{not-valid-json"
      })
    });

    expect(response.status).toBe(400);
  });

  it("forwards macros and custom scope data through the inspect route", async () => {
    const response = await POST({
      request: new Request("http://localhost/api/inspect", {
        method: "POST",
        headers: {
          "Content-Type": "application/json"
        },
        body: JSON.stringify({
          text: "\\RR",
          cursor: 3,
          maxCandidates: 3,
          scopeKind: "workspace",
          scopeId: "vault-a",
          macros: [
            {
              name: "\\RR",
              expansion: "\\mathbb{R}"
            }
          ]
        })
      })
    });
    const payload = await response.json();

    expect(response.status).toBe(200);
    expect(payload.request.scope.kind).toBe("workspace");
    expect(payload.request.scope.scopeId).toBe("vault-a");
    expect(payload.request.maxCandidates).toBe(3);
    expect(payload.preview.error).toBeUndefined();
    expect(payload.preview.html).toContain("katex");
  });
});
