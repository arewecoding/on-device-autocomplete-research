# Evaluation set

A benchmark for math completion: prefix cases cut from formulas, a typing
simulation and a check by the real KaTeX that no offered edit is invalid. The
engine is measured on it, and a later model has to beat the engine on it. The
design is [the M9 design](../../../docs/rust-release-design.md), section 4.

All commands run from `projects/katex_autocomplete/` and need Node 22.12 or
later, `npm ci` and Rust 1.85 or later (on Windows, from PowerShell).

## The sets

- `seed/`: formulas written here, to build and gate the harness. **Its numbers
  are in-sample**: many of the formulas are part of the corpus the engine was
  built against. Do not quote them as quality.
- `v1/`: frozen. 1,089 formulas and 730 cases: math from SciPy v1.16.0
  docstrings (387) and scikit-learn 1.7.0's user guide (358), with KaTeX
  v0.19.1's screenshot data (119) and the formulas of `seed/` (225) as separate
  strata. **The headline is `scipy` and `sklearn` only**; `invented` is
  in-sample. It leans to statistics, and `ENV0`, `ENV1`,
  `ENV2`, `END` and `DELIM` are small. License texts are in
  [`v1/NOTICE.md`](v1/NOTICE.md), and each formula row names its file and
  object. The files, commits and hashes are pinned in
  `rust/oracle/eval/sources.json`.

A frozen set never changes: the manifest holds the SHA-256 of its files and the
KaTeX version. A change of the cases or of the matching rules makes a new
version; a change of the engine only regenerates the report.

| File                       | Holds                                   |
| -------------------------- | --------------------------------------- |
| `formulas.jsonl`           | the formulas                            |
| `inputs.jsonl`             | the prefix cases, without their answers |
| `gold.jsonl`               | the answers: class, cursor, target      |
| `manifest.json`            | hashes, counts, token-key hashes        |
| `report.json`, `report.md` | the engine's figures                    |

**Tune on the `dev` split only.** `test` is for the verdict.

**Training exclusion.** A model trained for this benchmark must not have seen
the formulas: drop every formula whose token-key hash is in `tokenKeys` of a
manifest, and better drop the source projects altogether.

## Run it

```sh
npm run evalset:check    # regenerate, compare with the committed files, check validity
npm run evalset:report   # the same, writing the files
```

The check fails if any byte differs, if an offered edit is invalid, or, once a
set has `floors.json`, if a gated figure falls below it. The floors of `v1`
hold over all its strata: `ksr`, `hit@5` of P2 and `useful@1` of P0-P3 on
`test`.

## Submit a producer

Write the two input files:

```sh
node rust/oracle/eval/check.mjs --set v1 --emit-inputs ../../../eval-out
```

`inputs.jsonl` holds the prefix cases and `sim-inputs.jsonl` every gold prefix
of the `test` formulas, for the typing simulation. There is no `dev` simulation,
so `ksr` is measured on `test` only: do not tune on it. Both files have rows of
this shape:

```json
{
  "id": "c-00231",
  "prefix": "f(x) = \\fr",
  "display": true,
  "trigger": "automatic"
}
```

Your producer writes **one file** with one line per input id, of both files:

```json
{
  "id": "c-00231",
  "candidates": [
    {
      "start": 7,
      "end": 10,
      "text": "\\frac{}{}",
      "stops": [
        [6, 6],
        [8, 8]
      ]
    }
  ],
  "close": null,
  "preselect": true
}
```

- `start` and `end` are the replaced range of the prefix, in UTF-8 bytes. The
  text after the cursor is not given.
- `candidates` are best first. Exact duplicates are dropped and the first 5 are
  scored.
- `stops` (optional) are tab stops, offsets into `text`.
- `close` (optional) is one candidate that closes the innermost open construct;
  `preselect` (optional) says that Enter may accept the first candidate.
- `confidence` (optional) is read with `--extra` only.
- A row that does not parse, or a candidate outside its prefix or text, is
  counted as malformed and scored as empty. An id without a row is an empty
  list.

**The contract: each prediction depends on its own row only.** The formulas are
public and the simulation's prefixes reveal each other, so this cannot be
enforced. A producer that reads other rows, `gold.jsonl` or `formulas.jsonl` is
not a valid submission.

A toy producer, `toy.mjs`, that offers `\alpha` for every unfinished command:

<!-- prettier-ignore -->
```js
import { readFileSync, writeFileSync } from "node:fs";
const read = (name) => readFileSync(`${process.argv[2]}/${name}.jsonl`, "utf8").trim().split("\n");
const predictions = [...read("inputs"), ...read("sim-inputs")].map((row) => {
  const { id, prefix } = JSON.parse(row);
  const end = Buffer.byteLength(prefix), word = /\\[a-z]*$/.exec(prefix)?.[0];
  const candidates = word ? [{ start: end - word.length, end, text: "\\alpha" }] : [];
  return JSON.stringify({ id, candidates });
});
writeFileSync(`${process.argv[2]}/model.jsonl`, `${predictions.join("\n")}\n`);
```

(Write the file from the program, as here: `>` in Windows PowerShell 5.1 writes
UTF-16.)

## The two tracks

**Raw track**: your predictions as they are.

```sh
node toy.mjs ../../../eval-out
node rust/oracle/eval/check.mjs --set v1 --predictions ../../../eval-out/model.jsonl --out ../../../eval-out
```

**Product track**: your candidates are given to the engine as model proposals,
so its grammar filter, merge, ranking and preselect rule apply. This is what a
user would see. A proposal must start with what is typed, or the engine drops
it.

```sh
node rust/oracle/eval/check.mjs --set v1 --extra ../../../eval-out/model.jsonl --out ../../../eval-out
```

Either writes `engine.score.json`, `model.score.json`, `report.json` and
`report.md` into `--out`, with your `ksr` (the share of keystrokes saved in the
simulation) in `report.md`.

## Does the model beat the engine?

```sh
cargo run --release -q --manifest-path rust/Cargo.toml -p katex-complete-eval -- compare ../../../eval-out/engine.score.json ../../../eval-out/model.score.json
```

Read the last line: `compare` exits with 0 whatever the verdict. It decides on
`test`, on the **product track only**, with a paired bootstrap over split units
(2,000 resamples, fixed seed). The model beats the engine when all hold:

1. the 95% lower bound of `ksr`(model) - `ksr`(engine) is above 0;
2. it is not worse by 0.03 or more, at the 95% bound, in `useful@1` of the
   groups PFX (P0-P3), STRUCT (ENV0-2, END, DELIM, SCRIPT) and CLOSE, in
   `falseClose@1` on NOCLOSE, or in the `preselectWrong` rate over all cases (a
   group with fewer than 30 test cases is reported and left out);
3. no candidate is invalid.

`compare` knows the product track by the `producer` stamp that the harness
writes. The stamp stops mistakes, not forgery.

For model builders, the library also gives the `Vocabulary` token mask
(`GrammarState::allowed_next`) and `closers()`; see
[katex-complete](../../crates/katex-complete/README.md).

## The figures

- `hit@1`, `hit@5`, `mrr@5`: the text before the first tab stop agrees with the
  gold formula and reaches the end of the target.
- `useful@1`: the first candidate agrees with gold as a whole, slots filled,
  and saves at least one key.
- `falseClose@1`: the first candidate closes where gold does not.
- `preselectWrong`: Enter would insert a wrong candidate.
- `ksr`: `1 - keys / characters` when a perfect user types the formulas.
- `invalid`: offered edits that KaTeX refuses once the grammar closes them;
  `unclosable`: edits the grammar cannot close.

Gold is one spelling: `\dfrac` for `\frac` is a miss for every producer.

## `ksr.commandOnly`

For a host that pairs braces itself: how many keys completion saves on command
names alone. It is not frozen, not gated and in no committed report, and it
changes none of the figures above. Ask for it with `--command-only`:

```sh
cargo run --release -q --locked --manifest-path rust/Cargo.toml -p katex-complete-eval -- simulate --command-only --formulas rust/fixtures/eval/v1/formulas.jsonl --out ../../../eval-out/sim.json
```

It types the `test` formulas as `ksr` does, left to right with the gold prefix,
with one difference in what an accept gives:

- A command is a gold token that starts with `\`. A candidate, or `close` (rank
  1), can be accepted when the cursor is before or inside a command, the
  candidate is the structure hit that `ksr` asks for, and its text before the
  first tab stop reaches the end of that command.
- The accept costs the candidate's rank in keys (Tab or Enter, plus one per row
  down) and gives the rest of **that one command name**. It is taken only if the
  rest has more visible characters than the rank; whitespace after a name costs
  no key, so it does not count. The first candidate that can be accepted is
  taken.
- Everything else is typed, one key per visible character: braces, brackets,
  slot contents, environment names, and a second command of the same candidate
  (such as the `\right` of `\left( \right)`) until the cursor gets to it. There
  are no tab stops, so no Tab to leave a slot.

`ksr.commandOnly` is `1 - keys / characters`, over the same characters as
`ksr`: those of the formula without whitespace. A closer that the host inserts
still counts as a typed character, so the figure is the share of the formula
that completion saved, not the share of what such a user presses.

The result holds it as `commandOnly`, with `chars`, `keys`, `ksr`, `malformed`
and the `headline` strata. The printed summary gives `keys`, `ksr` and the
headline's `chars`, `keys` and `ksr`. With `--stdin` the result goes to stdout
and the summary to stderr. The flag also works with `--extra` and
`--predictions`.

## Your own notes (owner only)

The same cases cut from a folder of private Markdown notes. It prints counts
only and writes no file. Only the owner of the notes runs it, with `node`, not
`npm run` (whose banner would print the folder name). In PowerShell:

```powershell
$env:KATEX_NOTES_DIR = "<your notes folder>"
node rust/oracle/eval-notes.mjs                      # or add: --folder <top-level folder>
Remove-Item Env:KATEX_NOTES_DIR
```

`npm run eval:notes:selftest` tests it on made-up notes.
