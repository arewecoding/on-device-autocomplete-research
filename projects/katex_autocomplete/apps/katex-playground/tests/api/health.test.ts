import { describe, expect, it } from "vitest";

import { GET } from "../../src/routes/api/health/+server.js";

describe("GET /api/health", () => {
  it("returns the local playground health payload", async () => {
    const response = await GET();
    const payload = await response.json();

    expect(response.status).toBe(200);
    expect(payload.status).toBe("ready");
    expect(payload.localOnly).toBe(true);
    expect(payload.workspace).toBe("@arewecoding/katex-autocomplete-workspace");
  });
});
