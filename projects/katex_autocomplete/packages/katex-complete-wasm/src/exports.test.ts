import { describe, expect, it } from "vitest";

import { createEngine } from "katex-complete";
import { initNode } from "katex-complete/node";

describe("the package names", () => {
  it("resolve to one loaded module", async () => {
    await initNode();
    expect(createEngine().check({ source: "x" }).diagnostics).toEqual([]);
  });
});
