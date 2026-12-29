import { readFile } from "node:fs/promises";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

import { afterEach, beforeAll, beforeEach, describe, expect, it, vi } from "vitest";

import * as katex from "./index.js";
import type { CheckRequest, KatexEngine, KatexErrorCode } from "./index.js";
import { initNode } from "./node.js";

const wasmFile = join(
  dirname(fileURLToPath(import.meta.url)),
  "..",
  "wasm",
  "katex_complete_bg.wasm",
);

/** U+1D465, which is two UTF-16 units and four UTF-8 bytes. */
const ASTRAL = "\u{1d465}";

function codeOf(call: () => unknown): KatexErrorCode {
  try {
    call();
  } catch (error) {
    // By name: `vi.resetModules` makes a second KatexError class.
    expect((error as Error).name).toBe("KatexError");
    return (error as katex.KatexError).code;
  }
  throw new Error("the call did not throw");
}

const cursor = (at: number) => ({ start: at, end: at });

describe("loading", () => {
  beforeEach(() => {
    vi.resetModules();
  });

  const fresh = () => import("./index.js");

  it("refuses calls before init", async () => {
    const module = await fresh();
    expect(codeOf(() => module.createEngine())).toBe("notInitialized");
    expect(codeOf(() => module.katexVersion())).toBe("notInitialized");
  });

  it("does not cache a failed init", async () => {
    const module = await fresh();
    await expect(module.init(new Uint8Array())).rejects.toMatchObject({
      code: "notInitialized",
    });
    expect(codeOf(() => module.initSync(new Uint8Array()))).toBe(
      "notInitialized",
    );
    await module.init(await readFile(wasmFile));
    expect(module.katexVersion()).toBe("0.19.1");
  });

  it("shares one load between concurrent calls", async () => {
    const module = await fresh();
    const bytes = await readFile(wasmFile);
    const first = module.init(bytes);
    expect(module.init(bytes)).toBe(first);
    expect(codeOf(() => module.initSync(bytes))).toBe("notInitialized");
    await first;
    await module.init();
    module.initSync(bytes);
    expect(module.katexVersion()).toBe("0.19.1");
  });

  it("names initNode when the no-argument init fails in Node", async () => {
    const module = await fresh();
    await expect(module.init()).rejects.toThrow(/initNode/);
  });

  it("lets initNode wait for an init under way", async () => {
    const module = await fresh();
    const node = await import("./node.js");
    const bytes = await readFile(wasmFile);
    let release = (_: Uint8Array<ArrayBuffer>): void => undefined;
    const first = module.init(
      new Promise<Uint8Array<ArrayBuffer>>((resolve) => (release = resolve)),
    );
    const second = node.initNode();
    setTimeout(() => release(bytes), 50);
    await Promise.all([first, second]);
    expect(module.katexVersion()).toBe("0.19.1");
  });

  it("loads with initSync", async () => {
    const module = await fresh();
    module.initSync(await readFile(wasmFile));
    expect(module.katexVersion()).toBe("0.19.1");
  });
});

describe("an engine", () => {
  let engine: KatexEngine;

  beforeAll(async () => {
    await initNode();
    engine = katex.createEngine();
  });

  it("completes in UTF-16 unless the request says utf8", () => {
    const source = `\\text{${ASTRAL}}\\al`;
    expect(source.length).toBe(12);
    const found = engine.complete({ source, selection: cursor(12) });
    expect(found.replace).toEqual({ start: 9, end: 12 });
    expect(found.candidates[0]?.label).toBe("\\alpha");
    const bytes = engine.complete({
      source,
      selection: cursor(14),
      encoding: "utf8",
    });
    expect(bytes.replace).toEqual({ start: 11, end: 14 });
  });

  it("analyzes and checks in UTF-16", () => {
    const source = `\\text{${ASTRAL}}}`;
    const span = { start: 9, end: 10 };
    const report = engine.analyze({ source, cursor: 10 });
    expect(report.diagnostics[0]?.span).toEqual(span);
    expect(engine.check({ source }).diagnostics[0]?.span).toEqual(span);
  });

  it("rounds a cursor inside a surrogate pair down", () => {
    const source = `\\text{${ASTRAL}}`;
    expect(engine.analyze({ source, cursor: 7 })).toEqual(
      engine.analyze({ source, cursor: 6 }),
    );
    const found = engine.complete({ source, selection: cursor(7) });
    expect(found.replace).toEqual(cursor(6));
  });

  it("counts tab stops after an astral character in UTF-16", () => {
    const found = engine.complete({
      source: "\\ri",
      selection: cursor(3),
      macros: [{ name: "\\risk", expansion: `${ASTRAL}#1` }],
    });
    const astralLabel = engine.complete({
      source: `\\text{${ASTRAL}}\\sq`,
      selection: cursor(12),
    });
    const sqrt = astralLabel.candidates.find((c) => c.label === "\\sqrt");
    expect(sqrt?.edit.range).toEqual({ start: 9, end: 12 });
    // A tab stop is an offset into `newText`, not into the source.
    expect(sqrt?.tabStops[0]?.range).toEqual(cursor(6));
    expect(found.candidates.map((c) => c.label)).toContain("\\risk");
    const wrap = engine.complete({ source: ASTRAL, selection: { start: 0, end: 2 } });
    const wrapped = wrap.candidates.find((c) => c.kind === "wrap");
    expect(wrapped?.edit.newText).toContain(ASTRAL);
    for (const stop of wrapped?.tabStops ?? []) {
      expect(stop.range.end).toBeLessThanOrEqual(wrapped!.edit.newText.length);
    }
  });

  it("replaces each lone surrogate with one U+FFFD", () => {
    const lone = engine.check({ source: "a\ud800b}" });
    expect(lone).toEqual(engine.check({ source: "a\ufffdb}" }));
    expect(lone.diagnostics.at(-1)?.span).toEqual({ start: 3, end: 4 });
    const paired = engine.check({ source: `${ASTRAL}}` });
    expect(paired.diagnostics.at(-1)?.span).toEqual({ start: 2, end: 3 });
    const inMacro = engine.check({
      source: "\\x",
      macros: [{ name: "\\x", expansion: "\udc00" }],
    });
    expect(inMacro.diagnostics).toBeInstanceOf(Array);
  });

  it("uses the engine options", () => {
    const strict = katex.createEngine({
      strictness: "error",
      definitions: "refuse",
      macros: [{ name: "\\RR", expansion: "\\mathbb{R}" }],
    });
    expect(strict.check({ source: "\\RR" }).diagnostics).toEqual([]);
    expect(strict.check({ source: "\\def\\a{b}" }).diagnostics[0]?.kind).toBe(
      "definitionRefused",
    );
    strict.dispose();
  });

  it("treats an undefined field as left out", () => {
    const request = { source: "x", mode: undefined } as unknown as CheckRequest;
    expect(engine.check(request).diagnostics).toEqual([]);
  });

  it("throws invalidMacro", () => {
    const macros = [{ name: "RR", expansion: "x" }];
    expect(codeOf(() => katex.createEngine({ macros }))).toBe("invalidMacro");
    expect(codeOf(() => engine.check({ source: "x", macros }))).toBe(
      "invalidMacro",
    );
  });

  it("throws invalidRequest for what Rust refuses", () => {
    const check = (request: unknown) =>
      codeOf(() => engine.check(request as CheckRequest));
    expect(check({ source: "x", extra: 1 })).toBe("invalidRequest");
    expect(check({ source: "x", mode: null })).toBe("invalidRequest");
    expect(check(null)).toBe("invalidRequest");
    expect(check(5)).toBe("invalidRequest");
    for (const at of [-1, 1.5, Number.NaN, 1e12]) {
      expect(codeOf(() => engine.analyze({ source: "x", cursor: at }))).toBe(
        "invalidRequest",
      );
    }
    expect(codeOf(() => katex.createEngine(null as never))).toBe(
      "invalidRequest",
    );
  });

  it("refuses an array where an object belongs", () => {
    const selection = [1, 1];
    const macros = [["\\RR", "x", 0]];
    for (const bad of [
      () => katex.createEngine([] as never),
      () => katex.createEngine({ macros } as never),
      () => engine.check(["x"] as never),
      () => engine.analyze(["x", 1] as never),
      () => engine.complete({ source: "x", selection } as never),
      () => engine.check({ source: "x", macros } as never),
    ]) {
      expect(codeOf(bad)).toBe("invalidRequest");
    }
  });

  it("keeps caller mistakes out of the trap guard", () => {
    const cycle: Record<string, unknown> = { source: "x" };
    cycle["self"] = cycle;
    for (const bad of [undefined, () => "x", { source: 1n }, cycle]) {
      expect(codeOf(() => engine.check(bad as never))).toBe("invalidRequest");
      expect(codeOf(() => engine.complete(bad as never))).toBe(
        "invalidRequest",
      );
      expect(codeOf(() => engine.analyze(bad as never))).toBe(
        "invalidRequest",
      );
    }
    expect(codeOf(() => katex.createEngine({ macros: 1n as never }))).toBe(
      "invalidRequest",
    );
    expect(engine.check({ source: "x" }).diagnostics).toEqual([]);
  });

  it("refuses calls after dispose, which is idempotent", () => {
    const own = katex.createEngine();
    own.dispose();
    own.dispose();
    expect(codeOf(() => own.check({ source: "x" }))).toBe("disposed");
    expect(codeOf(() => own.analyze({ source: "x", cursor: 1 }))).toBe(
      "disposed",
    );
    expect(
      codeOf(() => own.complete({ source: "x", selection: cursor(1) })),
    ).toBe("disposed");
    expect(engine.check({ source: "x" }).diagnostics).toEqual([]);
  });

  it("notices a dispose from a getter of the request", () => {
    const own = katex.createEngine();
    const request = {
      get source() {
        own.dispose();
        return "x";
      },
    };
    expect(codeOf(() => own.check(request))).toBe("disposed");
  });
});

describe("a trap", () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("is also any throw that is not a refusal of Rust", async () => {
    vi.resetModules();
    const module = await import("./index.js");
    const { WasmEngine } = await import("../wasm/katex_complete.js");
    module.initSync(await readFile(wasmFile));
    const engine = module.createEngine();
    vi.spyOn(WasmEngine.prototype, "check").mockImplementation(() => {
      throw "not json";
    });
    expect(codeOf(() => engine.check({ source: "x" }))).toBe("crashed");
  });

  it("crashes the module, which then refuses every call", async () => {
    vi.resetModules();
    const module = await import("./index.js");
    const { WasmEngine } = await import("../wasm/katex_complete.js");
    module.initSync(await readFile(wasmFile));
    const first = module.createEngine();
    const second = module.createEngine();
    const free = vi.spyOn(WasmEngine.prototype, "free");
    const trap = new WebAssembly.RuntimeError("unreachable");
    const check = vi
      .spyOn(WasmEngine.prototype, "check")
      .mockImplementation(() => {
        throw trap;
      });

    let caught: unknown;
    try {
      first.check({ source: "x" });
    } catch (error) {
      caught = error;
    }
    expect(caught).toMatchObject({ code: "crashed", cause: trap });

    check.mockRestore();
    expect(codeOf(() => first.check({ source: "x" }))).toBe("crashed");
    expect(codeOf(() => second.analyze({ source: "x", cursor: 1 }))).toBe(
      "crashed",
    );
    expect(codeOf(() => module.createEngine())).toBe("crashed");
    expect(codeOf(() => module.katexVersion())).toBe("crashed");
    first.dispose();
    second.dispose();
    expect(free).not.toHaveBeenCalled();
    expect(codeOf(() => first.check({ source: "x" }))).toBe("disposed");
  });
});
