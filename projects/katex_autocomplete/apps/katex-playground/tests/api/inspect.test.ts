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
});
