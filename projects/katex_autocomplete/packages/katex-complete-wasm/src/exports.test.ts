import { describe, expect, it } from "vitest";

import { createEngine } from "@arewecoding/katex-complete-wasm";
import { initNode } from "@arewecoding/katex-complete-wasm/node";

describe("the package names", () => {
  it("resolve to one loaded module", async () => {
    await initNode();
    expect(createEngine().check({ source: "x" }).diagnostics).toEqual([]);
  });
});
