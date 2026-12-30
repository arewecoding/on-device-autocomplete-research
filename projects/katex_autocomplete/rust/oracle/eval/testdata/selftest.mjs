// Tests harvest.py, filter.mjs and fetch.mjs on invented files; no network.
// Usage: node rust/oracle/eval/testdata/selftest.mjs
import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  existsSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { fileURLToPath } from "node:url";

import { checkFolder, fetchSources } from "../fetch.mjs";
import { filterRows, stampRows, tokens } from "../filter.mjs";

const path = (name) => fileURLToPath(new URL(name, import.meta.url));
const python = process.platform === "win32" ? "python" : "python3";
const harvest = () => {
  const run = spawnSync(
    python,
    ["-I", path("../harvest.py"), path("."), "--sources", path("sources.json")],
    { encoding: "utf8" },
  );
  assert.equal(run.status, 0, run.stderr);
  return run;
};

const tests = {
  "harvest finds the math, its object and its unit"() {
    const { stdout: out, stderr } = harvest();
    assert.equal(harvest().stdout, out, "a rerun differs");
    // NoTex and the sequence.
    assert.equal(JSON.parse(stderr).skippedYamlEntries, 2);
    assert.ok(!out.includes("\r"));
    const rows = out.trimEnd().split("\n").map(JSON.parse);
    const of = (origin) =>
      rows
        .filter((row) => row.origin === origin)
        .map((row) => [row.object, row.display, row.source]);
    assert.deepEqual(of("scipy"), [
      ["toy_gen", false, "\\alpha + \\beta_1"],
      ["toy_gen", true, "f(x) = \\frac{x}{2}"],
      ["toy_gen", true, "g(x) = \\sqrt{x} +\n       \\sqrt{1 - x}"],
      ["toy_gen", false, "0 \\le x \\le 1"],
      ["toy_gen", true, "\\sum_{k=0}^{n} k"],
      ["toy_gen", true, "a &= \\alpha \\\\\nb &= \\beta"],
      ["toy_gen._pdf", false, "\\gamma x^2"],
      ["toy.special.erfish", true, "\\int_0^z e^{-t^2} \\, dt"],
      ["toyfun", false, "\\Gamma(z + 1)"],
      ["toykey", false, "\\kappa_1"],
      ["eaten", false, "heta_1 + \\sigma^2"],
      ["eaten", false, "u_1 \\cdot \\sigma"],
      ["eaten", true, "f(x) ="],
      ["eaten", false, "\\mu_{kept}"],
      ["literals", false, "\\mu_{prose}"],
      ["literals", true, "\\mu_{note}"],
      ["literals", false, "\\mu_{after}"],
    ]);
    assert.deepEqual(
      rows.filter((row) => row.swallowed).map((row) => row.source),
      ["heta_1 + \\sigma^2", "u_1 \\cdot \\sigma", "f(x) ="],
    );
    assert.deepEqual(of("sklearn"), [
      ["Toy models", false, "w_1, \\ldots, w_p"],
      ["Toy least squares", true, "\\min_{w} \\|X w - y\\|_2^2"],
      ["Toy penalty", false, "\\lambda \\|w\\|_1"],
    ]);
    assert.deepEqual(of("katex"), [
      ["Plain", false, "\\frac{a}{b} + c"],
      ["Quoted", false, "\\text{it's} + \\alpha"],
      ["Double", false, "\\beta + \\gamma"],
      ["Block", false, "\\begin{matrix}\na & b\n\\end{matrix}"],
      ["Folded", false, "\\delta + \\epsilon"],
      ["Continued", false, "\\zeta + \\eta"],
      ["Mapping", true, "\\sum_i x_i"],
      ["MappingBlock", false, "\\prod_i y_i"],
      ['Quoted key "x"', false, "\\eta_x"],
    ]);
    for (const row of rows) {
      assert.equal(row.unit, `${row.origin}:${row.path}:${row.object}`);
    }
    assert.deepEqual(
      rows.filter((row) => row.wrap).map((row) => row.object),
      ["toy_gen"],
    );
  },

  "filter counts each rejection under its reason"() {
    const row = (source, more) => ({
      source,
      display: true,
      origin: "toy",
      unit: source,
      ...more,
    });
    const { kept, rejected } = filterRows([
      row("\\frac{a}{b}"),
      row("heta + \\alpha x", { swallowed: true }),
      row("\u000crac{a}{b}"),
      row("\\frac{a}"),
      // Renders under "warn" only: both settings are required.
      row("\\alpha + é", { display: false }),
      row("\\alpha x"),
      row("a + b = c"),
      row(`\\alpha ${"+ x ".repeat(260)}`),
      row("a &= \\alpha \\\\ b &= \\beta", { wrap: true }),
      row("a &= \\gamma", { id: "seed-1" }),
    ]);
    assert.deepEqual(rejected, {
      "escape-swallowed": 1,
      "control-character": 1,
      katex: 3,
      "too-few-tokens": 1,
      "no-control-word": 1,
      "too-long": 1,
      duplicate: 0,
      "needs-trust": 0,
    });
    assert.deepEqual(
      kept.map(({ id, wrapped }) => [id, wrapped]),
      [
        ["toy-0001", undefined],
        ["toy-0002", true],
      ],
    );
    assert.match(kept[1].source, /^\\begin\{aligned\}\n/);
    const again = filterRows([
      row("\\frac{a}{b}"),
      row("\\frac {a} {b}"),
      row("\\sqrt{x}", { id: "seed-1" }),
    ]);
    assert.equal(again.rejected.duplicate, 1);
    assert.deepEqual(
      again.kept.map((kept_) => kept_.id),
      ["toy-0001", "seed-1"],
    );
    // A refused row still takes its number; the seed formulas stay.
    const trust = filterRows([
      row("\\includegraphics{a.png} + \\alpha x"),
      row("\\sqrt{x}"),
      row("\\href{https://a.test}{x} + \\beta", {
        id: "seed-1",
        origin: "invented",
      }),
    ]);
    assert.equal(trust.rejected["needs-trust"], 1);
    assert.deepEqual(
      trust.kept.map((kept_) => kept_.id),
      ["toy-0002", "seed-1"],
    );
    assert.deepEqual(tokens("\\a b %c\n\\ab\\\\"), [
      "\\a",
      "b",
      "\\ab",
      "\\\\",
    ]);
  },

  "filter stamps the unit and split of the keys"() {
    assert.deepEqual(
      stampRows(
        [{ id: "a", unit: "u" }],
        [{ formula: "a", unit: "v", split: "dev" }],
      ),
      [{ id: "a", unit: "v", split: "dev" }],
    );
    assert.throws(() => stampRows([{ id: "b" }], []), /no key for b/);
  },

  async "fetch refuses a bad folder and checks size and SHA-256"() {
    const scratch = mkdtempSync(join(tmpdir(), "katex-fetch-"));
    try {
      assert.throws(() => checkFolder(undefined), /give a new empty folder/);
      assert.throws(() => checkFolder(path(".")), /inside the repository/);
      assert.throws(
        () => checkFolder(path("not-yet-made")),
        /inside the repository/,
      );
      if (process.platform === "win32") {
        const share = path("not-yet-made").replace(
          /^([A-Za-z]):/,
          "\\\\localhost\\$1$$",
        );
        assert.throws(() => checkFolder(share), /refused/);
      }
      const folder = checkFolder(join(scratch, "new"));
      assert.ok(!existsSync(folder), "checking creates nothing");
      writeFileSync(join(scratch, "file"), "x");
      assert.throws(() => checkFolder(scratch), /not empty/);
      // Should a refusal ever fail, the child must still not download.
      const offline =
        "data:text/javascript,globalThis.fetch=()=>process.exit(99)";
      for (const args of [[], [path(".")], [scratch]]) {
        const run = spawnSync(process.execPath, [
          "--import",
          offline,
          path("../fetch.mjs"),
          ...args,
        ]);
        assert.equal(run.status, 1, `fetch.mjs ${args}`);
      }

      const data = Buffer.from("invented");
      const source = {
        origin: "toy",
        repo: "o/r",
        commit: "c",
        path: "d/f.txt",
        url: "https://raw.githubusercontent.com/o/r/c/d/f.txt",
        bytes: null,
        sha256: null,
      };
      const run = (change, name) =>
        fetchSources([{ ...source, ...change }], join(scratch, name), () =>
          Promise.resolve(data),
        );
      const sha256 = createHash("sha256").update(data).digest("hex");
      const [first] = await run({}, "a");
      assert.deepEqual([first.bytes, first.sha256], [8, sha256]);
      assert.equal(
        readFileSync(join(scratch, "a/toy/d/f.txt"), "utf8"),
        "invented",
      );
      await run({ bytes: 8, sha256 }, "b");
      await assert.rejects(run({ sha256: "0".repeat(64) }, "c"), /SHA-256/);
      await assert.rejects(run({ bytes: 9 }, "d"), /8 bytes, not 9/);
      assert.ok(!existsSync(join(scratch, "c")));
      await assert.rejects(run({ path: "../f" }, "e"), /bad path/);
      await assert.rejects(
        run({ url: "https://example.invalid/f" }, "f"),
        /not the pinned address/,
      );
    } finally {
      rmSync(scratch, { recursive: true, force: true });
    }
  },
};

for (const [name, test] of Object.entries(tests)) {
  await test();
  console.log(`ok ${name}`);
}
