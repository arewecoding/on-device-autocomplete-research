// The completion oracle (design section 13.3). Builds and runs
// `examples/completions.rs` (release) and renders every candidate with KaTeX:
//   O1, suffix dropped: prefix + new text + closers renders.
//   O2, suffix kept: if the source (as it stands or plus its closers) renders,
//   so does the edited source plus its closers. A source that renders as it
//   stands must still render with its closers.
// Fails on a failure that `fixtures/complete/oracle-allow.jsonl` does not
// cover, on a dead entry of that file (full run), and if the producer dies or
// writes nothing.
// Usage: node rust/oracle/completion-check.mjs [--sample N] [--failures FILE]
// --sample N takes every Nth distinct formula. --failures writes every
// uncovered failure as a JSON line.
import { spawn, spawnSync } from "node:child_process";
import { readFileSync, writeFileSync } from "node:fs";
import { availableParallelism } from "node:os";
import { createInterface } from "node:readline";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
import { Worker, isMainThread, parentPort } from "node:worker_threads";

import katex from "katex";

// The KaTeX `strict` option of each setting, as in strict.mjs.
const STRICT = { error: "error", default: "warn" };
// The classes the allow file may name (see its own reasons). There is none for
// "Too many expansions": an edit can cause that too, so a case of the grammar's
// budget exception is listed by itself.
const CLASSES = {
  // The grammar refuses the source although KaTeX renders it, so the engine
  // does not promise to keep it (design section 8).
  "grammar-refuses-source": (failure) =>
    failure.check === "O2" && !failure.reads,
};
const MAX_REPORTED = 20;

if (isMainThread) {
  await main();
} else {
  work();
}

function work() {
  // KaTeX warns and prints (\message) through the console.
  console.log = console.warn = console.error = () => {};
  const judge = judger();
  parentPort.on("message", (lines) => parentPort.postMessage(judge(lines)));
}

/** Returns the function that checks a batch of the producer's lines. */
function judger() {
  const cache = new Map();
  let renders = 0;

  /** Returns why KaTeX refuses the source, or null. */
  function renderError(source, displayMode, strict) {
    const key = `${displayMode} ${strict} ${source}`;
    let result = cache.get(key);
    if (result === undefined) {
      renders += 1;
      try {
        katex.renderToString(source, {
          displayMode,
          strict: STRICT[strict],
          throwOnError: true,
          trust: false,
        });
        result = null;
      } catch (error) {
        result = error.message;
      }
      cache.set(key, result);
    }
    return result;
  }

  /** The source with `suffix` in place of what follows byte `from`. */
  const completed = (source, from, suffix) =>
    Buffer.from(source).subarray(0, from).toString() + suffix;

  return (lines) => {
    // The lines of a batch are of one formula, which keeps the cache small.
    cache.clear();
    renders = 0;
    const counts = {
      requests: 0,
      invoked: 0,
      candidates: 0,
      close: 0,
      o1: 0,
      o2: 0,
      skipped: 0,
      renders: 0,
    };
    const failures = [];
    for (const line of lines) {
      const request = JSON.parse(line);
      const { display, strict, kept, source } = request;
      counts.requests += 1;
      counts.invoked += request.invoked ? 1 : 0;
      const fail = (check, reason, slot, edit, result) =>
        failures.push({
          check,
          reason: reason
            .replace(/^KaTeX parse error: /, "")
            .replace(/ at (position \d+|end of input): [\s\S]*$/, ""),
          id: request.id,
          source,
          cursor: request.cursor,
          display,
          strict,
          kept,
          invoked: request.invoked,
          reads: request.reads,
          slot,
          ...edit,
          completed: result,
        });
      // O2 asks nothing of a source that renders neither as it stands nor with
      // its closers. Closers that stop it rendering are a failure, not a reason
      // to skip.
      let original = !kept;
      if (kept) {
        const result = completed(source, request.from, request.suffix);
        const reason = renderError(result, display, strict);
        const raw = renderError(source, display, strict) === null;
        original = raw || reason === null;
        if (raw && reason !== null) {
          const edit = {
            start: request.from,
            end: Buffer.byteLength(source),
            new_text: null,
          };
          fail("O2", reason, "source", edit, result);
        }
      }
      for (const item of request.items) {
        counts[item.slot === "close" ? "close" : "candidates"] += 1;
        // O1 asks nothing of an edit after text that cannot be completed, where
        // the formula does not render in this mode either: a display
        // environment cut in inline mode. A grammar that refuses the start of a
        // formula that renders is not excused.
        const hopeless =
          !kept &&
          !item.prefixReads &&
          renderError(request.formula, display, strict) !== null;
        if (!original || hopeless) {
          counts.skipped += 1;
          continue;
        }
        const check = kept ? "O2" : "O1";
        counts[kept ? "o2" : "o1"] += 1;
        const result = completed(item.edited, item.from, item.suffix);
        // The closers must not have to overwrite the candidate's last word.
        const reason = item.replaced
          ? "closers replace the last word"
          : renderError(result, display, strict);
        if (reason !== null) {
          const edit = {
            start: item.start,
            end: item.end,
            new_text: item.text,
          };
          fail(check, reason, item.slot, edit, result);
        }
      }
    }
    counts.renders = renders;
    return { counts, failures };
  };
}

/** The class of the allow file that covers a failure, if one of them does. */
function coveringClass(classes, failure) {
  return classes.find((name) => CLASSES[name](failure));
}

/**
 * Judges planted lines, so that a check or a class that has gone blind fails
 * the run. Returns what is wrong.
 */
function selfCheck() {
  const judge = judger();
  const line = (fields) =>
    JSON.stringify({
      id: 0,
      cursor: 0,
      display: false,
      strict: "error",
      invoked: false,
      reads: true,
      items: [],
      ...fields,
    });
  const item = (edited) => ({
    slot: "0",
    start: 0,
    end: 0,
    text: edited,
    edited,
    from: edited.length,
    suffix: "",
    replaced: false,
    prefixReads: true,
  });
  // No class may excuse a failure the edit of a readable source causes.
  const open = (fields) =>
    judge([line(fields)]).failures.filter(
      (failure) => !coveringClass(Object.keys(CLASSES), failure),
    ).length;
  const wrong = [];
  const expect = (what, fields, count) => {
    const found = open(fields);
    if (found !== count) {
      wrong.push(`${what}: ${found} open failures, expected ${count}`);
    }
  };
  const dropped = { kept: false, source: "x", formula: "x" };
  const kept = { kept: true, source: "x+y", formula: "x+y", suffix: "" };
  expect("a good edit", { ...dropped, items: [item("x^2")] }, 0);
  expect("O1", { ...dropped, items: [item("x^")] }, 1);
  expect(
    "an edit that loops",
    { ...dropped, items: [item("\\def\\a{\\a}\\a")] },
    1,
  );
  expect("O2", { ...kept, from: 3, items: [item("x^")] }, 1);
  expect(
    "closers that break a source that renders",
    { ...kept, from: 3, suffix: "\\nosuchcmd", items: [item("x^")] },
    2,
  );
  return wrong;
}

/** Reads the allow file into the named classes and the listed cases. */
function readAllow(url) {
  const classes = [];
  const cases = new Map();
  const lines = readFileSync(url, "utf8").split("\n");
  for (const [index, line] of lines.entries()) {
    if (line.trim() === "") {
      continue;
    }
    const entry = JSON.parse(line);
    const bad = (why) => {
      throw new Error(`oracle-allow.jsonl line ${index + 1}: ${why}`);
    };
    if (typeof entry.reason !== "string" || entry.reason === "") {
      bad("no reason");
    }
    if (entry.class !== undefined) {
      if (!Object.hasOwn(CLASSES, entry.class)) {
        bad(`unknown class ${entry.class}`);
      }
      classes.push(entry.class);
    } else {
      const key = caseKey(entry);
      if (cases.has(key)) {
        bad("listed twice");
      }
      cases.set(key, { line: index + 1, used: false });
    }
  }
  return { classes, cases };
}

function caseKey({ source, cursor, display, strict, kept, new_text }) {
  return JSON.stringify([source, cursor, display, strict, kept, new_text]);
}

function describe(failure) {
  const { check, reason, source, cursor, display, strict, slot } = failure;
  return (
    `${check} ${display ? "display" : "inline"} strict=${strict} ` +
    `${failure.invoked ? "invoked" : "automatic"} ` +
    `source ${JSON.stringify(source)} cursor ${cursor} ` +
    (slot === "source"
      ? "the source's own closers; "
      : `${slot === "close" ? "close" : `candidate ${slot}`} ` +
        `${failure.start}..${failure.end} -> ` +
        `${JSON.stringify(failure.new_text)}; `) +
    `rendered ${JSON.stringify(failure.completed)}: ${reason}`
  );
}

async function main() {
  const { values } = parseArgs({
    options: {
      sample: { type: "string", default: "1" },
      failures: { type: "string" },
    },
  });
  const sample = Number(values.sample);
  if (!Number.isInteger(sample) || sample < 1) {
    console.error("--sample needs a positive whole number");
    process.exit(1);
  }
  const wrong = selfCheck();
  if (wrong.length > 0) {
    console.error(`self-check failed:\n${wrong.join("\n")}`);
    process.exit(1);
  }
  const root = fileURLToPath(new URL("../../", import.meta.url));
  const allow = readAllow(
    new URL("../fixtures/complete/oracle-allow.jsonl", import.meta.url),
  );
  const manifest = [
    "--manifest-path",
    "rust/Cargo.toml",
    "-p",
    "katex-complete",
    "--example",
    "completions",
  ];
  const build = spawnSync(
    "cargo",
    ["build", "--release", "--quiet", ...manifest],
    { cwd: root, stdio: "inherit" },
  );
  if (build.status !== 0) {
    process.exit(1);
  }

  const started = Date.now();
  const totals = {};
  const failures = [];
  const idle = [];
  let waiting = null;
  let pending = 0;
  const size = Math.max(1, Math.min(availableParallelism() - 2, 8));
  const workers = Array.from({ length: size }, () => {
    const worker = new Worker(new URL(import.meta.url), {});
    worker.on("message", (result) => {
      for (const [name, count] of Object.entries(result.counts)) {
        totals[name] = (totals[name] ?? 0) + count;
      }
      for (const failure of result.failures) {
        failures.push(failure);
      }
      pending -= 1;
      idle.push(worker);
      waiting?.();
    });
    worker.on("error", (error) => {
      console.error(error);
      process.exit(1);
    });
    idle.push(worker);
    return worker;
  });
  /** Resolves when `done()` holds, checked after each finished batch. */
  const until = async (done) => {
    while (!done()) {
      await new Promise((resolve) => {
        waiting = resolve;
      });
    }
  };

  const producer = spawn(
    "cargo",
    ["run", "--release", "--quiet", ...manifest, "--", "--sample", `${sample}`],
    { cwd: root, stdio: ["ignore", "pipe", "inherit"] },
  );
  const exited = new Promise((resolve) => {
    producer.on("error", (error) => {
      console.error(error.message);
      resolve(1);
    });
    producer.on("close", (code) => resolve(code ?? 1));
  });

  let batch = [];
  let formula = null;
  const send = async () => {
    if (batch.length > 0) {
      await until(() => idle.length > 0);
      pending += 1;
      idle.pop().postMessage(batch);
      batch = [];
    }
  };
  const lines = createInterface({
    input: producer.stdout,
    crlfDelay: Infinity,
  });
  for await (const line of lines) {
    // A line starts with its items or its cursor, so read the id by name.
    const id = /"id":(\d+)[,}]/.exec(line)?.[1];
    if (id !== formula) {
      await send();
      formula = id;
    }
    batch.push(line);
  }
  await send();
  await until(() => pending === 0);
  const code = await exited;
  await Promise.all(workers.map((worker) => worker.terminate()));

  const covered = {};
  const open = [];
  for (const failure of failures) {
    const listed = allow.cases.get(caseKey(failure));
    let by = listed === undefined ? undefined : "listed case";
    if (listed !== undefined) {
      listed.used = true;
    }
    by ??= coveringClass(allow.classes, failure);
    if (by === undefined) {
      open.push(failure);
    } else {
      covered[by] = (covered[by] ?? 0) + 1;
    }
  }
  open.sort((a, b) => a.id - b.id || caseKey(a).localeCompare(caseKey(b)));

  const count = (name) => totals[name] ?? 0;
  console.log(
    `${count("requests")} requests (${count("invoked")} invoked), ` +
      `${count("candidates")} candidates and ${count("close")} closes; ` +
      `checked ${count("o1")} O1 and ${count("o2")} O2, ` +
      `${count("skipped")} skipped (nothing to keep or complete), ` +
      `${count("renders")} renders; ` +
      `${((Date.now() - started) / 1000).toFixed(1)} s with ${size} workers` +
      (sample > 1 ? `, every ${sample}th formula` : ""),
  );
  const tally = (list) => {
    const by = new Map();
    for (const failure of list) {
      const key = `${failure.check} ${failure.reason}`;
      by.set(key, (by.get(key) ?? 0) + 1);
    }
    return [...by].sort((a, b) => b[1] - a[1]);
  };
  console.log(
    `${failures.length} failures, ${failures.length - open.length} allowed ` +
      `${JSON.stringify(covered)}, ${open.length} not allowed ` +
      `(${new Set(open.map(caseKey)).size} distinct cases)`,
  );
  for (const [reason, times] of tally(failures)) {
    console.log(`  ${times} ${reason}`);
  }
  for (const failure of open.slice(0, MAX_REPORTED)) {
    console.error(`- ${describe(failure)}`);
  }
  if (open.length > MAX_REPORTED) {
    console.error(`- ... and ${open.length - MAX_REPORTED} more`);
  }
  if (values.failures !== undefined) {
    writeFileSync(
      values.failures,
      open.map((failure) => `${JSON.stringify(failure)}\n`).join(""),
    );
  }
  const dead = [...allow.cases.values()].filter((entry) => !entry.used);
  if (sample === 1 && dead.length > 0) {
    console.error(
      `allow entries that no failure uses, lines ${dead.map((e) => e.line)}`,
    );
    process.exitCode = 1;
  }
  if (code !== 0 || count("requests") === 0) {
    console.error(
      `producer exit ${code}, ${count("requests")} requests: failed`,
    );
    process.exitCode = 1;
  }
  if (open.length > 0) {
    process.exitCode = 1;
  }
}
