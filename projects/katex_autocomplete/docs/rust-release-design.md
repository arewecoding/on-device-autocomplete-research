# M9 design: evaluation set, docs and release readiness

Status: done, 2026-12-30; CI passed at `50322e8`. Designed on branch
`rust-engine` at `0753b4a`. Builds on [the plan](rust-engine-plan.md) (M9 row, D7, "Hooks for the
transformer track"), ADR 0006 (frozen evaluation fixtures, checked-in reports),
ADR 0009 (Rust library), [the M4 engine](rust-engine-design.md) (providers,
`complete_with`), [the M6 WASM design](rust-wasm-design.md) (npm package) and
the owner-only runs of [the M8 design](rust-memory-design.md) (section 12.8).
It merges three design reports ("eval": the evaluation set and benchmark;
"docs": what a stranger needs; "release": publishing without publishing) and
an inventory of the repository, with a judge's checks of the claims that
mattered (section 15). Where the reports disagreed or overran the budget, the
decisions say which won and what was cut. A skeptic review then found 3
blockers, 10 majors and 11 minors; the fixer re-checked each against the code
and revised this design (section 15 lists them and what changed).

**Goal (plan, M9 row):** "Evaluation set of several hundred prefix cases cut
from real formulas; README and API docs; crates.io and npm releases." Budget
3-5 days.

The packages were renamed during M9 (T11, section 14). Text written before that,
here and in the commands, uses the old names `katex-catalog`, `katex-lsp` and
`tauri-plugin-katex` for `katex-complete-catalog`, `katex-complete-lsp` and
`tauri-plugin-katex-complete`.

**Changes to the plan.**

- "crates.io and npm releases" becomes **release-ready**. Publishing is an
  outward, irreversible act under names the owner has not chosen (D7), so M9
  makes every artefact ready (metadata, notices, file lists, dry runs, a
  workflow the owner triggers, a checklist) and publishes nothing (R1). The
  M9 row is reworded to say so (T8), as M5's and M8's were. (The names were
  chosen on 2026-12-30, section 14.)
- The evaluation set needs formulas downloaded from other projects. The fetch
  waits for the owner's approval (Q3), so the harness is built and tested on
  a seed set of formulas written here, and the frozen set v1 is cut last
  (R3, T10b). Q3 is asked when M9 starts, so that v1, the plan's "several
  hundred prefix cases cut from real formulas", lands inside M9. If the owner
  says no, or has not answered when wave 5 ends, the M9 row is reworded to say
  that v1 waits for the fetch (T8).

Paths are relative to `projects/katex_autocomplete/` unless they start with
`.github/` (repository root). `KC:` is `rust/crates/katex-complete/src/`,
`EV:` is the new `rust/crates/katex-complete-eval/`. "Verified" means the
judge read or ran it (section 15); "report" means a design report checked it
and the judge did not re-run it; anything else is **Assumed**.

## 1. Goals and non-goals

Goals:

1. **A frozen evaluation set** of several hundred prefix cases cut from real,
   permissively licensed formulas, with a scorer, a checked-in report and CI
   gates. It is the benchmark the future grammar-constrained transformer must
   beat (plan, "Hooks for the transformer track"), so a model producer plugs
   in through one documented file format: it reads prefixes that carry no
   answer and writes predictions, for the prefix cases and for the typing
   simulation alike.
2. **Docs a stranger can use**: a README per published crate that is also its
   crate docs and runs as doctests, no undocumented public variant, a top
   README with a quick start for each host, a changelog and a release guide.
3. **Release readiness**: every crate and npm package that is meant to be
   published passes its packaging checks with the right files, licenses and
   notices; one script checks all of it in CI; a release workflow publishes
   when the owner pushes a tag and approves the run.
4. **An owner-only run** of the same cases on his notes that prints counts
   only, never run by agents.

Non-goals: publishing, creating accounts or reserving names; renaming crates
before the owner chooses names (Q1); a memory producer in the benchmark (the
M8 owner run measures memory on real notes); a public playground; prebuilt
LSP binaries or a VS Code marketplace listing; a Zed extension; deleting the
TypeScript prototype; an API audit for `#[non_exhaustive]` (R15); a docs
coverage gate; im2latex, arXiv, Wikipedia or MathJax test data; a scripted
registry name check and an npm install smoke test (both are owner steps of
section 7.5); a generator for `THIRD_PARTY_WASM.md` (written once by hand and
checked, R16).

## 2. Facts that drive the design

| #   | Fact                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | Source                                                                                                                                                                     |
| --- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| F1  | The workspace has `version = "0.0.0"` and `publish = false`. `cargo publish --dry-run -p katex-catalog` stops: "`katex-catalog` cannot be published".                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           | `rust/Cargo.toml:7-15`; run (cargo 1.101.0). Verified.                                                                                                                     |
| F2  | `cargo package --no-verify -p katex-complete` fails: "dependency `katex-catalog` does not specify a version". No path dependency has a `version`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               | `rust/Cargo.toml:18`; run. Verified.                                                                                                                                       |
| F3  | `cargo package --list -p katex-catalog` lists 6 files: `.cargo_vcs_info.json`, `Cargo.lock`, `Cargo.toml`, `Cargo.toml.orig`, `src/generated.rs`, `src/lib.rs`. No README, LICENSE or NOTICE; cargo warns "manifest has no documentation, homepage or repository". Compressed it is about 47 KiB (48,249-byte `.crate`).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        | Run. Verified (list, warning); report (size).                                                                                                                              |
| F4  | No crate or package folder holds LICENSE or NOTICE. The root `NOTICE` and `THIRD_PARTY_NOTICES.md` name the KaTeX-derived tables only; the lexer says it reimplements KaTeX's `Lexer.ts`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       | `ls`; `NOTICE`; `THIRD_PARTY_NOTICES.md:5-8`; `KC:lexer.rs:1`. Verified.                                                                                                   |
| F5  | Default package lists ship tests, benches and examples, several of which read files outside the crate (`tests/closers.rs:10`). Every `include_str!` of an outside file in `src/` is inside a `cfg(test)` module (`katex-lsp/src/completion.rs:368`, `messages.rs:110`, `regions/latex.rs:609` under `:586`, `regions/markdown.rs:817` under `:792`), so a library build from a package does not need them. The memory snapshot golden file is read by `tests/snapshot.rs:11` only.                                                                                                                                                                                                                                                                                                                                              | grep. Verified. (The inventory's "`snapshot.rs` includes the golden file" is wrong.)                                                                                       |
| F6  | Explicit targets: `[[bench]]` at `katex-complete/Cargo.toml:26` and `:30`; `[[test]]` with `required-features` and `[[bench]]` at `katex-complete-memory/Cargo.toml:27-31`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | Read. Verified.                                                                                                                                                            |
| F7  | `npm pack --dry-run` of `packages/katex-complete-wasm`: 18 files, 277,665 bytes packed, 832,480 unpacked, no LICENSE or NOTICE; `.js.map` and `.d.ts.map` ship but `src/` does not. The `.wasm` is 774,906 bytes and holds no user name: `scripts/build-wasm.mjs:55-69` remaps the home folder to `~`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | Run; grep of the `.wasm`. Verified.                                                                                                                                        |
| F8  | `tauri-plugin-katex-api` (the guest bindings) is private, version `0.0.0`, `files: ["dist-js"]`, built by `prepare`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | `rust/crates/tauri-plugin-katex/package.json`. Verified.                                                                                                                   |
| F9  | The lint script requires every workspace package to be `private` and pins the WASM package to `0.0.0`; the playground depends on `"0.0.0"`. A release commit breaks both unless it changes them.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                | `scripts/check-workspace-lint.mjs:26`, `:45-47`, `:53-56`; `apps/katex-playground/package.json:14`. Verified.                                                              |
| F10 | The `.wasm` links serde, serde_core, serde_json, itoa, memchr (Unlicense OR MIT), zmij (MIT only), wasm-bindgen, wasm-bindgen-shared, cfg-if and bumpalo; each has its license files in the local cargo registry. Nothing in the npm package names them.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        | `cargo tree -p katex-complete-wasm --target wasm32-unknown-unknown -e normal`; registry `Cargo.toml` files. Verified.                                                      |
| F11 | `origin/main` is the merge of PR #1 (`631a06d`, 2026-12-29). It has `rust/` and is 32 commits behind `rust-engine`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             | `git rev-list --count`, `git ls-tree`. Verified.                                                                                                                           |
| F12 | cargo 1.101 has `cargo publish --workspace`, `-p` lists and `--exclude`. With version `0.1.0` and versioned path dependencies, `cargo package --list` works while `publish = false`, but `cargo package --no-verify -p katex-catalog -p katex-complete` fails at `katex-complete`: "no matching package named `katex-catalog` found / location searched: crates.io index". With `publish = true` the same command packages both (53 files, 219.0 KiB compressed for the core): cargo resolves a sibling from its local overlay only when the sibling is publishable. Cargo prints "ignoring benchmark `complete` as `benches\complete.rs` is not included in the published package" for each excluded explicit target, and `--list` prints Windows paths with `\`. That `--verify` (compiling) then also passes is **Assumed**. | Run by the skeptic on a scratch copy (all four crates) and re-run by the fixer (catalog and core), shared `rust/target`, outputs removed. Verified.                        |
| F13 | crates.io Trusted Publishing: RFC 3691 says a configuration "can only be created after an initial manual publishing of a crate" (current crates.io behaviour **Assumed** the same). npm trusted publishing needs npm CLI 11.5.1+ and Node 22.14.0+, and makes provenance automatically from GitHub Actions.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | rust-lang/rfcs `text/3691-trusted-publishing-cratesio.md:171`; docs.npmjs.com/trusted-publishers, read 2026-12-30. Verified.                                               |
| F14 | The crates.io category slugs `text-processing`, `text-editors`, `parser-implementations`, `mathematics`, `development-tools`, `gui` and `wasm` exist.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                           | `crates.io/api/v1/category_slugs`, 2026-12-30. Verified.                                                                                                                   |
| F15 | CI runs `cargo doc --workspace --no-deps` with `RUSTDOCFLAGS: -D warnings`, `cargo test -p katex-complete --doc`, and the MSRV job runs `cargo test --workspace --locked` on 1.85. `katex-rust.yml` is path-filtered on `rust/**`; the phase-0 workflow runs the TypeScript `eval:check`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       | `.github/workflows/katex-rust.yml:9`, `:33`, `:97-100`, `:171`; `katex-engine-phase0.yml:51`. Verified.                                                                    |
| F16 | The old evaluation has 5 completion fixtures (MRR 0.8 means little) and its "valid" means non-empty text, with no KaTeX render. Its `eval:report` / `eval:check` names are taken.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               | `evaluation/`, `package.json`; inventory (the metric code). Verified (names, count).                                                                                       |
| F17 | The existing prefix evaluation `ranking_eval_does_not_fall` types every command word of the corpus' non-catalog rows with 1-3 letters, gates recall@1, recall@5 and MRR, and covers command words only. `rust/fixtures/corpus.jsonl` has 2,433 rows: 2,060 catalog, 349 nested, 14 `engine.test.ts`, 10 `fixtures.ts`; `rust/fixtures/nested.txt` (written here) has 411 lines, 215 of them non-blank, 20 of those `;;` comments: 181 blank-line separated entries, read by `rust/oracle/build-corpus.mjs:87-89` into the corpus' 349 nested rows (both modes). Neither is "real formulas", and any number measured on `nested.txt` is in-sample for the engine.                                                                                                                                                                | `rust/crates/katex-complete/tests/ranking.rs:317-320`; counts by script. Verified.                                                                                         |
| F18 | Engine output (release CLI): `f(x) = \fr` gives `\frac{}{}`, `\frak{}`, `\frown`, preselected, with tab stops at 6 and 8; `\frac{1}{\pi \sq` gives `\sqrt{}` first; `(1-p)^{n-k` gives no candidate and `close` = `}`; `\left( \frac{a}{b} ` gives `close` = `\right)`; `x^` gives `{}`, not preselected; `f(x) = ` gives nothing; `\` gives five snippets, not preselected; display `\begin{al` gives `aligned}…` first.                                                                                                                                                                                                                                                                                                                                                                                                       | Probe with `target/release/katex-complete.exe` (built 2026-12-29, before the 2026-12-30 memory-preselect change, which does not touch these cases: **Assumed**). Verified. |
| F19 | `Engine::complete_with(request, extra)` merges host-computed proposals; a `Memory` or `Model` proposal must start with the typed text.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          | `KC:engine/mod.rs:90-99`; `KC:engine/validate.rs:362-366`. Verified.                                                                                                       |
| F20 | Licenses: SciPy BSD-3-Clause, scikit-learn BSD-3-Clause, KaTeX MIT, MathJax-src Apache-2.0; GitHub reports NumPy and SymPy as NOASSERTION.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      | GitHub license API and the license files' first lines, 2026-12-30. Verified.                                                                                               |
| F21 | Rustdoc: four `#[allow(missing_docs)] // The names say it.` hide the variants of `CandidateKind`, `CandidateSource`, `ErrorKind` and `TokenClass` (79 variants by the docs report). The `katex-complete` front page is milestone history.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                       | `KC:engine/types.rs:448`, `:469`; `KC:grammar/types.rs:837`, `:884`; `KC:lib.rs:1-6`. Verified (the count is report).                                                      |
| F22 | Stale lines: the memory README says `Cargo.toml` has no `[[bench]]` entry (it has one); `editors/README.md` defers Zed to M9.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   | `rust/crates/katex-complete-memory/README.md:95-96`, its `Cargo.toml:31`; `editors/README.md:82-83`. Verified.                                                             |
| F23 | `CheckResult` is already `#[non_exhaustive]`; `CheckOptions`, `GrammarOptions` and `Macro` are not; the catalog has no `#[non_exhaustive]` at all.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | `KC:grammar/checker.rs:28`, `:43`; `KC:grammar/types.rs:51`, `:68`; grep. Verified (the release report listed `CheckResult` wrongly).                                      |
| F24 | C: has about 3.5 GB free; `rust/target` is shared (about 8.4 GB).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               | `df`, after the fixer's run; inventory. Verified (free space).                                                                                                             |
| F25 | Python 3.12 is installed; the repository has no Python file. Node 24, prettier 3.10.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | Run; `git ls-files`. Verified.                                                                                                                                             |
| F26 | `katex-rust.yml` excludes the plugin (`:13`, `:37`; the plugin has `katex-tauri-plugin.yml`) and covers `packages/katex-complete-wasm/golden/**` only; neither workflow covers the root `LICENSE`, `NOTICE`, `THIRD_PARTY_NOTICES.md`, the rest of the npm package or new `scripts/release-*.mjs`. The verify job (`:57-155`) builds no WASM package and runs no `npm ci` for the plugin; `dist/`, `wasm/` and `dist-js/` are not tracked.                                                                                                                                                                                                                                                                                                                                                                                      | `.github/workflows/katex-rust.yml`, `katex-tauri-plugin.yml:8-30`; `git ls-files`. Verified.                                                                               |
| F27 | `core.autocrlf` is `true` on this machine and the repository has no `.gitattributes`, so a Windows clone may check text files out with CRLF.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    | `git config core.autocrlf`; `ls`. Verified.                                                                                                                                |
| F28 | The CLI and WASM crates inherit `publish.workspace = true` like the published ones, so flipping the workspace flag would make them publishable. The guest package runs `"prepare": "tsc -p tsconfig.json"`. The npm WASM package is named `@arewecoding/katex-complete-wasm` today. The tracked plugin permission files are `permissions/default.toml`, `permissions/autogenerated/**` and `permissions/schemas/schema.json`, written by `build.rs` (`tauri_plugin::Builder::new(COMMANDS).build()`).                                                                                                                                                                                                                                                                                                                           | `rust/crates/*/Cargo.toml:8`; `rust/crates/tauri-plugin-katex/package.json:19`, `build.rs`; `packages/katex-complete-wasm/package.json:2`; `git ls-files`. Verified.       |
| F29 | `Closers` has `complete: bool` ("whether the input with the suffix is complete"); `Analysis::closers` replaces a partial command word first.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    | `KC:grammar/types.rs:977-986`; `KC:grammar/analyze.rs:137`. Verified.                                                                                                      |

## 3. Decisions

| #   | Decision                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        | Why                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| --- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| R1  | **M9 ends at release-ready.** Nothing is published, no account is made, no name is reserved. The owner publishes with the workflow of R18 after choosing names (Q1, Q2).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                        | crates.io versions cannot be deleted; names are open (D7). All three reports agreed.                                                                                                                                                                                                                                                                                                                                                                                                                         |
| R2  | **Set v1 sources**: math in SciPy docstrings and scikit-learn's user guide (BSD-3) are the headline; KaTeX's screenshot data (MIT) and formulas written here are separate strata. Excluded: Wikipedia (CC BY-SA), im2latex and anything cut from arXiv (the curator cannot relicense authors' text), MathJax tests (MathJax-only syntax), NumPy and SymPy (licenses not asserted).                                                                                                                                                                                                                                                                                                                                                                                                                                              | Committed data must be redistributable under Apache-2.0 with attribution (section 4.1). The eval report's choice, minus `katex-spec.ts` (mostly error and probe strings) and the optional im2latex tier (cut: a 12 MB download for aggregate numbers only).                                                                                                                                                                                                                                                  |
| R3  | **Seed first, v1 last.** The harness is built and gated on `rust/fixtures/eval/seed/`, formulas written here (`nested.txt` and new ones). The fetch of section 4.1 is an owner-approved step (Q3, asked when M9 starts); the harvest and filter scripts are written and tested on synthetic files beforehand (T10a), and v1 is harvested, frozen and gated only after the fetch (T10b). Seed numbers are in-sample (`nested.txt` feeds the engine's corpus, F17): the seed report says so and the README quotes v1 only.                                                                                                                                                                                                                                                                                                        | No agent downloads data without the owner's yes. The harness does not depend on which formulas it reads.                                                                                                                                                                                                                                                                                                                                                                                                     |
| R4  | **Frozen, versioned, hashed.** v1 files never change; the manifest holds their SHA-256, the source commits and the KaTeX version, and the scorer refuses a mismatch. A change to cases or matching rules makes `v2/`; an engine change only regenerates the report. Split `dev` / `test` by split unit (section 4.2: a source object, with near-duplicates kept together); tune on `dev` only. The manifest lists every formula's token-key hash for training exclusion. Fixture files are committed with `-text` (`projects/katex_autocomplete/.gitattributes`), so their bytes and hashes are the same on every platform (F27).                                                                                                                                                                                               | ADR 0006. A whole docstring stays on one side of the split. The model's data pipeline must drop the hashed formulas and should drop the source projects (eval report).                                                                                                                                                                                                                                                                                                                                       |
| R5  | **Two suites.** Prefix cases in 14 classes with quotas (section 4.3), including negative positions where no closer comes next, give per-class accuracy; a typing simulation over whole test formulas gives the headline, keystroke savings (`ksr`).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                             | Per-class numbers show where the engine is blind (plain letters, by design) and where a model can win; `ksr` is one number a user feels. Without negatives, a producer that always offers a closer would look perfect on CLOSE. The eval report's design. Cut: `ksr.commandOnly` (added later as an opt-in flag, section 10).                                                                                                                                                                                |
| R6  | **Matching by tokens, no normalisation.** A token hit and a structure hit (section 4.4); the decisive per-case figure is `useful@1`, a structure hit of the first candidate that saves at least one key. `x^2` and `x^{2}` differ; `\dfrac` for `\frac` is a miss. At most 5 candidates per row are scored, after exact duplicates are dropped.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 | Deterministic and the same for every producer. Trailing junk cannot count, and a one-character prediction that saves nothing does not count as a win. Gold is one spelling; the report says so.                                                                                                                                                                                                                                                                                                              |
| R7  | **Inputs without answers, one predictions format, one scorer.** The set ships `inputs.jsonl` (id, prefix, display, trigger) apart from `gold.jsonl`, and `katex-eval` writes `sim-inputs.jsonl`, every gold prefix of the test formulas, for the simulation. Predictions are keyed by input id. Producers: `engine`; an external program writing predictions (raw track); external proposals merged by the engine with `complete_with` (product track). Rust judges matching (it has the lexer and grammar); real KaTeX judges validity. The memory producer is cut.                                                                                                                                                                                                                                                            | A class label or target in the input would give the answer away. The simulation only ever asks at gold prefixes, so a file of them lets an offline model be scored on `ksr`. Our grammar must not judge itself (as in the M4 oracle). The product track measures what users would see from a model (F19). Memory is measured on real notes by M8's run; on docstrings it would show little.                                                                                                                  |
| R8  | **Code layout.** A new unpublished crate `katex-complete-eval` (bin `katex-eval`: `cut`, `run`, `score`, `simulate`, `compare`) in the 1.85 workspace, building in `rust/target`; `cut`, `run` and `simulate` also work from stdin to stdout without writing any file (`--stdin`), which the owner-only run needs (section 9); a Node orchestrator in `rust/oracle/eval/`; the harvest in Python `ast`, run once by T10b and never in CI.                                                                                                                                                                                                                                                                                                                                                                                       | An example in `katex-complete` (the `completions.rs` pattern) cannot hold four tools cleanly. `ast` resolves string-literal escapes in docstrings, which a regex cannot; it parses without running the code.                                                                                                                                                                                                                                                                                                 |
| R9  | **Gates.** CI regenerates the report and fails on any byte difference (a change in quality shows as a reviewed diff), on `invalid > 0`, on any panic, and when a gated figure falls below `floors.json` (set at the first freeze to measured minus 0.01). Gated figures, on `test`: `ksr`, P2 `hit@5` and `useful@1` of the group PFX. No gate on a class or group with fewer than 30 cases; latency is printed, not gated.                                                                                                                                                                                                                                                                                                                                                                                                     | The `--check` pattern of `generate-phase5-report.mjs` and ADR 0006; floors cannot be passed by regenerating. `closerRecall@close` is reported, not gated: the engine fills `close` at every open group, so it is near 1 by construction.                                                                                                                                                                                                                                                                     |
| R10 | **"The model beats the engine"** is decided by `katex-eval compare` on `test`, **product track only**, with a paired bootstrap over split units (2,000 resamples, fixed seed). The model beats the engine when all hold: (a) the 95% lower bound of `ksr`(model) − `ksr`(engine) is above 0; (b) non-inferiority with margin 0.03: the 95% upper bound of engine − model is below 0.03 for `useful@1` of each group PFX (P0-P3), STRUCT (ENV0-2, END, DELIM, SCRIPT) and CLOSE, and the 95% upper bound of model − engine is below 0.03 for `falseClose@1` on NOCLOSE and for the `preselectWrong` rate over all cases; (c) `invalid = 0`. A group with fewer than 30 test cases is reported and left out of (b), and the report says so. The raw track is reported, never decisive.                                            | One named metric per group, decided on intervals rather than on single cases. Pooled groups keep each above about 60 test cases at the v1 quotas (**Assumed** supply). On the product track the engine's own candidates stay in the merge, so paired differences are small where the model adds nothing, and `preselect` is the engine's own rule, so `preselectWrong` cannot be dodged by never preselecting. A model may not buy plain-letter gains by losing the structure the engine already gets right. |
| R11 | **An owner-only run on his notes**, counts only, modelled on `memory-notes.mjs` (section 9).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    | The only check that the docstring set transfers to the writing the library is for.                                                                                                                                                                                                                                                                                                                                                                                                                           |
| R12 | **Rustdoc policy.** A published crate's README is its crate docs (`#![doc = include_str!("../README.md")]`) and its Rust blocks are doctests, run on stable and 1.85. No `#[allow(missing_docs)]` in `src/`. Absolute links in published READMEs. No milestone history in crate docs. No `doc_cfg`, no coverage gate: `missing_docs = "warn"` plus CI's `-D warnings` stays the gate.                                                                                                                                                                                                                                                                                                                                                                                                                                           | One source per example, so README and docs.rs cannot drift (docs report). Relative links break on crates.io and docs.rs. `doc_cfg` behaviour on current nightly is unverified; a feature note written by hand is enough for two features.                                                                                                                                                                                                                                                                    |
| R13 | **Top README restructured, legacy marked, not moved.** Research and data-track sections move to `docs/research-background.md`; TypeScript-era docs get a one-line banner and a "legacy" heading in `docs/README.md`.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            | Moving files breaks links and the `check-format.mjs` list for no reader benefit. The docs report's `docs/legacy/` move, `architecture.md`, playground README and screenshot, new `examples/` files and broad link checker are cut for the budget (the playground README and a link checker were added later).                                                                                                                                                                                                |
| R14 | **Publish set**: `katex-catalog`, `katex-complete`, `katex-complete-memory`, `katex-lsp` (the only install route for the server), `tauri-plugin-katex`, the npm WASM package and the npm guest bindings. Never: the CLI (a debugging tool; can be added later, never withdrawn), the WASM crate (npm only), `katex-complete-eval`, the TypeScript packages, the playground, `editors/vscode`.                                                                                                                                                                                                                                                                                                                                                                                                                                   | Release report; Q2 confirms.                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 |
| R15 | **Version `0.1.0`, in lockstep**, set during M9 with `publish = false` and `private: true` kept, so dry runs show the real version and the release commit only flips flags and names. The release commit sets `publish = true` in each published crate's own `Cargo.toml`, never in `[workspace.package]`, so the CLI, WASM and eval crates stay unpublishable (F28); `release:check` asserts it. Tag `katex-vX.Y.Z`. Pre-1.0 policy of section 7.4. No `#[non_exhaustive]` audit in M9.                                                                                                                                                                                                                                                                                                                                        | Pre-1.0, any breaking change is a minor bump anyway, so the audit buys little now and churns the plugin, LSP and WASM crates (F23). The crate docs say 0.x minors may break `grammar::vocab` and the catalog types.                                                                                                                                                                                                                                                                                          |
| R16 | **Metadata and an `include` allowlist** per published crate; real copies of `LICENSE`, `NOTICE` and `THIRD_PARTY_NOTICES.md` in every published crate and npm package, kept equal to the root by `scripts/sync-licenses.mjs --check`; `THIRD_PARTY_WASM.md` for the npm WASM package, written once by hand from the local registry license files, and checked by `release:check` to name exactly the crates `cargo tree` links. SPDX `license = "Apache-2.0 AND MIT"` for `katex-catalog` (KaTeX tables), `katex-complete` (its lexer reimplements KaTeX's `Lexer.ts`) and the npm WASM package (it bundles both, plus zmij, MIT only); `Apache-2.0` for the others.                                                                                                                                                            | F4, F5, F10. Apache-2.0 asks redistributors to pass on the license and NOTICE; KaTeX's MIT text must travel with the tables; the linked crates' licenses must travel with the `.wasm`. License scanners read the SPDX field, not the notice files. No symlinks (Windows).                                                                                                                                                                                                                                    |
| R17 | **`npm run release:check`**, no publishing, works while `publish = false`: the file lists come from `cargo package --list` on the real tree; the packaging step copies the workspace crates (about 3 MB) to a temporary folder, sets `publish = true` there and runs one multi-package `cargo package` with `CARGO_TARGET_DIR` set to `rust/target` (F12). It runs in a path-filtered workflow of its own (`katex-release-check.yml`) whose filter covers every file it guards (F26). Its compiling variant (`--verify`) runs in CI only.                                                                                                                                                                                                                                                                                       | One check for versions, files, notices, sizes and leaks (section 7.2). `cargo package` on the real tree cannot pass while `publish = false` (F12). `--verify` builds under `target/package`; C: is short (F24).                                                                                                                                                                                                                                                                                              |
| R18 | **Release workflow** `.github/workflows/katex-release.yml`, on tag push and `workflow_dispatch` only: it calls the check workflow, which uploads the `.crate` and `.tgz` files, then a `publish` job behind a `katex-release` environment the owner approves, limited to `katex-v*` tags. The publish job compiles nothing and runs no package scripts while a token is present: `npm publish <tgz> --ignore-scripts` on the checked tarballs and `cargo publish --no-verify` at the checked commit; each token is given to its upload step only. First release with a crate-scoped, expiring crates.io token and a short-lived npm token; Trusted Publishing after it, configured with both the workflow file and the environment (F13). The publisher skips versions already on a registry, so a failed run is re-run safely. | Release report, hardened after review: build scripts and lifecycle scripts must not run beside a token, what is published must be what was checked, and Trusted Publishing must not let another workflow or branch publish without the owner's approval. The built workflow splits this job into three (§14 amendments).                                                                                                                                                                                     |
| R19 | **Placeholder names stay** until Q1. The rename is a blocked task with a checklist of every place a name occurs (section 7.6).                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  | Renaming twice costs more than renaming once.                                                                                                                                                                                                                                                                                                                                                                                                                                                                |

## 4. The evaluation set

### 4.1 Sources (fetch is owner-approved, Q3)

All files are pinned by commit. Sizes are from the GitHub contents API
(2026-12-30); nothing was downloaded.

| Origin (stratum) | Repository, tag, commit                                                       | Files and sizes (bytes)                                                                                                                                                                                                                                                           | License (verified)                                       | Use                                                    |
| ---------------- | ----------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------- | ------------------------------------------------------ |
| `scipy`          | scipy/scipy `v1.16.0`, `4d3dcc103612a2edaec7069638b7f8d0d75cab8b`             | `scipy/stats/_continuous_distns.py` 406,271; `scipy/stats/_discrete_distns.py` 65,473; `scipy/stats/_multivariate.py` 248,624; `scipy/special/_add_newdocs.py` 272,716; `LICENSE.txt` (size not checked). Subtotal 993,084 + license                                              | BSD-3-Clause                                             | headline                                               |
| `sklearn`        | scikit-learn/scikit-learn `1.7.0`, `5194440b5d41e73ff436c45e35aa1476223f753c` | `doc/modules/` `linear_model.rst` 80,737; `svm.rst` 34,842; `model_evaluation.rst` 135,382; `decomposition.rst` 46,912; `mixture.rst` 16,214; `neural_networks_supervised.rst` 15,447; `sgd.rst` 25,346; `kernel_approximation.rst` 13,868; `COPYING`. Subtotal 368,748 + license | BSD-3-Clause (that `COPYING` covers `doc/`: **Assumed**) | headline                                               |
| `katex`          | KaTeX/KaTeX `v0.19.1`, `8000fbd4e29cca2c0cb1e88b745af3ed2f436b66`             | `test/screenshotter/ss_data.yaml` 22,385; `LICENSE`                                                                                                                                                                                                                               | MIT                                                      | stratum: environments, delimiters; not in the headline |
| `invented`       | this repository                                                               | `rust/fixtures/nested.txt` (181 entries, in-sample, F17) and 40-60 formulas written for gaps                                                                                                                                                                                      | ours (Apache-2.0)                                        | seed set; stratum in v1, never in the headline         |
| owner's notes    | local, private                                                                | n/a                                                                                                                                                                                                                                                                               | private                                                  | section 9 only, counts only                            |

Total download about 1.38 MB plus three license files. `sources.json` lists
every file as `{origin, repo, tag, commit, path, url, bytes, sha256, license}`;
the SHA-256 values are filled at fetch time and checked on any rerun. The fetch
(`fetch.mjs`, raw.githubusercontent.com URLs at the pinned commits) writes into
a new empty folder outside the repository, given on its command line; the
owner either runs it or tells an agent to. The harvest only reads that folder.

**Attribution.** `rust/fixtures/eval/v1/NOTICE.md` holds the full BSD-3 and MIT
texts with their copyright lines; the eval README and the license section of
the top README point to it; each formula row names its file and object.
`THIRD_PARTY_NOTICES.md` is not changed for the evaluation data: its copies
ship in packages that hold no evaluation data, where a pointer would be a dead
relative link. Whether formulas this short are
copyrightable at all is not settled here; attribution is kept either way.

**Expected yield**: several hundred unique formulas from SciPy and
scikit-learn (**Assumed**; the eval report counted 40 math blocks in the first
100k characters of `_continuous_distns.py`). T10b reports the real number. If
fewer than 300 formulas survive, more files from the same two projects are
added, which is a second approval.

**Bias, stated in the report:** statistics, display style and `f(x) = …`
lead; environments are few (**Assumed**). Every stratum is reported apart, and
a thin class is never padded with invented cases in the headline.

### 4.2 Harvest, filter and freeze

```text
rust/fixtures/eval/
  README.md                how to run it and how to submit a producer
  seed/formulas.jsonl      formulas written here (stratum invented)
  seed/inputs.jsonl, seed/gold.jsonl, seed/manifest.json,
  seed/report.json, seed/report.md
  v1/                      after T10b: formulas.jsonl, inputs.jsonl, gold.jsonl,
                           manifest.json, NOTICE.md, report.json, report.md,
                           floors.json
projects/katex_autocomplete/.gitattributes   rust/fixtures/eval/** -text
rust/crates/katex-complete-eval/   publish = false; bin katex-eval
rust/oracle/eval/
  sources.json  fetch.mjs  harvest.py  filter.mjs   (T10a)
  check.mjs     validity.mjs                        (T3)
```

`sim-inputs.jsonl` is not committed: `katex-eval cut --sim` writes it from
`formulas.jsonl` on demand (deterministic; its SHA-256 is in the manifest),
and `check.mjs --emit-inputs <folder>` writes both input files for an external
producer.

- **Harvest** (`python -I rust/oracle/eval/harvest.py <folder>`): for `.py`
  files, `ast` takes every string constant (docstrings and `add_newdoc`
  arguments) without importing anything; for `.rst`, the text. It extracts
  `.. math::` blocks (blank-line separated equations are separate formulas,
  display) and `:math:` roles (inline). A block whose lines hold `\\` or `&`
  is also tried wrapped in `\begin{aligned}…\end{aligned}`, as Sphinx wraps
  such blocks in `split` (**Assumed**), and marked `wrapped`.
- **Filter** (`filter.mjs`), in order: KaTeX 0.19.1 renders it in its mode
  under both strictness settings (`rust/oracle/strict.mjs`); at least 3 tokens,
  at least one control word, at most 1,000 bytes; deduplicated on a
  whitespace-free token key. Rejections are counted by reason in the manifest.
- **Rows** (a formula, an input, its gold):

```text
{"id":"scipy-0017","source":"f(x) = \\frac{1}{\\pi \\sqrt{x (1-x)}}","display":true,"origin":"scipy","path":"scipy/stats/_continuous_distns.py","object":"arcsine_gen","unit":"scipy:scipy/stats/_continuous_distns.py:arcsine_gen","split":"test"}
{"id":"c-00231","prefix":"f(x) = \\fr","display":true,"trigger":"automatic"}
{"id":"c-00231","formula":"scipy-0017","class":"P2","cursor":10,"target":"\\frac","goldFrom":7,"depth":0,"inScript":false}
```

- Positions are UTF-8 bytes. An input's prefix is `formula[..cursor]`; the
  text after the cursor is dropped (the typing case). Input ids are opaque
  (numbered in `sha256` order, not by formula or class) and `inputs.jsonl` is
  sorted by id, so neither the order nor the id names the answer.
- **Split unit**: the source object, defined per origin: `scipy`, the
  enclosing class or function, or the first two arguments of `add_newdoc`;
  `sklearn`, the `.rst` file plus the nearest section title above the math
  (so the 8 files give many units); `katex`, the screenshot entry's key;
  `invented`, the formula itself. Formulas whose near-duplicate key (the token
  key with every single letter replaced by `a` and every number by `0`) is
  equal join the unit of the first of them in id order, so near-duplicates
  never cross the split.
- **Split**: `sha256(unit) mod 10 < 4` is `dev`, the rest `test`. The unit is
  also the cluster the bootstrap of R10 resamples.
- **Reruns** of harvest, filter and cut are byte-identical; T10b checks it.

### 4.3 Cutting prefix cases

`katex-eval cut` lists every candidate cut of every formula, then fills the
classes one at a time, the class with the smallest supply first (ties by
name). Within a class it takes candidates in the order of `sha256(id, cursor)`,
skipping a formula that already has 4 cases or a case of that class, until the
quota is met. So rare classes are filled before common ones can use up the
formulas, long formulas do not dominate, and the result is deterministic.

| Class            | Cursor                                                          | Target              | Quota (v1) |
| ---------------- | --------------------------------------------------------------- | ------------------- | ---------- |
| P0               | just after `\`                                                  | the command         | 40         |
| P1, P2, P3       | after 1, 2, 3 letters of an unfinished command word             | the command         | 80, 80, 60 |
| ENV0, ENV1, ENV2 | inside `\begin{` after 0-2 letters                              | `name}`             | up to 50   |
| END              | after `\end{`                                                   | `name}`             | up to 30   |
| CLOSE            | before a gold `}`, `\right…` or `\end{…}`                       | that closer         | 100        |
| NOCLOSE          | inside an open group, where the gold next token is not a closer | the next gold token | 60         |
| SCRIPT           | right after `^` or `_`                                          | the next gold token | 40         |
| DELIM            | after `\left`, `\right`, `\big…`                                | the delimiter       | up to 30   |
| CMD              | a boundary where a command comes next, nothing typed            | the command         | 80         |
| CHAR             | a boundary where an ordinary character comes next               | that character      | 80         |

About 730 cases if supply holds (**Assumed**), about 60% of them in `test`.
A position can qualify for several classes (a CMD or CHAR position inside a
group is also a NOCLOSE position); a position taken by one class is not
reused, so the fill order decides. P3
takes only commands longer than 3 letters.
`depth` and `inScript` are tags, broken down in the report, not classes. The
engine is nearly blind on CMD and CHAR by design (plain letters open nothing,
`docs/rust-engine-design.md` section 5.3; F18): those are the model's room.
The seed set uses the same code with quotas scaled to its size.

### 4.4 Matching

A candidate's result is `prefix[..start] + text` (its edit applied to the
prefix; the edit cannot reach past the cursor because the suffix is dropped).

- **Candidates scored**: per row, exact duplicates (same `start`, `end`,
  `text`) are dropped and the first 5 left are scored; the rest are ignored. A
  row that does not parse, or a candidate whose edit or stops fall outside its
  prefix or text, is counted `malformed` and scored as an empty list.
- **Token hit**: take the result up to the first tab stop (all of it if there
  is none). Its tokens, whitespace ignored, must be a prefix of the gold
  formula's tokens and must reach at least the end of the target. So text
  after the target must agree with gold too, and trailing junk is a miss. For
  CHAR the target is one token.
- **Structure hit**: split the text at its tab stops (`tabStops` ranges,
  relative to the text, as the CLI prints them; a stop with placeholder text
  counts as a slot). The literal segments must match the gold remainder in
  order, each slot matching the shortest balanced gold token run (possibly
  empty) after which the next literal matches. `\frac{‸}{‸}` must really be
  followed by two braced groups.
- **Useful hit**: a structure hit whose `savedChars` (section 4.5) is above 0.
  `useful@1` is the per-group figure of R10. A one-character candidate at
  rank 1 saves nothing (1 − 0 − 1 = 0), so it is never useful.
- **Closers**: the `close` slot is matched as a token hit with target "that
  closer". It is reported, not used in R10: the engine fills it at every open
  group, and on the product track both producers share it.
- **False close**: on NOCLOSE cases, the first candidate's text begins with a
  closing token (`}`, `\right…`, `\end{`), so Enter would close too early.

### 4.5 Metrics

Per class, split, origin, trigger and the two tags:

| Metric                                 | Definition                                                                                                                       |
| -------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------- |
| `hit@1`, `hit@5`, `mrr@5`              | token hit over the candidates (list size 5)                                                                                      |
| `structure@1`                          | structure hit of the first candidate                                                                                             |
| `useful@1`                             | useful hit of the first candidate (structure hit, `savedChars > 0`); per group PFX, STRUCT, CLOSE in R10                         |
| `falseClose@1`                         | NOCLOSE cases: the first candidate closes too early                                                                              |
| `malformed`                            | rows or candidates that break the predictions format; scored as empty                                                            |
| `offered`, `abstention`                | share of cases with a non-empty list; `1 - offered`                                                                              |
| `wrongOnly`                            | offered and no hit (the noise rate)                                                                                              |
| `closerRecall@close`, `closerRecall@1` | CLOSE cases: the `close` slot hits (reported only, near 1 by construction); the first list entry hits                            |
| `preselectWrong`                       | `preselect` true and the first candidate misses (Enter inserts the wrong text)                                                   |
| `invalid`                              | candidates whose edited prefix, completed by `Analysis::closers` (F29), KaTeX rejects (both strictness settings); must be 0      |
| `unclosable`                           | candidates whose edited prefix `closers()` cannot complete (`complete == false`); reported with the rows, not counted as invalid |
| `savedChars`                           | for a structure hit at rank r: literal characters matched minus characters already typed of the word minus r                     |
| `ksr`                                  | typing simulation: `1 - keys / characters` over test formulas (below)                                                            |
| latency                                | p50, p95, p99, max per request; printed to stdout, never in the report                                                           |

**Validity is judged by KaTeX, completed by our grammar.** Our `closers()`
writes the text that closes each edited prefix and KaTeX judges the result, so
a wrong closer can raise a false `invalid` (it is then read and fixed), and a
prefix our grammar cannot close is `unclosable`, listed for review. Our
grammar proposes the completion and KaTeX decides; `invalid` is an upper
bound on real errors, and `unclosable` rows are where it may miss one.

**Typing simulation** (`katex-eval simulate`). Each formula is typed left to
right. After each keystroke the producer is asked with `Automatic` and the
gold prefix. Only gold prefixes are ever asked (accepting a structure hit
inserts gold literals; slots are typed as gold), so the producer answers the
rows of `sim-inputs.jsonl`, one per character boundary of each test formula:
the engine in process, an external producer from its predictions file, keyed
by the same ids. `ksr` is reported on both tracks; R10 uses the product
track. A perfect user accepts when a candidate or `close` has a
structure hit with `savedChars > 0`, at a cost of 1 (Tab or Enter) plus one
per row down; the accepted text up to its first slot is then typed for free,
and each later slot is left with one key (Tab), its literal text free. `ksr`
counts characters of the formula without whitespace. The simulation sends the
gold prefix only, which approximates an editor that keeps inserted closers
after the cursor; the report says so.

### 4.6 Producers and the model plug

The boundary is two input files that carry no answer and one predictions
file. A producer reads `inputs.jsonl` (the prefix cases) and
`sim-inputs.jsonl` (every gold prefix of the test formulas, section 4.5), both
rows of `{id, prefix, display, trigger}`, and writes one line per input id:

```text
{"id":"c-00231","candidates":[{"start":7,"end":10,"text":"\\frac{}{}","stops":[[6,6],[8,8]],"source":"catalog"}],"close":null,"preselect":true}
```

1. **`engine`**: `katex-eval run --producer engine` (default config, list
   size 5), in process for both input files.
2. **External, raw track**: any program reads the two input files and writes
   predictions. A plain continuation is an edit at the cursor with no stops.
   Each prediction must depend only on its own row; this cannot be enforced
   on a public set (the formulas are public, and the simulation's prefixes of
   one formula reveal each other), so the README states the contract, and a
   producer that reads other rows, `gold.jsonl` or `formulas.jsonl` is not a
   valid submission. The same contract holds for the product track.
3. **External, product track**: `katex-eval run --producer engine --extra
preds.jsonl` (and `simulate --extra`) turns each line's candidates into
   `Proposal`s with `CandidateSource::Model` and calls
   `Engine::complete_with` (F19), so the real grammar filter, merge, ranking
   and preselect rule apply. This measures what a user would see.

`katex-eval score` joins predictions with `gold.jsonl`, matches, computes each
candidate's edited prefix and its closers with the grammar, and writes the
matching results plus a validity work list; `validity.mjs` renders the list
with KaTeX in worker threads (the `completion-check.mjs` pattern) and
`check.mjs` merges the counts into the report (validity rule in 4.5).
`katex-eval compare <base> <model>` reads two score outputs and prints the
R10 verdict with its intervals.

For model builders the README also names the other hooks: the `Vocabulary`
mask (`GrammarState::allowed_next`), `closers()` and the training-exclusion
hashes.

### 4.7 Report, commands and CI

- `report.json`: integers as integers, rates rounded to 4 places, the manifest
  hashes, the producer and the KaTeX version. No dates, no timings, so it is
  byte-stable. `report.md` renders from it: a table per class, group and
  split, the strata, the tags, `ksr`, and the 10 most common missed targets
  on `dev` only. Point estimates only; intervals come from `compare`. The seed
  report's header says its numbers are in-sample (F17).
- Commands (cargo from PowerShell):

```text
npm run evalset:check      # build katex-eval (release), run, score, validate; fail on any diff or floor
npm run evalset:report     # the same, writing the report files
node rust/oracle/eval/check.mjs --set v1 --emit-inputs <folder>   # inputs.jsonl, sim-inputs.jsonl
node rust/oracle/eval/check.mjs --set v1 --predictions model.jsonl --out <folder>
node rust/oracle/eval/check.mjs --set v1 --extra model.jsonl --out <folder>
katex-eval compare <folder>/engine.score.json <folder>/model.score.json   # R10 verdict
```

- `check.mjs` reads only the set folder and an explicit `--predictions` or
  `--extra` file. It never reads `KATEX_NOTES_DIR`.
- CI: one step in the `verify` job of `katex-rust.yml` (its `rust/**` filter
  covers `rust/fixtures/eval`, `rust/oracle/eval` and the eval crate). Gated:
  exact match of `report.json` and `report.md`; `invalid = 0`; no panic; on
  `test`, the floors of R9. Until T10b, the seed set is gated the same way
  (exact match and `invalid = 0`; no floors).
- Runtime (**Assumed**): about 700 cases, about 10k simulation requests and
  under 50k KaTeX renders, under 2 minutes after the build (the 240k-request
  oracle takes about 40 s). The eval crate adds one small binary to
  `rust/target`.
- The TypeScript `eval:check` stays as it is (phase-0 workflow).

### 4.8 Worked examples (from F18)

| Typed (`‸` is the cursor)  | Gold next     | Engine output                               | Scoring                                                    |
| -------------------------- | ------------- | ------------------------------------------- | ---------------------------------------------------------- |
| `f(x) = \fr‸`              | `\frac{1}{…}` | `\frac{}{}`, `\frak{}`, `\frown`; preselect | hit@1, MRR 1, structure hit, saved = 9 − 3 − 1 = 5         |
| `f(x) = \frac{1}{\pi \sq‸` | `\sqrt{x …}`  | `\sqrt{}` first of 5                        | hit@1, saved = 7 − 3 − 1 = 3                               |
| `p(k) = … (1-p)^{n-k‸`     | `}`           | empty list; `close` = `}`                   | `closerRecall@close` 1 (reported), `useful@1` 0; not noise |
| `\left( \frac{a}{b} ‸`     | `\right)`     | empty list; `close` = `\right)`             | closer hit (reported); `useful@1` 0, a model can win here  |
| `x^‸`                      | `{`           | `{}`, not preselected                       | hit@1; with gold `2` it would be `wrongOnly`               |
| `\begin{al‸` (display)     | `aligned}`    | `aligned}…` first                           | hit@1                                                      |
| `f(x) = ‸`                 | `\frac`       | nothing                                     | CMD miss, abstention, no noise; a model can score here     |
| `\‸`                       | `\pi`         | five snippets, not preselected              | P0 miss, `wrongOnly`                                       |

## 5. Docs plan

### 5.1 Files

| File                                                                                                            | State   | Outline                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| --------------------------------------------------------------------------------------------------------------- | ------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `README.md`                                                                                                     | rewrite | one paragraph; a real CLI request and answer; status (unpublished, placeholder names, pre-1.0, KaTeX 0.19.1); "use it from" table (Rust, CLI, npm, LSP, Tauri); a quick start per host; what it does not do; "how well it works" between `<!-- eval:begin -->` and `<!-- eval:end -->`, filled from the v1 report only (until then it says "not measured yet"; seed numbers are in-sample); all seven crates with MSRV and features; developing, CI, docs, license |
| `docs/research-background.md`                                                                                   | new     | the README's data track, research trail, earlier projects and prototype links, unchanged                                                                                                                                                                                                                                                                                                                                                                           |
| `rust/crates/katex-complete/README.md`                                                                          | new     | quick start (complete, apply the edit, check); positions (bytes or UTF-16); modes; strictness and definitions; a custom `CandidateProvider`; grammar state, closers and the vocabulary mask; features `serde`, `host`; MSRV; "not affiliated with KaTeX"; license                                                                                                                                                                                                  |
| `rust/crates/katex-catalog/README.md`                                                                           | new     | what the tables are, generated from KaTeX 0.19.1; a `command()` example; feature `serde`; "most users want katex-complete"; MIT notice                                                                                                                                                                                                                                                                                                                             |
| `rust/crates/katex-complete-cli/README.md`                                                                      | new     | `cargo install --path`; the three subcommands; flags from `HELP`; exit codes; `--request-json`                                                                                                                                                                                                                                                                                                                                                                     |
| `rust/crates/katex-lsp/README.md`                                                                               | edit    | install by `cargo install`, a `--help` excerpt, absolute links                                                                                                                                                                                                                                                                                                                                                                                                     |
| `rust/crates/katex-complete-memory/README.md`                                                                   | edit    | fix lines 95-96 (F22); absolute links                                                                                                                                                                                                                                                                                                                                                                                                                              |
| `rust/crates/tauri-plugin-katex/README.md`                                                                      | edit    | the registry dependency form beside the path form                                                                                                                                                                                                                                                                                                                                                                                                                  |
| `packages/katex-complete-wasm/README.md`                                                                        | edit    | release-neutral status; applying an edit; bundler note                                                                                                                                                                                                                                                                                                                                                                                                             |
| `CHANGELOG.md`                                                                                                  | new     | Keep a Changelog; `## [0.1.0] - unreleased` with "Added" per artefact and "Known limits" linking the refusal lists; no replay of M0-M8                                                                                                                                                                                                                                                                                                                             |
| `docs/releasing.md`                                                                                             | new     | section 7.5 checklist (with the registry URLs for the name lookups), 7.4 policy, 7.6 rename list                                                                                                                                                                                                                                                                                                                                                                   |
| `rust/fixtures/eval/README.md`                                                                                  | new     | what the set is, sources and licenses, how to run, the input files (`inputs.jsonl`, `sim-inputs.jsonl`) and the predictions format, the one-row contract, both tracks, the training-exclusion rule, "beats" (R10) and `compare`, a 10-line toy producer                                                                                                                                                                                                            |
| `rust/oracle/README.md`, `rust/README.md`                                                                       | edit    | the eval and release scripts; the crates table gains the eval crate                                                                                                                                                                                                                                                                                                                                                                                                |
| `docs/README.md`                                                                                                | edit    | this design; legacy reading list under "TypeScript prototype (legacy)"                                                                                                                                                                                                                                                                                                                                                                                             |
| `docs/implementation-plan.md`, `phase-1-implementation-plan.md`, `standalone-playground-handoff.md`, `phases/*` | banner  | "Describes the TypeScript prototype; the current design is the Rust plan."                                                                                                                                                                                                                                                                                                                                                                                         |
| `editors/README.md`                                                                                             | edit    | Zed: "not supported yet" without a milestone                                                                                                                                                                                                                                                                                                                                                                                                                       |
| `docs/rust-engine-plan.md`                                                                                      | edit    | M9 row (release-ready), progress paragraph                                                                                                                                                                                                                                                                                                                                                                                                                         |

### 5.2 Rustdoc work (R12)

- `#![doc = include_str!("../README.md")]` in `katex-complete`,
  `katex-catalog` and `katex-complete-memory` (the memory crate's privacy
  sentences move into its README); for `katex-lsp` and the plugin, the README
  stays separate and the crate docs link it.
- One line for each variant behind the four `allow(missing_docs)` (F21); each
  `ErrorKind` line names a formula that raises it.
- Runnable examples on: `Engine`, `CompletionRequest` (UTF-16 and selection),
  `CompletionResponse` with `TextEdit` applied (`replace_range` with UTF-8
  offsets), `CheckRequest`, `CandidateProvider`, `Vocabulary::mask`,
  `katex_catalog::command`, `Memory` and `SharedMemory`.
- Doctests run on 1.85 (MSRV job), so no let chains.
- The docs report ran both quick-start blocks as doctests against the tree
  (report); the API is `propose`, not the plan sketch's `candidates`, so docs
  are written from the code.

## 6. Candidate names (checked 2026-12-30)

All of these returned HTTP 404 (not registered) from
`crates.io/api/v1/crates/<name>` or `registry.npmjs.org/<name>`, with `serde`
and `react` as controls (200). A 404 is not a reservation. Whether npm would
refuse a name as too similar to another is **Assumed** possible; the skeptic
looked up `katex_complete`, `katex_lsp`, `tex-complete`, `math-tab`,
`katexcomplete` and `katex-auto-complete` too (all 404, report). The npm scope
`@arewecoding` is not an npm organisation (`registry.npmjs.org/-/org/arewecoding/package`
answers "Scope not found", report); whether it is a user scope the owner holds
is unknown (that endpoint needs a login).
crates.io has `katex` (Rust bindings to KaTeX, xu-cheng/katex-rs), so a KaTeX
name sits next to an unrelated project; every README says "not affiliated
with the KaTeX project".

| Scheme                                  | crates.io                                                                                                                | npm                                                                | Cost                                                                                                                                                                                             |
| --------------------------------------- | ------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| A `katex-complete` family (recommended) | `katex-complete`, `katex-complete-catalog`, `katex-complete-memory`, `katex-complete-lsp`, `tauri-plugin-katex-complete` | `katex-complete` (WASM), `tauri-plugin-katex-complete-api`         | rename catalog (`package =` key keeps `katex_catalog` in code), lsp crate (binary stays `katex-lsp`) and plugin (its permission and command prefix change, **Assumed** from Tauri's naming rule) |
| A0 today's names                        | `katex-catalog`, `katex-complete`, `katex-complete-memory`, `katex-lsp`, `tauri-plugin-katex`                            | `@arewecoding/katex-complete-wasm` (F28), `tauri-plugin-katex-api` | none, if the owner holds the `@arewecoding` scope (unknown); but `katex-catalog` and `katex-lsp` read as official, `tauri-plugin-katex` as a renderer                                            |
| B `katex-autocomplete`                  | `katex-autocomplete` (+ `-catalog`, `-memory`, `-lsp`), `tauri-plugin-katex-autocomplete`                                | `katex-autocomplete-wasm`, `tauri-plugin-katex-autocomplete-api`   | rename of the core crate in all code and docs (sub-names not looked up)                                                                                                                          |
| C own brand                             | `mathtab` or `texcomplete` (+ suffixes)                                                                                  | `mathtab`, `texcomplete`                                           | largest rename, least discoverable (sub-names not looked up)                                                                                                                                     |

Looked up and free: crates `katex-complete`, `katex-catalog`,
`katex-complete-catalog`, `katex-complete-memory`, `katex-complete-lsp`,
`katex-complete-cli`, `katex-complete-wasm`, `katex-lsp`,
`tauri-plugin-katex`, `tauri-plugin-katex-complete`, `katex-autocomplete`,
`mathtab`, `texcomplete`; npm `katex-complete`, `katex-complete-wasm`,
`@arewecoding/katex-complete-wasm`, `tauri-plugin-katex-api`,
`tauri-plugin-katex-complete-api`, `katex-autocomplete`,
`katex-autocomplete-wasm`, `mathtab`, `texcomplete`. The owner re-checks
by hand before the release commit (the URLs are in `docs/releasing.md`; the
scripted `--names` check is cut).

## 7. Release readiness

### 7.1 Metadata per crate

`rust/Cargo.toml`:

```toml
[workspace.package]
version = "0.1.0"
edition = "2024"
rust-version = "1.85"
license = "Apache-2.0"   # katex-catalog and katex-complete set "Apache-2.0 AND MIT" (R16)
repository = "https://github.com/arewecoding/on-device-autocomplete-research"
homepage = "https://github.com/arewecoding/on-device-autocomplete-research/tree/main/projects/katex_autocomplete"
publish = false   # never flipped here: the release commit sets publish = true in each published crate (R15)

[workspace.dependencies]
katex-catalog  = { path = "crates/katex-catalog",  version = "0.1.0" }
katex-complete = { path = "crates/katex-complete", version = "0.1.0" }
```

Members use `katex-complete = { workspace = true, features = [...] }`. The
plugin inherits nothing: it repeats the fields with `rust-version = "1.92"`
and `katex-complete = { path = "../katex-complete", version = "0.1.0",
features = ["serde", "host"] }`. No `documentation` (crates.io links docs.rs)
and no `authors` (no personal data). Slugs per F14; at most 5 keywords.

| Crate                   | keywords                                          | categories                                                           | extra                                         |
| ----------------------- | ------------------------------------------------- | -------------------------------------------------------------------- | --------------------------------------------- |
| `katex-catalog`         | `katex, latex, math, symbols`                     | `mathematics, parser-implementations`                                |                                               |
| `katex-complete`        | `katex, latex, math, autocomplete, parser`        | `text-processing, parser-implementations, mathematics, text-editors` | docs.rs `all-features = true`                 |
| `katex-complete-memory` | `katex, latex, autocomplete`                      | `text-editors, mathematics`                                          | docs.rs `all-features = true`                 |
| `katex-lsp`             | `katex, latex, lsp, markdown, autocomplete`       | `development-tools, text-editors`                                    |                                               |
| `tauri-plugin-katex`    | `tauri, tauri-plugin, katex, latex, autocomplete` | `gui, text-editors`                                                  | `include` adds `/build.rs`, `/permissions/**` |

Every published crate: `readme = "README.md"` and

```toml
include = ["/src/**", "/README.md", "/LICENSE", "/NOTICE", "/THIRD_PARTY_NOTICES.md"]
```

`src/generated.rs` ships (it is the catalog). Tests, benches, examples,
fixtures, goldens, `guest-js` and JS lockfiles do not. Cargo drops the
explicit `[[bench]]` and `[[test]]` targets of F6 with a warning when their
files are excluded (F12); T5 checks that the packaged manifests build. The
plugin's `build.rs` rewrites `permissions/autogenerated/**` and
`permissions/schemas/schema.json` (F28); they are packaged, so verification
passes only if they regenerate byte for byte (**Assumed**, low risk).

### 7.2 `release:check` (`scripts/release-check.mjs`)

Publishes nothing; works while `publish = false`:

1. Versions equal across the five crates, the path-dependency requirements,
   both npm packages and the playground dependency; with `--tag katex-vX.Y.Z`,
   the tag too.
2. `sync-licenses.mjs --check` passes, and the headings of `THIRD_PARTY_WASM.md`
   name exactly the non-workspace crates of `cargo tree -p katex-complete-wasm
--target wasm32-unknown-unknown -e normal` (F10).
3. For each published crate, `cargo package --list` on the real tree equals
   `rust/release/files/<crate>.txt` (committed), after `\` is turned into `/`
   (F12) and lines are sorted.
4. No listed path has a directory named `fixtures`, `oracle`, `eval`, `tests`,
   `benches`, `examples` or `golden`, and no `.env`. (The release report's
   deny pattern on `snapshot` would have flagged the memory crate's
   `src/snapshot.rs`.)
5. Packaging: `rust/Cargo.toml`, `rust/Cargo.lock` and `rust/crates/` without
   the plugin and any `target` folder (about 3 MB) are copied to a new folder
   under the OS temp directory; there `publish = true` is set for the four
   workspace crates of R14, and one `cargo package --no-verify -p
katex-catalog -p katex-complete -p katex-complete-memory -p katex-lsp` runs
   with `CARGO_TARGET_DIR` set to `rust/target` (F12). Compressed sizes are
   printed; above 1 MB fails (our budget; the registry limit is 10 MB). The
   folder is deleted afterwards. The plugin, a workspace of its own whose
   dependency is not on crates.io yet, is checked with `--list` only.
6. `npm pack --dry-run --json` file lists of both npm packages equal committed
   lists.
7. The `.wasm` holds no home-folder path (F7).
8. No relative link in a published README.
9. `cargo metadata` shows `publish = []` (unpublishable) for
   `katex-complete-cli`, `katex-complete-wasm` and `katex-complete-eval`, and
   no `publish = true` in `[workspace.package]` (R15, F28).

`--verify` runs item 5 without `--no-verify` (compiling under
`rust/target/package`), in CI only (F24).

### 7.3 npm packages

`packages/katex-complete-wasm/package.json` gains `version: "0.1.0"`,
`repository` (with `directory`), `homepage`, `bugs`, `keywords`,
`publishConfig: { "access": "public" }`, and `files` adds `src/index.ts`,
`src/node.ts`, `src/types.ts` (so the source maps resolve), `NOTICE`,
`THIRD_PARTY_NOTICES.md`, `THIRD_PARTY_WASM.md` (npm adds README and LICENSE
by itself; **Assumed** from npm's rules). `private: true` stays until the
release commit; `check-workspace-lint.mjs` pins `0.1.0` and keeps requiring
`private`; the playground depends on `"0.1.0"`. The guest package gets the same
fields and notice files. Packs are built from clean `dist/` and `wasm/`.

The npm WASM package's `license` becomes `Apache-2.0 AND MIT` (R16). The
install smoke test of the earlier draft is cut: the owner's dry run reads the
tarball lists, and checklist step 7 installs from npm.

### 7.4 Versions, semver and MSRV

- First release `0.1.0`; all crates and both npm packages move together; one
  `CHANGELOG.md`.
- Pre-1.0: a breaking change bumps the minor version, anything else the patch.
- Covered: the public Rust API, JSON field names and error codes, LSP setting
  keys, plugin command and permission names. Not covered: ranking and scores,
  diagnostic order beyond the first, CLI output, `Debug` output. `grammar::vocab`
  and the catalog types may change in any minor before 1.0 (said in the crate
  docs).
- A fix that brings `check` closer to KaTeX is a patch; a new pinned KaTeX
  version is a minor bump, named in the changelog. The plugin re-exports
  `katex_complete`, so a breaking core release is a breaking plugin release.
- MSRV 1.85 for the libraries and server, 1.92 for the plugin; raising it is a
  minor bump. After 0.1.0, `cargo-semver-checks` joins CI.

### 7.5 Release workflow and owner checklist

This is the design as first written. The built release workflow has three jobs
in place of the one `publish` job below, and the plugin is compiled in
`package-plugin`; the amendments in section 14 apply where they differ.

Two workflow files:

- `.github/workflows/katex-release-check.yml` runs on push and pull request,
  path-filtered on everything `release:check` guards (F26): `rust/**`
  including the plugin, `packages/katex-complete-wasm/**`, the root
  `LICENSE`, `NOTICE` and `THIRD_PARTY_NOTICES.md`, `CHANGELOG.md`,
  `scripts/release-*.mjs`, `scripts/sync-licenses.mjs`,
  `scripts/check-workspace-lint.mjs`, `apps/katex-playground/package.json`,
  `package.json`, `package-lock.json` and both workflow files. It can also be
  called (`workflow_call`). Its one job: `npm ci`, `npm ci` in the plugin
  folder, `wasm:build` (wasm-pack), the guest build (`dist-js`),
  `release:check --verify` (with `--tag` when called on a tag), and upload of
  the `.crate` files and the two `npm pack` tarballs as artifacts.
- `.github/workflows/katex-release.yml`:

```yaml
on:
  push: { tags: ["katex-v*"] }
  workflow_dispatch: # dry run only
permissions: { contents: read }
jobs:
  check:
    uses: ./.github/workflows/katex-release-check.yml
  publish:
    needs: check
    if: startsWith(github.ref, 'refs/tags/katex-v')
    environment: katex-release # owner is required reviewer; only katex-v* tags may deploy
    permissions: { contents: read, id-token: write }
    # checkout of github.sha (the checked commit); download the check artifacts;
    # node scripts/release-publish.mjs --execute, one step per package
```

`release-publish.mjs` publishes one package at a time, in order: catalog,
complete, memory and lsp, the plugin, then the npm WASM and guest packages;
it skips a version already on its registry; without `--execute` it prints the
plan. While a token is present nothing is compiled and no package script
runs:

- crates: `cargo publish --no-verify -p <crate>` at the checked commit, with
  `CARGO_REGISTRY_TOKEN` set for that step only. The four workspace crates
  were compiled and verified by the check job. The plugin cannot be packaged
  before the core is on crates.io (F12), so the publish job first runs, in a
  step without a token, `cargo package -p tauri-plugin-katex` (compiling, with
  its `build.rs`) once the core is visible in the index, and compares its file
  list with the committed one; then the upload step runs with the token.
- npm: `npm publish <tarball> --ignore-scripts --provenance --access public`
  on the tarballs the check job uploaded, with `NPM_TOKEN` for that step only
  (that provenance works for a tarball argument is **Assumed**). No `npm ci`
  runs in the publish job.

Third-party actions are pinned by commit SHA. First release: a crates.io token
with the `publish-new` and `publish-update` scopes, a crate scope limited to
the chosen names (a pattern such as `katex-*`; that a pattern can cover crates
not yet created is **Assumed**) and an expiry of a few days, plus a
short-lived granular `NPM_TOKEN`, both as `katex-release` environment secrets.
After it: Trusted Publishing (F13), configured on crates.io and on npm with
the repository, the workflow file `katex-release.yml` and the environment
`katex-release` (that crates.io lets the environment be pinned is **Assumed**),
then the tokens are revoked. The environment allows deployments only from
`katex-v*` tags, and a tag ruleset lets only the owner create `katex-v*` tags;
so a workflow changed on a branch cannot publish, with or without tokens. The
`workflow_dispatch` button appears only once the file is on the default
branch (**Assumed**).

Owner checklist (`docs/releasing.md`):

1. Choose names (Q1); an agent does the rename (T11); look the names up again
   by hand (URLs in `releasing.md`).
2. Create the crates.io account (verified email) and the npm account or scope.
3. Merge `rust-engine` into `main` (Q5, F11); CI green; one `workflow_dispatch`
   dry run; read the artifacts' file lists.
4. Release commit: `publish = true` in each of the five crates' own
   `Cargo.toml` (not the workspace), npm `private` removed, the lint rule
   changed (F9), `CHANGELOG.md` dated, the README's "nothing is published"
   sentences.
5. Create the `katex-release` environment (required reviewer: the owner;
   deployment tags `katex-v*`), the tag ruleset, and add the two tokens.
6. `git tag katex-v0.1.0 && git push origin katex-v0.1.0`; approve the run.
7. Check the crates.io pages, docs.rs builds, `cargo install` of the server,
   an install from npm, and the README quick starts in their registry form.
8. Set up Trusted Publishing pinned to workflow and environment; revoke the
   tokens.

A crates.io version can be yanked but never deleted or replaced; a bad release
is fixed by `0.1.1`.

### 7.6 Rename checklist (for T11)

`Cargo.toml` names and `package =` keys; `use katex_complete` only if the core
is renamed; READMEs and doctests; npm names and the playground dependency;
the plugin's `links`, identifier, permissions (`katex:default`) and guest
`invoke` prefix; binary names; the VS Code, Neovim and Helix configs in
`editors/`; `rust/release/files/*.txt`; `check-workspace-lint.mjs`; the
Lattice guide; absolute URLs pointing at `rust-engine` move to `main`.

## 8. Expected results

- `release:check` passes on a clean tree and fails when a fixture is added to
  an `include`, one version differs, a license copy changes, or the CLI's
  `publish` flag is flipped.
- The seed report (in-sample) shows `invalid = 0` and the classes the engine
  covers (P1-P3, ENV, SCRIPT) well above CMD, CHAR and CLOSE `useful@1`, which
  are near zero, and NOCLOSE `falseClose@1` near zero (**Assumed** from F18).
- On v1, `ksr` is unknown; P2 `hit@5` should be near the existing ranking
  gate's 2-letter recall@5 of 0.75 or above (**Assumed**: different formulas).

## 9. Privacy rules for the owner-only run

`rust/oracle/eval-notes.mjs`, run by the owner only, directly with
`node rust/oracle/eval-notes.mjs [--folder NAME]` and `KATEX_NOTES_DIR` set by
him (not through `npm run`, whose banner would print the folder name).
**Agents never run it, never set `KATEX_NOTES_DIR` or `KATEX_NOTES_REPORT`,
and never read the notes folder.** Its rules are those of
`rust/oracle/memory-notes.mjs`:

- it reuses `notes-extract.mjs`, cuts with the same `katex-eval cut --stdin`
  code (formulas piped on stdin, cases on stdout, never a file) and runs the
  `engine` producer and the simulation with `--stdin` (R8);
- output is integers under closed names only, per class and in total, plus the
  safety counters (`invalid`, panics) that must be 0;
- `console.*` is silenced; errors are reported as type and code; the child's
  stderr is dropped except `panic at row N`; only lines matching a closed
  pattern are read from it;
- no file is written: no cases, no predictions, no report;
- an external model is not scored on the notes in M9.

`rust/oracle/eval-notes-selftest.mjs` runs it on a synthetic folder full of
canaries in a temporary directory, asserts that stdout and stderr hold none
(also when the child crashes, forges lines, or writes a malformed line, since
Node's `JSON.parse` messages quote their input), and runs in CI as
`npm run eval:notes:selftest`. The owner may paste the counts into this
file's results section.

## 10. Out of scope (later)

- A memory producer; an external model scored on the notes.
- im2latex or other large external tiers; NumPy, SymPy or mathlib4 sources.
- `ksr.commandOnly` for auto-pairing hosts. (Added on 2026-12-30, after M9, as
  the opt-in `katex-eval simulate --command-only`; it is in no committed report
  and gates nothing. See the [evaluation set](../rust/fixtures/eval/README.md).)
- `docs/architecture.md`, `docs/legacy/` moves, a playground screenshot and
  public hosting, new user examples. (A playground README and a link checker,
  `npm run links:check`, were cut here too and added later.)
- `cargo-semver-checks` (after 0.1.0). The `#[non_exhaustive]` and builder audit
  was cut from M9 and done afterwards, before `0.1.0` (section 16).
- Prebuilt LSP binaries, a VS Code marketplace listing, a Zed extension.
- Deleting the TypeScript prototype packages.

## 11. Risks and what is Assumed

- **Domain skew**: the headline is scientific-Python math. The owner-only run
  is the check on transfer to notes.
- **A public test set can be tuned against or trained on.** The split and the
  exclusion hashes only limit this.
- **Yield and thin classes**: the formula count and the ENV, END and DELIM
  supply are **Assumed**; a class under 30 cases is reported, never gated.
- **Gold is one spelling**: `\dfrac` for `\frac` is a miss for every producer.
- **The simulation's approximation** (gold prefix only) favours closers a host
  keeps; stated in the report.
- **Packaging the plugin** cannot go beyond `--list` before `katex-complete`
  is on crates.io (F12); its compiled dry run happens during the release, after
  the core is uploaded. Its `build.rs` rewrites the packaged permission files,
  which verification accepts only if they come out byte for byte the same
  (**Assumed**, low risk; official plugins publish this way, **Assumed**). That
  build runs in a job of its own (`package-plugin` in `katex-release.yml`) with
  no environment, secret or `id-token`; the later upload, in `publish-rest`,
  uses `--no-verify` and compiles nothing. As of 2026-12-30 the workflow has not
  run.
- **Irreversibility**: a crates.io version is forever; the dry runs and the
  environment approval are the guards.
- **Line endings**: without `-text`, a Windows clone with `core.autocrlf`
  would change the fixtures' bytes and fail the SHA-256 check (F27); T1 adds
  the attribute before any fixture is committed.
- **Disk**: `--verify` and new crates' builds must stay in CI or in
  `rust/target`; C: has about 3.5 GB. `release:check` copies about 3 MB to the
  OS temp folder and deletes it.
- **Effort**: about 5 days of agent work as cut here (**Assumed**). Cut
  already: the scripted name check, the install smoke test, the
  `THIRD_PARTY_WASM.md` generator, intervals in the report (they live in
  `compare` only) and the optional-argument rule of the structure matcher. If
  it still runs long, cut in this order: T9 (owner notes run), the variant
  docs (T4), `compare` (then R10 is decided by hand from two reports).

## 12. Open questions for the owner

| #   | Question                                                                                                                                                                                                                                                           | Recommendation                                                                                                                                                                     |
| --- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Q1  | Which names (section 6), and npm unscoped or under `@arewecoding/` (not an npm organisation today; a user scope is unknown)?                                                                                                                                       | Scheme A, unscoped (`katex-complete` on npm is free; the scope's ownership is unknown).                                                                                            |
| Q2  | Whether and when to publish, at which first version, and which artefacts?                                                                                                                                                                                          | Publish `0.1.0` after the merge to `main`, green CI and the v1 report; the seven artefacts of R14; not the CLI, no prebuilt binaries.                                              |
| Q3  | May an agent download the files of section 4.1 (about 1.38 MB plus three license files, BSD-3 and MIT, from raw.githubusercontent.com at the pinned commits) into a folder outside the repository, and commit the formulas extracted from them with their notices? | Yes, and answered when M9 starts, so that v1 lands inside M9 (T10b). Without it the benchmark is only the in-sample seed set of formulas written here, and the M9 row is reworded. |
| Q4  | May the README and changelog quote counts from the private-notes runs (for example "agrees with KaTeX on all 32,629 unique note formulas")?                                                                                                                        | No new ones: README figures come from the committed corpus and the evaluation set; the plan keeps what it already says.                                                            |
| Q5  | Merge `rust-engine` into `main` before the release?                                                                                                                                                                                                                | Yes: `repository` and README links should point at `main`, which is 32 commits behind (F11).                                                                                       |

## 13. Tasks

Tasks in a wave own disjoint files. Cargo runs from PowerShell, one build at a
time in `rust/target`; no new target folder. "Gates" are `cargo fmt`, `clippy
-D warnings`, `cargo test --workspace`, `cargo doc -D warnings`, `npm run
lint` and `format:check`. Agents never read the notes folder or run
`eval-notes.mjs`, `oracle:notes` or `memory-notes.mjs`.

| Task                                                | Owned files                                                                                                                                                                                                                                                                                                                                                        | Depends           | Wave | Done when                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| --------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ----------------- | ---- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| T1 Eval crate and cutter                            | `EV:Cargo.toml`, `EV:src/main.rs`, `EV:src/cut.rs`, `EV:src/case.rs`, `rust/Cargo.lock`, `rust/fixtures/eval/seed/formulas.jsonl`, `projects/katex_autocomplete/.gitattributes` (new, R4)                                                                                                                                                                          | -                 | 1    | `katex-eval cut` writes seed `inputs.jsonl` and `gold.jsonl` of every class it has supply for, in the fill order of 4.3, counts per class printed; `cut --sim` writes `sim-inputs.jsonl`; inputs carry no class, target or formula id; split units as in 4.2; `--stdin` reads formulas from stdin, writes to stdout and creates no file; a rerun is byte-identical; tests cover each class, the fill order, multi-byte text and stdin mode; `publish = false`; builds on 1.85; gates green                                                                                                                                                           |
| T4 Rustdoc and crate READMEs                        | `KC:lib.rs`, `KC:engine/types.rs` (doc comments only), `KC:grammar/types.rs` (doc comments only), headers of `katex-catalog/src/lib.rs` and `katex-complete-memory/src/lib.rs`, the READMEs of `katex-complete`, `katex-catalog`, `katex-complete-cli`, `katex-lsp`, `katex-complete-memory`, `tauri-plugin-katex`                                                 | -                 | 1    | no `allow(missing_docs)` in `src/`; every item of 5.2 has a running example; README Rust blocks run as doctests on stable and 1.85; stale lines of F22 fixed; gates green                                                                                                                                                                                                                                                                                                                                                                                                                                                                            |
| T2 Producers, scorer, simulation, compare           | `EV:src/run.rs`, `EV:src/score.rs`, `EV:src/simulate.rs`, `EV:src/compare.rs`, `EV:tests/*`                                                                                                                                                                                                                                                                        | T1                | 2    | the rows of 4.8 are unit tests with those scores; a planted gold producer scores `hit@1` = 1 and an empty one abstention 1; a hit followed by junk tokens is a miss; a one-character CHAR hit is not `useful`; duplicates are dropped and a sixth candidate ignored; a malformed row counts as `malformed`; an `--extra` proposal the grammar refuses is dropped; `simulate` reads predictions keyed by `sim-inputs` ids; `run` and `simulate --stdin` write no file; `compare` says "beats" for a planted producer that adds useful CMD candidates and not for the engine against itself; no new dependency beyond the lock (`serde`, `serde_json`) |
| T5 Cargo metadata, version, licenses                | `rust/Cargo.toml`, the `Cargo.toml` of the five published crates and of the CLI and WASM crates (version inheritance only), `rust/crates/tauri-plugin-katex/Cargo.toml` and `Cargo.lock`, `rust/Cargo.lock` (after T1), `scripts/sync-licenses.mjs`, the LICENSE/NOTICE/THIRD_PARTY copies in crate and package folders, `THIRD_PARTY_NOTICES.md` (lexer sentence) | T1, T4            | 2    | version `0.1.0`, `publish = false` kept; license fields as R16; `cargo package --list` of each published crate shows README and the three notice files and no tests, benches or examples; the procedure of 7.2 item 5, run once by hand on a temporary copy, packages the four workspace crates (outputs removed); no metadata warning; `sync-licenses --check` fails after an edit to one copy; plugin tests pass; gates green                                                                                                                                                                                                                      |
| T3 Orchestrator, validity, report, CI               | `rust/oracle/eval/check.mjs`, `rust/oracle/eval/validity.mjs`, `rust/fixtures/eval/seed/{inputs.jsonl,gold.jsonl,manifest.json,report.json,report.md}`, root `package.json` (`evalset:*`, `eval:notes:selftest`), `.github/workflows/katex-rust.yml` (eval step, T9's selftest step)                                                                               | T2                | 3    | `npm run evalset:check` passes on the seed set and fails when one rank in `popular.rs` changes; a planted invalid candidate counts as `invalid` and an unclosable one as `unclosable`; `--emit-inputs` writes both input files; `--predictions` scores a toy file, `ksr` included; the seed report says "in-sample"; CI step added                                                                                                                                                                                                                                                                                                                   |
| T6 npm packages and notices                         | `packages/katex-complete-wasm/package.json` and `README.md`, `rust/crates/tauri-plugin-katex/package.json`, `scripts/check-workspace-lint.mjs`, `apps/katex-playground/package.json`, `package-lock.json`, `packages/katex-complete-wasm/THIRD_PARTY_WASM.md` (by hand)                                                                                            | T5                | 3    | `npm pack --dry-run` of both packages lists LICENSE, NOTICE and the notices; the WASM package's license is `Apache-2.0 AND MIT`; `THIRD_PARTY_WASM.md` holds the license text of each crate of F10; `npm run lint`, `test` and `build` pass                                                                                                                                                                                                                                                                                                                                                                                                          |
| T9 Owner-only notes script                          | `rust/oracle/eval-notes.mjs`, `rust/oracle/eval-notes-selftest.mjs`                                                                                                                                                                                                                                                                                                | T2                | 3    | the selftest passes on its synthetic canary folder, crash, forged-line and malformed-line cases included; the exact owner command is in the eval README (T8). The real run is not made                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| T10a Harvest and filter scripts                     | `rust/oracle/eval/{sources.json,fetch.mjs,harvest.py,filter.mjs}`, `rust/oracle/eval/testdata/*` (tiny invented `.py` and `.rst` files)                                                                                                                                                                                                                            | T1                | 3    | on the invented files, `harvest.py` finds docstring and `add_newdoc` math with escapes resolved, `.. math::` blocks, `:math:` roles and multi-line blocks, and sets `object` and `unit` as 4.2 says; `filter.mjs` counts rejections by reason; `fetch.mjs` refuses to run without an explicit new empty folder and checks SHA-256 when known; nothing is downloaded                                                                                                                                                                                                                                                                                  |
| T7 Release check and workflows                      | `scripts/release-check.mjs`, `rust/release/files/*.txt`, `scripts/release-publish.mjs`, `.github/workflows/katex-release-check.yml`, `.github/workflows/katex-release.yml`, root `package.json` (`release:check`), `scripts/check-format.mjs` (new files)                                                                                                          | T3, T5, T6        | 4    | `release:check` passes on a clean tree on Windows and in CI, and fails when a fixture enters an `include`, one version differs, a license copy changes, or the CLI becomes publishable; the check workflow's filter covers the list of 7.5 and it builds the WASM and guest packages before checking; `release-publish.mjs` without `--execute` prints the order and which step holds which token; CI green on push                                                                                                                                                                                                                                  |
| T8 Docs                                             | `README.md`, `docs/research-background.md`, `CHANGELOG.md`, `docs/releasing.md`, `rust/fixtures/eval/README.md`, `rust/README.md`, `rust/oracle/README.md`, `docs/README.md`, legacy banners (5.1), `editors/README.md`, `docs/rust-engine-plan.md`, this file (results section), `scripts/check-format.mjs` (the new docs; T7 has finished with it)               | T3, T7, T9        | 5    | each quick start runs once as written from a clean clone in its path or git form (registry forms are checked at T12, step 7); a 10-line toy producer is scored, `ksr` included, by following the eval README alone; the eval block says "not measured yet"; the plan's M9 row says release-ready (and that v1 waits for the fetch, if Q3 is not yes by then); `format:check` passes                                                                                                                                                                                                                                                                  |
| T10b Fetch and freeze v1 (**blocked on owner**, Q3) | `rust/fixtures/eval/v1/*`, `sources.json` hashes, the README eval block                                                                                                                                                                                                                                                                                            | T8, T10a, Q3      | 6    | the owner-approved fetch made into a folder outside the repository; at least 300 formulas and 500 cases; all render; rejections counted by reason; reruns byte-identical; PFX, STRUCT, CLOSE and NOCLOSE have at least 30 `test` cases each, or the report says which do not; a 30-row sample read by a reviewer agent other than the author, named in section 14; `floors.json` set; the README eval block filled from v1; CI gates v1                                                                                                                                                                                                              |
| T11 Rename (**blocked on owner**, Q1)               | the places of 7.6                                                                                                                                                                                                                                                                                                                                                  | T7, Q1            | 6    | the chosen names looked up again by hand and still free; all gates and the other workflows green                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                     |
| T12 Release (**owner**, Q2)                         | the release commit and tag (7.5, steps 2-8)                                                                                                                                                                                                                                                                                                                        | T10b, T11, Q2, Q5 | 7    | not part of M9's "done"                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |

Waves: (1) T1, T4; (2) T2, T5; (3) T3, T6, T9, T10a; (4) T7; (5) T8; (6)
T10b once Q3 is yes, and T11 once Q1 is answered; then the owner's T12. T3
wires T9's selftest into `package.json` and CI; that line is checked at the
end of wave 3. M9 is done when T1-T10b are in and CI is green; if Q3 is not
yes by the end of wave 5, M9 is done at T1-T10a with the reworded row, and
T10b follows the owner's answer. T11 and T12 are outside M9's "done".
Estimated about 5 days of agent work (**Assumed**); the cut order is in
section 11.

## 14. Results

2026-12-30. T1-T11 are built; T12 (release) is the owner's.
Nothing was published and no note was read by an agent. The one download was
the owner-approved fetch of 4.1 (Q3). CI on GitHub passed at `50322e8`, so the
Linux output matches. The first run, at `207228a`, failed once in an M7
language server test; the cause and fix are in `rust-lsp-design.md` section 21.

**v1** (T10b): the 16 pinned files matched their stated sizes; their SHA-256
values are now in `sources.json`. Harvest: 2,219 formulas (413 blocks, 1,806
inline) from 13 files (`mixture.rst` kept none after filtering). Kept 864 (scipy
387, sklearn 358, katex 119), 9 of them
wrapped; rejected: 648 too few tokens, 501 no control word, 193 duplicate, 12
KaTeX, 0 escape-swallowed, 0 control character, 0 too long, 1 needs trust. With
the 225 seed formulas: 1,089 formulas, 576 split units (the largest holds 53),
730 cases, every quota met. Reruns of harvest, filter and cut gave the same
bytes.

The `needs-trust` rule came from review, after the sources were deleted: its one
row (`katex-0038`, `\includegraphics`, drawn by KaTeX as an error) was removed
from `formulas.jsonl`, the count added to the manifest, and the set cut again.
The filter gives a refused row its number first, so no other id moves; that a
rerun of harvest and filter gives exactly these rows is **Assumed**.

| Class | P0  | P1  | P2  | P3  | ENV0 | ENV1 | ENV2 | END | CLOSE | NOCLOSE | SCRIPT | DELIM | CMD | CHAR |
| ----- | --- | --- | --- | --- | ---- | ---- | ---- | --- | ----- | ------- | ------ | ----- | --- | ---- |
| dev   | 14  | 29  | 23  | 22  | 7    | 7    | 5    | 10  | 24    | 27      | 11     | 10    | 28  | 23   |
| test  | 26  | 51  | 57  | 38  | 10   | 10   | 11   | 20  | 76    | 33      | 29     | 20    | 52  | 57   |

On `test`, the groups PFX (172), STRUCT (100), CLOSE (76) and NOCLOSE (33) all
have at least 30 cases. In the headline strata (scipy and sklearn) NOCLOSE has
18 and most single STRUCT classes fewer than 10; the report says so.

| `test`                   | all strata | headline |
| ------------------------ | ---------- | -------- |
| `ksr`                    | 0.2243     | 0.1967   |
| `hit@5`, P2              | 0.8246     | 0.9697   |
| `useful@1`, group PFX    | 0.4535     | 0.5714   |
| `useful@1`, group STRUCT | 0.4400     | 0.4103   |
| `preselectWrong`, PFX    | 0.3081     | 0.1810   |

1,735 candidates validated, 0 invalid, 0 unclosable, 0 false closes. CMD, CHAR
and CLOSE `useful@1` are 0, as expected. `floors.json` (all strata, R9):
`ksr` 0.2143, `p2Hit5` 0.8146, `pfxUseful1` 0.4435. `evalset:check` and so CI
now gate v1.

**Sample** (30 rows: 13 scipy, 12 sklearn, 5 katex, chosen by hash) read by the
T10b builder agent, which wrote neither `harvest.py` nor `filter.mjs`: all are
whole formulas with resolved escapes. The `katex` rows are layout test strings.
A review agent then read its own sample of the harvested set (mulberry32, seed
20261230: 30 formulas, 30 cases), before `katex-0038` was removed, and passed
it.

**Known limits of v1**, from review, kept because they follow from 4.2:

- A formula that contains another is not its near-duplicate, so such pairs cross
  the split (the review counted 10 of 30 characters or more, 2 in the headline
  strata).
- Chained units leave scikit-learn 54 `dev` formulas and 304 `test`, a 15% share
  of `dev` where the hash aims at 40%.
- The bias 4.1 expects is only partly what was found: `scipy.stats` leads and
  environments are few, but 361 of the 864 harvested formulas are display style.
  `report.md` states the counts.

**Seed set** (in-sample, so not quoted as quality): 225 formulas, each its own
split unit, 549 cases, 7,924 simulation prefixes, 1,324 candidates validated, 0
invalid, 0 unclosable, `ksr` 0.2655 on `test`.

**Sizes.** The four workspace crates package to 54, 229, 34 and 78 KB; the
`.wasm` is 774,906 bytes (261,742 gzip).

**Quick starts** were run on 2026-12-30 in a copy of the working tree without
ignored files (not a clone from GitHub), with the shared `rust/target` and
offline caches: Rust, command line, JavaScript, playground and language server
(installed into a temporary `--root`) ran; the Tauri registration compiled in a
scratch crate, not in an app. The toy producer of the eval README scored on
both tracks, `ksr` included.

**Amendments to the sections above**, found in review; where they differ, this
list holds:

- 4.2: near-duplicates join whole units, not single formulas. A chain of them
  can therefore make one large unit; `cut` prints the unit sizes, and T10b
  reports them.
- 4.3: a cursor with a blank prefix is not cut.
- 4.4: a structure hit is also a token hit.
- 4.5: `savedChars` counts no space and no comment; an offer is accepted only
  if it adds literal text. `closerRecall@close` is 0.84 on the seed set, not
  near 1. Open: the simulated user accepts when `savedChars > 0`, which leaves
  out the cost of the later Tabs.
- 4.6 and R10: `run` stamps each prediction with `producer`, and `compare`
  decides "beats" only between `engine` and `engine` or `engine+extra`.
- 4.7: `check.mjs` also reads `rust/oracle/eval/sources.json`; `report.json`
  also holds `validated`, `simulation.missing` and `simulation.extraUnfit`.
- F10 and 7.2 item 2: the `.wasm` also links the standard library, `dlmalloc`
  and `hashbrown`, noted in `THIRD_PARTY_WASM.md`; lint checks the registry
  crates named in the built module. `cargo tree` needs
  `-e normal,no-proc-macro`.
- 7.5, R18 and 11: the release workflow has three jobs on separate machines
  (`publish-core`, `package-plugin` without environment or secrets,
  `publish-rest`), so the owner approves twice. A version on a registry is
  skipped only if its checksum matches. The check workflow's filter also has
  `tsconfig.base.json`.
- 7.5: after Trusted Publishing the workflow needs a step that gets a crates.io
  token from OIDC; it has none yet ([releasing.md](releasing.md)).
- `filter.mjs` has two more rejection reasons: `escape-swallowed`, and
  `needs-trust` for a harvested formula with a command that `trust: false`
  draws as an error.
- 4.1, 4.5 and 4.7 (T10b): the reports of a set with `scipy` or `sklearn`
  formulas also hold `headline` metrics per split and `simulation.headline`,
  those two strata together; the README quotes these. `compare` (R10) and the
  floors (R9) still use all strata, the in-sample `invented` included.

**T11, rename** (the owner chose scheme A of section 6, npm unscoped): the
names of section 6 are now in the manifests, scripts, workflows and READMEs
([releasing.md](releasing.md#names)). Looked up again the same day, read-only:
the five crate names and both npm names answered 404 (`serde` and `react`
200). Nothing was reserved. The older sections of this and the other design
documents keep the names of their time.

- Folders keep their names (7.6 does not ask for folder renames), so CI paths
  and links do not move; `release-check.mjs` maps names to folders.
- The catalog stays the dependency `katex-catalog` with
  `package = "katex-complete-catalog"`, so code says `katex_catalog`; its own
  README says `katex_complete_catalog`. The server's library is now
  `katex_complete_lsp`; its binary, `serverInfo.name`, log prefix and the
  editor configurations stay `katex-lsp`.
- The plugin is `katex-complete` to Tauri: commands
  `plugin:katex-complete|…`, permissions `katex-complete:…`. The rule is
  now read in the sources (section 6 had it as Assumed): tauri-utils 2.11.1
  `acl::build` keys a plugin's permissions, on the app side, by its
  `links` value without `tauri-plugin-` (the plugin's own build uses the
  package name, which is the same here). That `katex-complete:default` grants the commands in a
  real app is **Assumed**: the hand check of the plugin's README ran under the
  old name, and the IPC tests do not use capability files.
- New, not in 7.5: `katex-complete` is both a crate and an npm package, so
  `release-publish.mjs --only <name>` picks the crate and `--npm` the npm
  package. Without it the npm step would have found the crate.

**Open for the owner**: Q2-Q5; whether the npm WASM license should also name
`Unicode-3.0`; whether R10 and the floors should leave out `invented`.

## 15. Judge's checks

What was verified, and how (2026-12-30, at `0753b4a`; no project file other
than this one, `docs/README.md` and `scripts/check-format.mjs` was changed;
nothing was downloaded, published or reserved):

- **Cargo**, from PowerShell in `rust/`: `cargo package --list -p
katex-catalog`, `cargo package --no-verify -p katex-complete` (failed on the
  version, F2), `cargo publish --dry-run -p katex-catalog` (refused, F1),
  `cargo tree` for the WASM and LSP crates, `cargo publish --help` and
  `cargo package --help`. Only `target/package` was touched. After review,
  the skeptic and the fixer ran `cargo package --no-verify` on a scratch copy
  with version `0.1.0`, once with `publish = false` and once with
  `publish = true` (F12); the `.crate` files were removed.
- **npm**: `npm pack --dry-run --ignore-scripts --json` of the WASM package
  (F7); a grep of the `.wasm` for the user name and registry paths.
- **Engine**: the release CLI on the eight examples of 4.8 (F18).
- **Code**, by reading: the four `allow(missing_docs)`, the crate front page,
  `complete_with`, the model-proposal rule, the `non_exhaustive` attributes,
  every `include_str!` in `src/`, the explicit targets, the lint script, the
  manifests, the CI lines, `notes.mjs` and `memory-notes.mjs` guards,
  `ranking.rs` gates, the corpus counts.
- **Web, read only**: crates.io and npm name lookups and crates.io category
  slugs; GitHub's license API, contents API (sizes) and tag refs (commits);
  the first lines of the SciPy, scikit-learn and KaTeX license files;
  RFC 3691 and the npm trusted-publishers page.

Where the reports were wrong or incomplete:

- release: `CheckResult` is already `#[non_exhaustive]` (F23); its deny
  pattern `snapshot` would flag `src/snapshot.rs` (7.2, item 4).
- eval: its "6 SciPy files, about 1.18 MB" names no files; the four chosen
  here total 993,084 bytes, and six likely candidates total 1,588,323.
  `katex-spec.ts` is dropped (R2).
- inventory: "`snapshot.rs` includes `tests/golden/snapshot-v1.json`" is
  wrong; only `tests/snapshot.rs:11` does (F5). `origin/main` also holds one
  commit not on `rust-engine`, the merge itself.
- docs: line numbers of the four attributes are 448, 469, 837 and 884 (the
  enums follow them); otherwise confirmed where checked.

Not checked (all **Assumed**): the docs report's rustdoc coverage numbers and
its 79-variant count; that its quick-start blocks pass as doctests; the
packed size of the guest package; that the compiling `--verify` of the four
workspace crates passes (packaging with `--no-verify` was run, F12); the
plugin's `build.rs` behaviour under verification; that `cargo publish
--workspace` skips `publish = false` members (the design uses explicit `-p`
lists instead); that npm adds README and LICENSE by itself and may refuse
similar names; that `npm publish <tarball> --provenance` works; that a
crates.io crate-scope pattern covers crates not yet created and that crates.io
Trusted Publishing can pin an environment; that the `workflow_dispatch`
button needs the file on the default branch; current crates.io Trusted
Publishing rules beyond the RFC; that scikit-learn's `COPYING` covers `doc/`;
that Sphinx wraps multi-line math in `split`; the KaTeX screenshot data's
entry count; the formula yield, class supply (NOCLOSE included), group sizes
and all runtime figures; that a margin of 0.03 is a fair non-inferiority
margin at these sizes; the Tauri rename rule for permissions; the effort
estimate.

### 15.1 Skeptic review and what changed

The fixer re-checked each finding (2026-12-30): the B1 commands were re-run
on a scratch copy with the shared `rust/target` (outputs removed); the rest
by reading the files cited. Every finding holds; none was rejected.

| #   | Finding                                                                                         | Check                                                                        | Change                                                                                                            |
| --- | ----------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------- |
| B1  | `cargo package` (beyond `--list`) fails for every crate but the catalog while `publish = false` | Re-run: fails with `publish = false`, packages with `publish = true` (F12)   | R17 and 7.2 item 5: package a temporary copy with `publish = true`; plugin `--list` only; T5 runs it once by hand |
| B2  | Case rows hold `class`, `target`, `goldFrom`; producers were told to read them                  | 4.2 and 4.6 as written                                                       | R7, 4.2, 4.6: `inputs.jsonl` (id, prefix, display, trigger) apart from `gold.jsonl`; opaque ids                   |
| B3  | `ksr` cannot be computed for an external producer                                               | 4.5 and 4.6 as written                                                       | `sim-inputs.jsonl` of every gold prefix; predictions keyed by input id; R10 on the product track                  |
| M1  | R10 vague, noise-decided, weaker-of-two pooling, intervals unused                               | Quotas × 60% `test`                                                          | R10 rewritten: named metric per group, paired bootstrap verdict by `compare`, product track, groups ≥ 30          |
| M2  | Token hit accepts trailing junk; a one-character hit saves nothing; no truncation rule          | 4.4, 4.5                                                                     | Token hit must agree with gold up to the first stop; `useful@1`; dedupe and top 5; `malformed`                    |
| M3  | CLOSE has positives only; `closerRecall@close` is near 1 by construction                        | Engine fills `close` at every open group (F18)                               | NOCLOSE class and `falseClose@1`; `closerRecall@close` reported, not gated                                        |
| M4  | Publish job rebuilds with tokens present; publishes something other than what was checked       | Guest `prepare: tsc` (F28)                                                   | 7.5: publish the checked tarballs with `--ignore-scripts`, `cargo publish --no-verify`, one token per step        |
| M5  | Trusted Publishing and the environment not pinned                                               | 7.5 as written                                                               | Pin workflow file and environment; environment limited to `katex-v*` tags; tag ruleset                            |
| M6  | CI filters miss what `release:check` guards; no WASM or guest build before it                   | F26                                                                          | `katex-release-check.yml` with its own filter and build steps, owned by T7                                        |
| M7  | M9's "done" leaves out v1, the plan's main deliverable; seed numbers in-sample                  | Plan row; F17                                                                | Q3 asked at the start; T10a in wave 3, T10b inside M9; seed labelled in-sample                                    |
| M8  | T1-T9 likely over 5 days                                                                        | Task list                                                                    | Cut `--names`, smoke test, WASM notice generator, report intervals, optional-argument rule; cut order updated     |
| M9  | Registry-form quick starts cannot run before publishing; the reader of the sample is unnamed    | T8, T10 as written                                                           | T8 checks path or git forms; registry forms at T12 step 7; T10b names a reviewer agent                            |
| M10 | SPDX `Apache-2.0` hides MIT parts                                                               | `NOTICE`, `THIRD_PARTY_NOTICES.md:5-8`, `KC:lexer.rs:1`, F10                 | R16: `Apache-2.0 AND MIT` for catalog, core and the npm WASM package                                              |
| m1  | A0's npm name wrong; scope status                                                               | `packages/katex-complete-wasm/package.json:2`                                | Section 6 and Q1 corrected                                                                                        |
| m2  | `--list` prints `\` on Windows                                                                  | Seen in the fixer's run                                                      | 7.2 item 3 normalises separators                                                                                  |
| m3  | No `.gitattributes`; `core.autocrlf=true`                                                       | F27; git warns "LF will be replaced by CRLF" on this tree                    | R4: `rust/fixtures/eval/** -text`, added by T1                                                                    |
| m4  | Split "object" undefined; near-duplicates can cross                                             | 4.2 as written                                                               | Split unit defined per origin; near-duplicate key                                                                 |
| m5  | Class fill order undefined                                                                      | 4.3 as written                                                               | Smallest supply first, fixed order                                                                                |
| m6  | `nested.txt` count; in-sample numbers in the README                                             | 411 lines, 215 non-blank, 20 comments, 181 entries; `build-corpus.mjs:87-89` | F17 and 4.1 corrected; README block from v1 only                                                                  |
| m7  | Owner run needs stdin mode; malformed child line                                                | R8 and T1/T2 as written                                                      | `--stdin` in R8, T1, T2; selftest covers malformed lines                                                          |
| m8  | Validity relies on our `closers()`                                                              | F29                                                                          | 4.5: KaTeX judges, grammar completes; `unclosable` counted                                                        |
| m9  | Nothing keeps CLI, WASM, eval unpublishable                                                     | F28                                                                          | R15: per-crate flag in the release commit; 7.2 item 9                                                             |
| m10 | Plugin `build.rs` rewrites packaged permission files                                            | F28; tracked files listed                                                    | 7.1 and section 11 note it (low risk)                                                                             |
| m11 | `THIRD_PARTY_NOTICES.md` pointer would be dead in packages                                      | 4.1 as written                                                               | Pointer dropped; eval README and top README point to `v1/NOTICE.md`                                               |

## 16. Public API audit before 0.1.0

2026-12-31. This audit and `ksr.commandOnly` (section 10) came after the last
push, so CI has not run on them. Every public item of the published crates was read in the source:
`katex-complete-catalog`, `katex-complete`, `katex-complete-memory`,
`tauri-plugin-katex-complete` and the library of `katex-complete-lsp`.
`katex-complete-eval`, the CLI and the WASM crate are not published and were
not audited. No item was removed or renamed, and no serde attribute changed.

### 16.1 `katex-complete-catalog`

| Item                                                                                                                                                                                                                                                                              | Decision            | Reason                                                                                                                                                                                                       |
| --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| `Strictness`                                                                                                                                                                                                                                                                      | `#[non_exhaustive]` | A setting; `KaTeX` has more values of `strict` than the two here.                                                                                                                                            |
| `ArgType`, `SizeUnits`, `MaxColumns`, `Placement`                                                                                                                                                                                                                                 | left exhaustive     | The core matches each of them without a wildcard, so a new value fails to compile until the engine handles it. A new value is then a breaking change, which 7.4 already allows for catalog types in a minor. |
| `Declaration`, `BodyKind`, `Source`, `Tier`, `MacroBody`, `FontContext`                                                                                                                                                                                                           | `#[non_exhaustive]` | Generated facts that can grow.                                                                                                                                                                               |
| `Command`, `Environment`, `CharacterMacro`, `GrammarFacts`, `Completion`, `Modes`, `ModeUnits`                                                                                                                                                                                    | `#[non_exhaustive]` | Read-only table rows. No constructor: only the generated tables make them.                                                                                                                                   |
| `KATEX_VERSION` and the lookup and predicate functions (`command`, `commands`, `commands_with_prefix`, `environment(s)`, `character_macro(s)`, `delimiters`, `is_*`, `takes_*`, `lacks_*`, `first_char_code_glyph`, `command_glyph_gaps`, `character_glyph_gaps`) and the methods | unchanged           | All total; `Option` where an entry may be missing. All are `#[must_use]`.                                                                                                                                    |

### 16.2 `katex-complete`

| Item                                                                                                                                                                 | Decision                                                                               | Reason                                                                                                                                                                                                                                                                                                                      |
| -------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `CandidateKind`, `CandidateSource`, `ContextKind`, `ErrorKind`, `MacroError`, `Definitions`, `TokenClass`, `BadTokenKind`                                            | already `#[non_exhaustive]`                                                            | Can grow.                                                                                                                                                                                                                                                                                                                   |
| `TriggerKind`, `PositionEncoding`                                                                                                                                    | `#[non_exhaustive]`                                                                    | Settings; editors have a third kind of each (LSP has UTF-32 and a trigger for incomplete lists).                                                                                                                                                                                                                            |
| `TokenKind`, `Terminal`                                                                                                                                              | `#[non_exhaustive]`                                                                    | Lexical classes; a new `KaTeX` construct can add one. Variants can still be built, so a decoder is not affected. `literal/number.rs` has one wildcard arm, because the `literals` example compiles that file from outside the crate. A test in `token.rs` matches every variant, so a new one still fails to compile there. |
| `MathMode`, `Mode`                                                                                                                                                   | left exhaustive                                                                        | `KaTeX` has two modes of each (`displayMode` is a boolean; math and text). Callers match both.                                                                                                                                                                                                                              |
| `CompletionRequest`, `AnalyzeRequest`, `CheckRequest`, `EngineConfig`                                                                                                | already `#[non_exhaustive]` with `new`/`Default` and `with_*`; added `PartialEq`, `Eq` | Built by users.                                                                                                                                                                                                                                                                                                             |
| `GrammarOptions`, `CheckOptions`                                                                                                                                     | `#[non_exhaustive]`, added `with_*` methods, `PartialEq`, `Eq`                         | Built by users; `Default` stays. Struct literals, with or without `..Default::default()`, no longer compile outside the crate.                                                                                                                                                                                              |
| `Macro`                                                                                                                                                              | `#[non_exhaustive]`, added `with_parameters`                                           | Built by users with `Macro::new`, which counts the parameters; the fields stay public.                                                                                                                                                                                                                                      |
| `CompletionResponse`, `Candidate`, `TextEdit`, `TabStop`, `Proposal`, `CompletionContext`, `AnalysisReport`, `Diagnostic`, `CloserPiece`, `Closers`, `OpenConstruct` | already `#[non_exhaustive]`                                                            | `Proposal` and `TabStop` have `new`; `Proposal` has `with_*`.                                                                                                                                                                                                                                                               |
| `Token`, `Rejection`, `Allowed`, `BadToken`, `VocabError`                                                                                                            | `#[non_exhaustive]`                                                                    | Read-only for users.                                                                                                                                                                                                                                                                                                        |
| `CheckResult`                                                                                                                                                        | already `#[non_exhaustive]`; added `PartialEq`, `Eq`                                   | Read-only.                                                                                                                                                                                                                                                                                                                  |
| `host::{Complete, Analyze, Check, EngineOptions}`                                                                                                                    | already `#[non_exhaustive]`; added `Clone`, `PartialEq`, `Eq`                          | Deserialized from a host. `EngineOptions` has `Default` and public fields; Rust callers use `EngineConfig`.                                                                                                                                                                                                                 |
| `Span`                                                                                                                                                               | left exhaustive                                                                        | A start and an end, built everywhere with a literal; no third field is expected.                                                                                                                                                                                                                                            |
| `Analysis`, `ClassSet`, `CmdId`, `DenySet`, `TokenMask`, `Vocabulary`, `Grammar`, `GrammarState`, `Engine`, `RequestContext`                                         | unchanged                                                                              | Each has a private field, so none can be built by literal. `Analysis` keeps `state`, `diagnostics` and `partial` public: they are its result.                                                                                                                                                                               |
| `CandidateProvider`                                                                                                                                                  | left open, not sealed                                                                  | Hosts implement it. A later method needs a default body.                                                                                                                                                                                                                                                                    |
| `check`, `next_token`, `analyze`, `feed_source`, the constructors and methods                                                                                        | unchanged                                                                              | What can fail returns `Result` or `Option`; values that matter are `#[must_use]`.                                                                                                                                                                                                                                           |

`CompletionContext` has no public constructor, so a host cannot unit-test its
`CandidateProvider::propose` without running an `Engine`. A constructor can be
added later without a breaking change.

The `CheckOptions` row replaces the decision in `rust-tauri-design.md` not to
mark it `#[non_exhaustive]`. The struct listing in `rust-checker-design.md`
predates the attribute too.

### 16.3 Memory, plugin and language server

| Item                                                                                          | Decision                                                                                                                     | Reason                                                                                       |
| --------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------- |
| memory: `MemoryConfig`                                                                        | already `#[non_exhaustive]`; added `with_max_formulas`, `with_max_formula_bytes`, `with_max_origin_bytes`, `PartialEq`, `Eq` | Built by users from `Default`.                                                               |
| memory: `SnapshotHeader`                                                                      | `#[non_exhaustive]`, added `PartialEq`, `Eq`                                                                                 | Read from a file, never built by hand.                                                       |
| memory: `Ingest`, `RestoreError`                                                              | already `#[non_exhaustive]`                                                                                                  | Counts and errors.                                                                           |
| memory: `Memory`, `SharedMemory`, `MemoryProvider`, `FormulaId`, `Snapshot` and their methods | unchanged                                                                                                                    | Private fields. Their `Debug` impls were already written so that no formula text is printed. |
| plugin: `Error`                                                                               | already `#[non_exhaustive]`                                                                                                  | Its serialized `{ code, message }` is unchanged.                                             |
| plugin: `Builder`, `init`, `katex_complete` re-export                                         | added `Debug` to `Builder`                                                                                                   | Private fields, builder methods, `#[must_use]` on the type.                                  |
| `katex-complete-lsp` library                                                                  | unchanged                                                                                                                    | Declared not a public API; its exports are `#[doc(hidden)]` for the binary and the tests.    |
