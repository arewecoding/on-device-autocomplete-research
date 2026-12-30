// Runs the evaluation set (docs/rust-release-design.md, sections 4.5 to 4.7):
// cut, run, simulate, score, the KaTeX validity check and the report. It reads
// only the set folder and the file given with --predictions or --extra.
//
// Usage: node rust/oracle/eval/check.mjs [--set seed|v1] [--write]
//        node rust/oracle/eval/check.mjs [--set seed|v1] --emit-inputs FOLDER
//        node rust/oracle/eval/check.mjs [--set seed|v1]
//             (--predictions FILE | --extra FILE) --out FOLDER
//
// Without --write every set is regenerated and compared byte for byte with its
// committed files; `invalid` must be 0 and, if the set has floors.json, the
// gated figures of `test` must reach it. --write writes the files instead.
import { spawnSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";

import { KATEX_VERSION, judge } from "./validity.mjs";

const ROOT = fileURLToPath(new URL("../../../", import.meta.url));
const FIXTURES = join(ROOT, "rust/fixtures/eval");
const SOURCES = join(ROOT, "rust/oracle/eval/sources.json");
const SETS = ["seed", "v1"];
const CARGO = [
  "--release",
  "--quiet",
  "--locked",
  "--manifest-path",
  "rust/Cargo.toml",
  "-p",
  "katex-complete-eval",
];
// The fewest test cases a class or group needs to be gated (R9).
const FEWEST = 30;
// The strata of the headline (section 4.1), as in score.rs.
const HEADLINE = ["scipy", "sklearn"];
const MAX_REPORTED = 20;
const COLUMNS = [
  "n",
  "hit@1",
  "hit@5",
  "mrr@5",
  "structure@1",
  "useful@1",
  "offered",
  "wrongOnly",
  "preselectWrong",
  "falseClose@1",
  "closerRecall@close",
];

class Failure extends Error {}

function cargo(args, input) {
  const result = spawnSync("cargo", args, {
    cwd: ROOT,
    input,
    encoding: "utf8",
    maxBuffer: 1 << 28,
    stdio: ["pipe", "pipe", "inherit"],
  });
  if (result.status !== 0) {
    throw new Failure(
      `cargo ${args[0]} failed (${result.error?.message ?? result.status})`,
    );
  }
  return result.stdout;
}

/** Runs the harness; a panic or an error fails the run. */
const katexEval = (args, input) =>
  cargo(["run", ...CARGO, "--", ...args], input);

const sha256 = (bytes) => createHash("sha256").update(bytes).digest("hex");
const readText = (path) => readFileSync(path, "utf8");
const readJson = (path) => JSON.parse(readText(path));
const json = (value) => `${JSON.stringify(value, null, 2)}\n`;

/**
 * Judges the validity list of a score output, puts the number of refused
 * candidates in `invalid` and returns them.
 */
async function validate(score) {
  const refused = await judge(score.validity);
  score.invalid = refused.length;
  return refused;
}

function describe(items) {
  for (const item of items.slice(0, MAX_REPORTED)) {
    console.error(
      `- ${item.id} rank ${item.rank} ${item.display ? "display" : "inline"} ` +
        `${JSON.stringify(item.text)}${item.reason ? `: ${item.reason}` : ""}`,
    );
  }
  if (items.length > MAX_REPORTED) {
    console.error(`- ... and ${items.length - MAX_REPORTED} more`);
  }
}

/**
 * Plants a good candidate, and an invalid and an unclosable one behind a good
 * one, so that a judge or a count that has gone blind, or a work list that
 * stops after the first rank, fails the run.
 */
async function selfCheck() {
  const source = "a + \\alpha";
  const prefix = "a + ";
  const rows = [{ id: "f", source }];
  const planted = ["\\alpha", "}", "\\nosuchcommand"];
  for (const [index, text] of planted.entries()) {
    const id = `c${index}`;
    rows.push({
      input: { id, prefix, display: false, trigger: "automatic" },
      gold: {
        id,
        formula: "f",
        class: "CMD",
        cursor: prefix.length,
        target: "\\alpha",
        goldFrom: prefix.length,
        depth: 0,
        inScript: false,
      },
    });
    const at = prefix.length;
    const texts = index === 0 ? [text] : [planted[0], text];
    rows.push({
      id,
      candidates: texts.map((one) => ({ start: at, end: at, text: one })),
    });
  }
  const score = JSON.parse(
    katexEval(
      ["score", "--stdin"],
      rows.map((row) => `${JSON.stringify(row)}\n`).join(""),
    ),
  );
  const named = (items) =>
    items.map(({ id, rank }) => `${id} rank ${rank}`).join();
  const invalid = named(await validate(score));
  const unclosable = named(score.unclosable);
  const validated = score.validity.length;
  if (
    validated !== 4 ||
    score.invalid !== 1 ||
    invalid !== "c1 rank 2" ||
    unclosable !== "c2 rank 2"
  ) {
    throw new Failure(
      `self-check failed: validated ${validated}, invalid [${invalid}], ` +
        `unclosable [${unclosable}]; expected 4, [c1 rank 2] and [c2 rank 2]`,
    );
  }
}

/** The figures that `cut` prints. */
function cutCounts(summary) {
  const number = (pattern) => Number(pattern.exec(summary)[1]);
  const classes = {};
  for (const [, name, supply, cases] of summary.matchAll(
    /^([A-Z0-9]+) (\d+) (\d+)\r?$/gm,
  )) {
    classes[name] = { supply: Number(supply), cases: Number(cases) };
  }
  const sizes = /^unit sizes \(formulas:units\) (.*?)\r?$/m.exec(summary)[1];
  return {
    formulas: number(/^formulas (\d+)/m),
    cases: number(/^cases (\d+)/m),
    classes,
    units: {
      count: number(/^units (\d+)/m),
      largest: number(/^largest unit (\d+)/m),
      sizes: Object.fromEntries(
        sizes.split(" ").map((pair) => pair.split(":").map(Number)),
      ),
    },
  };
}

/** The pinned sources of a fetched set, from sources.json. */
function pinned(set) {
  if (set === "seed" || !existsSync(SOURCES)) {
    return [];
  }
  const file = readJson(SOURCES);
  const found = new Map();
  for (const { origin, repo, tag, commit } of file.files ?? file) {
    found.set(origin, { origin, repo, tag, commit });
  }
  return [...found.values()];
}

/** Cuts a set into `work` and returns its manifest. */
function cut(set, work) {
  const folder = join(FIXTURES, set);
  const formulas = join(folder, "formulas.jsonl");
  const source = readFileSync(formulas);
  const files = { "formulas.jsonl": sha256(source) };
  writeFileSync(join(work, "formulas.jsonl"), source);
  let summary = "";
  for (const flag of [[], ["--sim"], ["--keys"]]) {
    const out = katexEval([
      "cut",
      ...flag,
      "--formulas",
      join(work, "formulas.jsonl"),
      "--out",
      work,
    ]);
    for (const [, name, digest] of out.matchAll(
      /^(\S+) sha256 ([0-9a-f]{64})/gm,
    )) {
      files[name] = digest;
    }
    if (flag.length === 0) {
      summary = out;
    }
  }
  const keys = readText(join(work, "keys.jsonl"))
    .trim()
    .split("\n")
    .map((line) => JSON.parse(line).tokenKeySha256)
    .sort();
  delete files["keys.jsonl"];
  const committed = join(folder, "manifest.json");
  const rejected = existsSync(committed)
    ? readJson(committed).rejected
    : undefined;
  return {
    schemaVersion: 1,
    set,
    katex: KATEX_VERSION,
    sources: pinned(set),
    files,
    ...cutCounts(summary),
    // Rejections of the harvest, kept as the filter wrote them.
    ...(rejected === undefined ? {} : { rejected }),
    // For a model's data pipeline to drop (R4).
    tokenKeys: keys,
  };
}

/**
 * How many prefixes of the typing simulation the file has no row for. The
 * simulation takes such a row as an empty one without saying so.
 */
function unanswered(work, folder, predictions) {
  katexEval([
    "cut",
    "--sim",
    "--formulas",
    join(folder, "formulas.jsonl"),
    "--out",
    work,
  ]);
  const rows = (path) => readText(path).split("\n").filter(Boolean);
  const answered = new Set(
    rows(predictions).map((line) => {
      try {
        return JSON.parse(line)?.id;
      } catch {
        return undefined; // Counted as malformed by `score`.
      }
    }),
  );
  return rows(join(work, "sim-inputs.jsonl")).filter(
    (line) => !answered.has(JSON.parse(line).id),
  ).length;
}

/** The engine's score and simulation of the set in `work`, as one object. */
async function scoreSet(work, folder, producer, name) {
  const path = (suffix) => join(work, `${name}.${suffix}`);
  const formulas = join(folder, "formulas.jsonl");
  const sim = path("sim.json");
  let predictions = producer.predictions;
  if (predictions === undefined) {
    const extra = producer.extra ? ["--extra", producer.extra] : [];
    predictions = path("predictions.jsonl");
    process.stdout.write(
      katexEval([
        "run",
        "--producer",
        "engine",
        ...extra,
        "--inputs",
        join(folder, "inputs.jsonl"),
        "--out",
        predictions,
      ]),
    );
    process.stdout.write(
      katexEval(["simulate", ...extra, "--formulas", formulas, "--out", sim]),
    );
  } else {
    process.stdout.write(
      katexEval([
        "simulate",
        "--predictions",
        predictions,
        "--formulas",
        formulas,
        "--out",
        sim,
      ]),
    );
  }
  const out = path("score.json");
  process.stdout.write(
    katexEval([
      "score",
      "--set",
      folder,
      "--predictions",
      predictions,
      "--sim",
      sim,
      "--out",
      out,
    ]),
  );
  const score = readJson(out);
  // The engine answers every prefix it is asked.
  score.sim.missing =
    producer.predictions === undefined
      ? 0
      : unanswered(work, folder, producer.predictions);
  const refused = await validate(score);
  writeFileSync(out, `${JSON.stringify(score)}\n`);
  console.log(
    `invalid ${score.invalid}\nunclosable ${score.unclosable.length}`,
  );
  describe(refused);
  return score;
}

/** The ten most common targets that no candidate hit, on `dev` only. */
function missed(cases) {
  const counts = new Map();
  for (const one of cases) {
    if (one.split === "dev" && !one.hit5) {
      counts.set(one.target, (counts.get(one.target) ?? 0) + 1);
    }
  }
  return [...counts]
    .sort(([a, m], [b, n]) => n - m || (a < b ? -1 : a > b ? 1 : 0))
    .slice(0, 10)
    .map(([target, count]) => ({ target, count }));
}

/** The typing simulation of the headline strata, or nothing without any. */
function headline(formulas) {
  const found = formulas.filter((one) => HEADLINE.includes(one.origin));
  if (found.length === 0) {
    return undefined;
  }
  const sum = (key) => found.reduce((total, one) => total + one[key], 0);
  const [chars, keys] = [sum("chars"), sum("keys")];
  return {
    formulas: found.length,
    chars,
    keys,
    ksr: Math.round(((chars - keys) / chars) * 10_000) / 10_000,
  };
}

function report(manifest, score) {
  const { chars, keys, ksr, malformed, missing, extraUnfit } = score.sim;
  return {
    schemaVersion: 1,
    set: manifest.set,
    inSample: manifest.set === "seed",
    producer: score.producer,
    katex: manifest.katex,
    files: manifest.files,
    formulas: manifest.formulas,
    cases: manifest.cases,
    units: manifest.units,
    malformed: score.malformed,
    missing: score.missing,
    // Candidates given to KaTeX: fewer of them must not pass unnoticed.
    validated: score.validity.length,
    invalid: score.invalid,
    unclosable: score.unclosable,
    // Over the `test` formulas, but `missing`: rows of sim-inputs.jsonl of
    // either split with no prediction.
    simulation: {
      formulas: score.sim.formulas.length,
      chars,
      keys,
      ksr,
      malformed,
      missing,
      extraUnfit,
      headline: headline(score.sim.formulas),
    },
    metrics: score.metrics,
    missedDev: missed(score.cases),
  };
}

function table(first, rows) {
  const cell = (value) =>
    value === null ? "-" : String(value).replaceAll("|", "\\|");
  const head = [first, ...COLUMNS];
  const lines = [head, head.map(() => "---")];
  for (const [name, row] of Object.entries(rows)) {
    lines.push([name, ...COLUMNS.map((column) => cell(row[column]))]);
  }
  return lines.map((line) => `| ${line.join(" | ")} |`).join("\n");
}

/**
 * The bias of the harvested formulas (section 4.1), counted, and the headline
 * groups too small to read on their own.
 */
function caveats(folder, data) {
  const harvested = readText(join(folder, "formulas.jsonl"))
    .split("\n")
    .filter(Boolean)
    .map((line) => JSON.parse(line))
    .filter((row) => row.origin !== "invented");
  const count = (found) => harvested.filter(found).length;
  const bias =
    harvested.length === 0
      ? ""
      : "**Bias of the sources.** Of the " +
        `${harvested.length} harvested formulas, ` +
        `${count((row) => row.path.startsWith("scipy/stats/"))} are from ` +
        "`scipy.stats`,\n" +
        `${count((row) => /^\w\([\w;, ]*\)\s*=/.test(row.source))} start ` +
        "like `f(x) =`, " +
        `${count((row) => row.display)} are display style and only ` +
        `${count((row) => row.source.includes("\\begin{"))} hold an\n` +
        "environment. Statistics leads, so read the figures with that in " +
        "mind.\n";
  const groups = data.metrics.test.headline?.group ?? {};
  const thin = Object.entries(groups)
    .filter(([, row]) => row.n < FEWEST)
    .map(([name, row]) => `${name} (${row.n})`);
  const small =
    thin.length === 0
      ? ""
      : `Headline groups with fewer than ${FEWEST} \`test\` cases: ` +
        `${thin.join(", ")}. Do not read\ntheir figures on their own.\n`;
  return { bias, small };
}

function markdown(data, { bias, small }) {
  const { metrics, simulation, units } = data;
  const note = data.inSample
    ? "**These numbers are in-sample.** The seed formulas were written here, " +
      "and many of them\n(`rust/fixtures/nested.txt`) are part of the corpus " +
      "the engine was built against. They\nshow that the harness works, not " +
      "how good the engine is on unseen formulas.\n\n"
    : "";
  const parts = [
    `# Evaluation report: set \`${data.set}\`\n`,
    `${note}Written by \`npm run evalset:report\`; do not edit. Point ` +
      "estimates only; intervals come\nfrom `katex-eval compare`.\n",
    `- Producer: \`${data.producer}\`; KaTeX ${data.katex}\n` +
      `- Formulas: ${data.formulas}; cases: ${data.cases}\n` +
      `- Split units: ${units.count}; the largest holds ${units.largest} ` +
      "formulas\n" +
      `- Candidates validated: ${data.validated}; invalid: ${data.invalid}; ` +
      `unclosable: ${data.unclosable.length}\n` +
      `- Cases with no prediction: ${data.missing}; malformed: ` +
      `${data.malformed}\n`,
    ...(bias ? [bias] : []),
    "## Typing simulation (`test` formulas)\n",
    `\`ksr\` ${simulation.ksr}: ${simulation.keys} keys for ` +
      `${simulation.chars} characters of ${simulation.formulas} formulas. ` +
      "The simulation sends the gold\nprefix only, which approximates an " +
      "editor that keeps inserted closers after the cursor.\n",
    `Prefixes with no prediction: ${simulation.missing}; malformed rows: ` +
      `${simulation.malformed}; \`--extra\` candidates out of range: ` +
      `${simulation.extraUnfit}.\n`,
  ];
  const head = simulation.headline;
  if (head) {
    parts.push(
      "## Headline: SciPy and scikit-learn\n",
      "The other strata (`katex`, and `invented`, which is in-sample) are " +
        "counted in every figure\noutside the headline.\n",
      `\`ksr\` ${head.ksr} on \`test\`: ${head.keys} keys for ` +
        `${head.chars} characters of ${head.formulas} formulas.\n`,
      ...(small ? [small] : []),
    );
    for (const split of ["test", "dev"]) {
      const { all, class: classes, group } = metrics[split].headline;
      parts.push(`### Headline (${split})\n`);
      parts.push(`${table("Cases", { all, ...group, P2: classes.P2 })}\n`);
    }
  }
  const sections = [
    ["class", "Class"],
    ["group", "Group"],
    ["origin", "Stratum"],
    ["trigger", "Trigger"],
    ["depth", "Depth"],
    ["inScript", "In a script"],
  ];
  for (const split of ["all", "dev", "test"]) {
    parts.push(`## Split: ${split}\n`);
    parts.push(`${table("Cases", { all: metrics[split].all })}\n`);
    for (const [key, title] of sections) {
      parts.push(`### ${title} (${split})\n`);
      parts.push(`${table(title, metrics[split][key])}\n`);
    }
  }
  parts.push("## Most common missed targets (`dev`)\n");
  parts.push(
    [
      "| Target | Cases |",
      "| --- | --- |",
      ...data.missedDev.map(
        ({ target, count }) =>
          `| \`${target.replaceAll("|", "\\|")}\` | ${count} |`,
      ),
    ].join("\n") + "\n",
  );
  if (data.unclosable.length > 0) {
    parts.push("## Unclosable candidates\n");
    parts.push(
      data.unclosable
        .map(
          ({ id, rank, text }) =>
            `- ${id} rank ${rank}: \`${JSON.stringify(text)}\``,
        )
        .join("\n") + "\n",
    );
  }
  return parts.join("\n");
}

/** The gated figures of `test` below floors.json (R9). */
function belowFloors(folder, data) {
  const path = join(folder, "floors.json");
  if (!existsSync(path)) {
    return [];
  }
  const floors = readJson(path);
  const { class: classes, group } = data.metrics.test;
  const gated = [
    ["ksr", data.simulation.ksr, data.simulation.formulas],
    ["p2Hit5", classes.P2?.["hit@5"], classes.P2?.n ?? 0],
    ["pfxUseful1", group.PFX?.["useful@1"], group.PFX?.n ?? 0],
  ];
  const unknown = Object.keys(floors).filter(
    (name) => !gated.some(([known]) => known === name),
  );
  return [
    ...unknown.map((name) => `floors.json names an unknown figure ${name}`),
    ...gated.flatMap(([name, value, n]) => {
      if (typeof floors[name] !== "number") {
        return [`floors.json has no number for ${name}`];
      }
      return n >= FEWEST && !(value >= floors[name])
        ? [`${name} is ${value}, below the floor ${floors[name]}`]
        : [];
    }),
  ];
}

/** Why the committed file differs from the new text, or null. */
function difference(path, text) {
  if (!existsSync(path)) {
    return `${path} is missing`;
  }
  const old = readFileSync(path);
  if (old.equals(Buffer.from(text))) {
    return null;
  }
  const before = old.toString().split("\n");
  const after = text.split("\n");
  let line = 0;
  while (line < before.length && before[line] === after[line]) {
    line += 1;
  }
  const shown = (value) => JSON.stringify(value?.slice(0, 160) ?? "(end)");
  return (
    `${path} differs at line ${line + 1}: committed ${shown(before[line])}, ` +
    `now ${shown(after[line])}`
  );
}

/** Regenerates one set; returns what is wrong with it. */
async function checkSet(set, write, work) {
  console.log(`== set ${set}`);
  const folder = join(FIXTURES, set);
  const manifest = cut(set, work);
  const data = ["inputs.jsonl", "gold.jsonl"].map((name) => [
    name,
    readText(join(work, name)),
  ]);
  // A frozen set never changes (R4); only its report is written again.
  const frozen =
    set !== "seed" && existsSync(join(folder, "manifest.json")) && write;
  if (frozen) {
    const old = readJson(join(folder, "manifest.json")).files;
    for (const [name, digest] of Object.entries(manifest.files)) {
      if (old[name] !== digest) {
        return [
          `${name} of the frozen set ${set} would change: make a new set`,
        ];
      }
    }
  }
  const score = await scoreSet(work, work, {}, "engine");
  const result = report(manifest, score);
  const files = [
    ...data,
    ["manifest.json", json(manifest)],
    ["report.json", json(result)],
    ["report.md", markdown(result, caveats(folder, result))],
  ];
  const wrong = [];
  if (result.invalid !== 0) {
    wrong.push(`invalid is ${result.invalid}, not 0`);
  }
  wrong.push(...belowFloors(folder, result));
  if (write) {
    // Nothing invalid is committed.
    if (result.invalid === 0) {
      for (const [name, text] of files) {
        writeFileSync(join(folder, name), text);
      }
      console.log(`wrote ${files.map(([name]) => name).join(", ")}`);
    }
  } else {
    for (const [name, text] of files) {
      const why = difference(join(folder, name), text);
      if (why !== null) {
        wrong.push(why);
      }
    }
  }
  return wrong.map((why) => `${set}: ${why}`);
}

function emitInputs(set, out) {
  const folder = join(FIXTURES, set);
  mkdirSync(out, { recursive: true });
  const inputs = readFileSync(join(folder, "inputs.jsonl"));
  writeFileSync(join(out, "inputs.jsonl"), inputs);
  const printed = katexEval([
    "cut",
    "--sim",
    "--formulas",
    join(folder, "formulas.jsonl"),
    "--out",
    out,
  ]);
  process.stdout.write(printed);
  const { files } = readJson(join(folder, "manifest.json"));
  const written = {
    "inputs.jsonl": sha256(inputs),
    "sim-inputs.jsonl": sha256(readFileSync(join(out, "sim-inputs.jsonl"))),
  };
  for (const [name, found] of Object.entries(written)) {
    if (files[name] !== found) {
      throw new Failure(`${name} does not match the hash in the manifest`);
    }
  }
  console.log(`wrote inputs.jsonl and sim-inputs.jsonl to ${out}`);
}

/** Scores the engine and an external producer on one set. */
async function external(set, producer, out, work) {
  const folder = join(FIXTURES, set);
  console.log(`== engine, set ${set}`);
  const base = await scoreSet(work, folder, {}, "engine");
  console.log("== model");
  const model = await scoreSet(work, folder, producer, "model");
  mkdirSync(out, { recursive: true });
  const manifest = readJson(join(folder, "manifest.json"));
  const result = report(manifest, model);
  writeFileSync(join(out, "engine.score.json"), `${JSON.stringify(base)}\n`);
  writeFileSync(join(out, "model.score.json"), `${JSON.stringify(model)}\n`);
  writeFileSync(join(out, "report.json"), json(result));
  writeFileSync(join(out, "report.md"), markdown(result, caveats(folder, result)));
  const all = result.metrics.all.all;
  console.log(
    `model: producer ${result.producer}, hit@1 ${all["hit@1"]}, ` +
      `useful@1 ${all["useful@1"]}, ksr ${result.simulation.ksr}, ` +
      `invalid ${result.invalid}, malformed ${result.malformed}, ` +
      `missing ${result.missing} cases and ${result.simulation.missing} ` +
      "simulation prefixes\n" +
      `wrote engine.score.json, model.score.json and report.* to ${out}`,
  );
}

const USAGE =
  "usage: check.mjs [--set seed|v1] [--write | --emit-inputs FOLDER | " +
  "(--predictions FILE | --extra FILE) --out FOLDER]";

async function main(work) {
  const { values } = parseArgs({
    options: {
      set: { type: "string" },
      write: { type: "boolean", default: false },
      "emit-inputs": { type: "string" },
      predictions: { type: "string" },
      extra: { type: "string" },
      out: { type: "string" },
    },
  });
  const { set, write, predictions, extra, out } = values;
  const emit = values["emit-inputs"];
  const scored = predictions !== undefined || extra !== undefined;
  const modes = [write, emit !== undefined, scored].filter(Boolean).length;
  if (
    modes > 1 ||
    (predictions !== undefined && extra !== undefined) ||
    scored !== (out !== undefined) ||
    (set !== undefined && !SETS.includes(set))
  ) {
    throw new Failure(USAGE);
  }
  const present = SETS.filter((name) =>
    existsSync(join(FIXTURES, name, "formulas.jsonl")),
  );
  // A producer is scored on the frozen set once there is one.
  const one = set ?? present.at(-1);
  if (emit !== undefined) {
    emitInputs(one, resolve(emit));
    return;
  }
  cargo(["build", ...CARGO]);
  await selfCheck();
  if (scored) {
    const given = (path) => (path === undefined ? undefined : resolve(path));
    const producer = { predictions: given(predictions), extra: given(extra) };
    await external(one, producer, resolve(out), work);
    return;
  }
  const wrong = [];
  for (const name of set === undefined ? present : [set]) {
    const folder = join(work, name);
    mkdirSync(folder);
    wrong.push(...(await checkSet(name, write, folder)));
  }
  if (wrong.length > 0) {
    throw new Failure(
      `${wrong.join("\n")}\n` +
        "if the change is meant, run `npm run evalset:report` and review " +
        "the diff",
    );
  }
  console.log("evaluation set: ok");
}

const work = mkdtempSync(join(tmpdir(), "katex-evalset-"));
try {
  await main(work);
} catch (error) {
  console.error(error instanceof Failure ? error.message : error);
  process.exitCode = 1;
} finally {
  rmSync(work, { recursive: true, force: true });
}
