# Rust deterministic engine plan

Status: done, 2026-12-31: M0 to M9 are built, and ADR 0009 (milestone M0) is
accepted, so the Rust engine replaces the TypeScript one of ADR 0008. Nothing is
published. The plan was drafted on 2026-12-22.

## Goal

Rebuild the deterministic KaTeX completion engine as a Rust library that:

1. **other people can use on their own**: a crate, an npm package (WASM), a real
   language server, and a Tauri plugin, all from one core;
2. **plugs into Lattice**, the owner's Tauri notes app;
3. **becomes the grammar layer of the transformer track later**: the same parser
   state that drives deterministic completion must be able to say which next
   tokens are legal, so it can mask a model's output.

Training stays in Python/PyTorch on Colab. Everything that runs while the user
types (parser, checker, engine, later model inference) is Rust.

### Out of scope for this plan

- Any neural model, tokenizer or training code (transformer track).
- The Phase 2 data pipeline (2D ingestion onward). It stays in TypeScript/Node
  until the transformer track decides where corpus tooling lives.
- Full KaTeX rendering. We check structure; we never produce HTML.

## Decisions

| #   | Decision                    | Choice                                                                                                                                                                                                                                                                                                                                                      | Why                                                                                                                                                                                                |
| --- | --------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| D1  | How suggestions are checked | **Our own KaTeX grammar checker in Rust**, built from KaTeX's own command tables. The real KaTeX is used only in tests, as an oracle.                                                                                                                                                                                                                       | Keeps the library independent (no embedded JS engine), fast enough to run per token, and gives the transformer track its legal-next-token mask.                                                    |
| D2  | Newlines and display math   | **Allowed.** Requests carry `mode: Inline \| Display`. Newlines are whitespace, as in KaTeX. Display-only environments (`align`, `equation`, `gather`, `split`) are legal in display mode.                                                                                                                                                                  | The single-line rule was a policy choice, not a KaTeX limit, and it blocks the multi-line goal. Lattice needs both: it has delimited inline math and separate LaTeX blocks (confirmed 2026-12-22). |
| D3  | Text positions              | Byte offsets inside the core; the public API takes a `PositionEncoding` (`Utf8` or `Utf16`). JS, WASM, Tauri and LSP adapters default to `Utf16`.                                                                                                                                                                                                           | Rust users expect bytes; browsers, CodeMirror and LSP count UTF-16 code units.                                                                                                                     |
| D4  | Sync or async               | **Sync.** One call is microseconds. Debouncing and cancellation belong to the host.                                                                                                                                                                                                                                                                         | Simpler API for every host; no runtime dependency.                                                                                                                                                 |
| D5  | Extension point             | A public `CandidateProvider` trait. Profile completion, memory and later the model are all providers.                                                                                                                                                                                                                                                       | The TypeScript engine only accepted a retriever, so a model had no clean place to plug in.                                                                                                         |
| D6  | Layout                      | **Decided:** Cargo workspace at `projects/katex_autocomplete/rust/`, in this repository, with small atomic commits. crates.io and npm publish from a subdirectory, so no move is needed to release.                                                                                                                                                         | Keeps history, fixtures and the TypeScript reference side by side.                                                                                                                                 |
| D7  | License and names           | **License decided: Apache-2.0** (2026-12-23), for the whole project, with a NOTICE crediting KaTeX (MIT). Chosen for its explicit patent grant and because it puts no limits on Lattice, which may be sold. **Names decided** (2026-12-30): the `katex-complete` family ([releasing](releasing.md#names)); crates keep `publish = false` until the release. | Names must be settled before anything is published.                                                                                                                                                |

## Architecture

```text
rust/
  crates/
    katex-catalog/        `katex-complete-catalog`: generated command and symbol tables
    katex-complete/       the core: lexer, grammar state, checker, engine
    katex-complete-memory/  optional: remembered formulas (in memory; the host saves them)
    katex-lsp/            `katex-complete-lsp`: language server, binary `katex-lsp`
    katex-complete-cli/   debugging CLI (analyze / check / complete, JSON out)
    katex-complete-eval/  benchmark harness, binary `katex-eval`; not published
    katex-complete-wasm/  wasm-bindgen bindings (npm release prepared at M9)
    tauri-plugin-katex/   `tauri-plugin-katex-complete`: Tauri v2 plugin, JS bindings
  oracle/                 Node scripts that run real KaTeX to produce test expectations
  fixtures/               shared golden cases and the frozen evaluation set (eval/v1)
```

The core is one crate with modules rather than many small crates, so the public
API can change freely until v1.

### Core modules

- **`lexer`**: produces control words, control symbols, characters, `{ }`,
  `[ ]`, `^ _`, `&`, `\\`, comments and whitespace, with byte spans. Never fails.
- **`grammar`** (detailed in [the M2 design](rust-grammar-design.md)): a
  tolerant pushdown state machine fed one token at a time.
  `GrammarState` is a small, cheaply clonable stack of frames:
  - `Group { kind: Brace | Bracket }`
  - `Argument { command, index, arg_type }`, with argument types taken from KaTeX:
    `math`, `text`, `color`, `size`, `raw`, `primitive`, `hbox`, `url`;
  - `Environment { name, row, column, alignment: bool }`;
  - `LeftRight { open_delimiter }`, plus text versus math mode and pending scripts.

  It exposes:
  - `state_at(cursor)`: what is open at the cursor (used for completion);
  - `allowed_next()`: classes of tokens that keep the formula completable. This is
    the future decoder mask, and the engine uses it to decide what to offer;
  - `closers()`: the shortest suffix that would make the formula complete
    (`}`, `\right.`, `\end{aligned}`), used both to check prefixes and to offer
    "close this" suggestions.

- **`check`**: whole-formula checking with error spans (unknown command, wrong
  argument count, `&` outside an alignment environment, unbalanced
  `\left`/`\right`, double superscript, display-only environment in inline mode,
  `\hline` not at row start). It returns positions, which the TypeScript version
  threw away.
- **`engine`**: triggers, candidate providers, ranking, deduplication, snippets.

### Public API (sketch)

```rust
pub struct Engine { /* catalog, config, providers */ }

impl Engine {
    pub fn new(config: EngineConfig) -> Self;
    pub fn with_provider(self, provider: Box<dyn CandidateProvider>) -> Self;

    pub fn complete(&self, request: &CompletionRequest) -> CompletionResponse;
    pub fn analyze(&self, source: &str, cursor: usize, mode: MathMode) -> GrammarState;
    pub fn check(&self, source: &str, options: &CheckOptions) -> CheckResult;
}

pub struct CompletionRequest<'a> {
    pub source: &'a str,
    pub selection: Range,            // in `encoding` units
    pub encoding: PositionEncoding,  // Utf8 | Utf16
    pub mode: MathMode,              // Inline | Display
    pub max_candidates: usize,
    pub macros: &'a [Macro],         // host-defined macros, e.g. \RR -> \mathbb{R}
}

pub struct Candidate {
    pub label: String,
    pub kind: CandidateKind,         // Command | Snippet | Environment | Closer | Formula
    pub edit: TextEdit,              // range + new_text
    pub snippet: Option<Snippet>,    // template with ${n} tab stops
    pub score: f32,
    pub source: CandidateSource,     // Profile | Memory | Model | ...
    pub detail: String,
}

pub trait CandidateProvider: Send + Sync {
    fn candidates(&self, ctx: &CompletionContext<'_>) -> Vec<Candidate>;
}
```

## Catalog v2

The probe-based catalog built on 2026-12-22 (`scripts/extract-katex-catalog.mjs`)
knows names and argument counts only. KaTeX exports its internal tables
(`_functions` in `defineFunction.ts`, plus environments, symbols and macros), so
v2 reads them directly:

1. Bundle `node_modules/katex/src` with esbuild (already installed) into a
   throwaway module and dump, for every name: `numArgs`, `numOptionalArgs`,
   `argTypes`, `allowedInText`, `allowedInMath`, `infix`, `primitive`; for
   symbols, mode and group; for environments, display-only and alignment
   flags; for string macros, the argument count from `#n` in the expansion.
2. Keep the render probes as a cross-check: every entry's example must render.
3. Keep the curated 89 as the `core` tier for ranking.
4. Generate `katex-catalog/src/generated.rs` (static arrays sorted by UTF-8
   bytes, searched with binary search, so the crate has no dependencies),
   committed, with a `--check` mode, the same pattern as the TypeScript profile.

As built (M1): `scripts/extract-katex-grammar.mjs` writes
`packages/katex-language-profile/data/katex-grammar.json` (1,044 commands, 33
environments, 53 delimiters), and `scripts/generate-rust-catalog.mjs` turns it
into the Rust tables. Function-style macros take their argument count from the
probe catalog, with a small hand-written table for the rest (`\tag`).

Note, 2026-12-31: the counts above are those of M1. The file now has 1,035
commands, 33 environments and 61 delimiters.

## Correctness targets

The TypeScript engine had known grammar defects. The Rust version must get these
right, and each one gets a test:

- `\sum`, `\int`, `\lim` take **no** brace arguments (TypeScript used snippet slots as arity).
- A command waiting for arguments does not claim an unrelated `{` later on.
- `\left( ... \right)` and `\middle` are tracked; closing suggests `\right)`.
- `&` and the column index are tracked inside alignment environments only.
- `[` opens an optional argument only directly after a command that takes one.
- `\begin{` offers environment names; `\al` no longer ranks `\begin{aligned}` above `\alpha`.
- Text mode follows KaTeX's `text` argument type, not just `\text`.

How we verify:

- **Differential tests against real KaTeX.** `oracle/` runs katex.js over a
  corpus and writes `{source, mode, valid, error_position}`. A Rust test requires
  agreement. Corpus: the 1,030 catalog examples, the existing fixtures, the
  owner's ~4,500 note formulas (kept local, never committed), and generated
  cases (random valid formulas built from the catalog, plus single-edit
  mutations of them). Target: **at least 99.5% agreement**, with every remaining
  difference listed and explained.
- **Prefix completability.** For every valid formula in the corpus, every token
  prefix must be judged completable, and `prefix + closers()` must pass real
  KaTeX. Target: **100%** (the TypeScript check managed about 65%).
- **Ported behaviour tests.** The 135 TypeScript tests become golden cases where
  their behaviour is still intended.
- **Speed** (criterion benchmarks): under 10 µs per token fed to the grammar;
  under 1 ms for `complete` on a 200-character formula; under 5 ms at 4,000
  characters.

## Milestones

Day counts are focused working days.

### Minimal usable version (about 13–23 days)

Progress as of 2026-12-30: M0, M1 and M2 are done. M2 met its gates except the
mask speed: `feed` takes about 0.4 µs per token against a 10 µs target, but the
vocabulary mask takes 0.4–0.5 ms on its slowest states against 100 µs. That
only matters for model decoding, not for completion. Measurements, known
refusals and the one known exception to the prefix property are in
[the M2 design](rust-grammar-design.md), sections 10 and 13. M3 is done:
`check` agrees with KaTeX on 99.75% of the pooled committed corpus (99.77%
since M4 reads `\TextOrMath`) and on all 32,629 unique note formulas, with no
over-lenient row; results and the listed refusals are in
[the M3 design](rust-checker-design.md), sections 5.3 and 6.4. M4 is done: the
engine passes the 22 ported TypeScript tests and 106 ranking fixtures, and a
KaTeX oracle over 239,048 completion requests on every corpus cut found no
failure. Typing the corpus, p99 per keystroke was 0.39–0.53 ms up to 200
characters and 0.85–1.50 ms up to 4,000 over nine runs on 2026-12-28,
against budgets of 1 and 5 ms.
Results and what is still open are in [the M4 design](rust-engine-design.md),
sections 12 to 15. M5 is done (2026-12-29): the library targets KaTeX 0.19.1,
a host can refuse macro definitions, `tauri-plugin-katex` (now `tauri-plugin-katex-complete`) is built and
[the Lattice guide](lattice-integration.md) is written; results are in
[the M5 design](rust-tauri-design.md), section 10. Lattice's own work follows
its process. M6 is done (2026-12-29): the engine builds to WebAssembly, a typed
npm package wraps it (not published) and the playground runs on it in the
browser. CI passed on GitHub; a hand test of undo and IME in a browser was
pending then (undo was tried later, see below). Results and what is still open are in
[the M6 design](rust-wasm-design.md), section 16. M7 is done
(2026-12-30): CI passed and the owner tried the server in VS Code; results and
what is open are in [the M7 design](rust-lsp-design.md), section 21. M8 is done
(2026-12-30): CI passed; results and what is open are in
[the M8 design](rust-memory-design.md), section 18. M9 is built (2026-12-30):
the evaluation harness, the frozen set v1 of real formulas, the docs and the
release checks; CI passed at `50322e8`. Results are in
[the M9 design](rust-release-design.md), section 14.

Since then (2026-12-30 and 31) the open items of the designs were worked
through; each design records its own results. Commits after `7eef469` are not
pushed, so CI has not run on them. Undo after an accept was tried in a Chromium
browser ([M6 design](rust-wasm-design.md), section 16.1); undo in WebView2 and
input methods (IME) are still untried.

|     | Milestone                  | Days  | Done when                                                                                                                                                          |
| --- | -------------------------- | ----- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| M0  | Decisions and skeleton     | 0.5–1 | **Done.** ADR 0009 written (Rust library, D1–D7 decided); Cargo workspace builds; CI runs `cargo test`, `clippy`, `fmt`.                                           |
| M1  | Catalog v2                 | 1–2   | **Done.** Metadata JSON extracted from KaTeX's tables; `generated.rs` produced and checked; probe cross-check passes.                                              |
| M2  | Lexer and grammar state    | 4–7   | **Done.** Every correctness target above has a passing test; prefix completability is 100% on the catalog examples and fixtures; per-token benchmark meets target. |
| M3  | Checker and oracle harness | 3–5   | **Done.** `oracle/` generates expectations; differential test reaches at least 99.5% agreement on the committed corpus; error spans point at the right token.      |
| M4  | Completion engine          | 2–4   | **Done.** Prefix, `\begin{`, closer and script triggers work; core-before-extended and exact-match ranking; ported TypeScript tests pass; CLI prints JSON.         |
| M5  | Tauri plugin and Lattice   | 2–4   | **Done.** KaTeX 0.19.1; `tauri-plugin-katex-complete` has `complete`, `analyze` and `check`; Lattice guide written. Lattice suggestions are its own work.          |

### After that (about 7–12 days)

|     | Milestone                 | Days | Done when                                                                                                                                                                                                                                   |
| --- | ------------------------- | ---- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| M6  | WASM and npm package      | 1–2  | **Done** (2026-12-29); CI passed. Undo tried in Chromium on 2026-12-30; WebView2 undo and IME untried. `wasm-pack` build, private npm package, playground on it.                                                                            |
| M7  | Language server           | 2–3  | **Done** (2026-12-30); CI passed, VS Code tried by hand, Neovim by a headless smoke test. `katex-lsp`: completion and diagnostics in `.tex` and Markdown math.                                                                              |
| M8  | Memory                    | 1–2  | **Done** (2026-12-30); CI passed. Optional `katex-complete-memory` provider, its tests, an owner-only counts evaluation and a Lattice guide section. Showing candidates in Lattice is its own work.                                         |
| M9  | Evaluation, docs, release | 3–5  | **Done** (2026-12-30); CI passed at `50322e8`. Release-ready, nothing published: README and API docs, changelog, release checks and workflow. The evaluation set v1 is frozen: 730 prefix cases cut from 1,089 formulas, most of them real. |

## Lattice integration

- **Backend:** Lattice depends on `katex-complete` and wraps it in its own
  backend service and generated commands (decision K1 of
  [the M5 design](rust-tauri-design.md)). It does not use the plugin, which is
  for other Tauri apps. "Lattice shows suggestions while typing math" is done
  under Lattice's own process, from [the guide](lattice-integration.md). The
  invoke round trip was not measured (Assumed a few ms or less), so calling on
  each keystroke should be fine; the editor should still drop stale responses.
- **Editor:** Lattice edits a text block in CodeMirror 6 (Lattice commit
  `4e2b169`, checked 2026-12-30; a textarea when M5 was designed), so CodeMirror
  extensions there turn candidates into the dropdown, and later ghost text. See
  [the guide](lattice-integration.md), sections 2.3, 3 and 5.
- **Math regions:** Lattice decides where math starts and ends (`$…$`, `$$…$$`,
  fenced blocks) and sends only that region plus the mode. The library stays
  unaware of Markdown.
- **Later:** the same backend service hosts the transformer (candle or ONNX)
  and, with consent, uses the user's own notes as memory.
- **Fallback:** the WASM package (M6) can run inside the webview with no Rust
  backend, for web builds of Lattice.

## What happens to the TypeScript code

- It stayed as the reference until M4's ported tests passed. The engine
  packages are now marked legacy.
- The playground switches to the WASM build in M6.
- The Phase 2 data tooling (validation and ingestion) stays in TypeScript for now.
  Its acceptance rule can later call the Rust checker through the CLI or WASM, so
  training data and completion agree on what valid KaTeX is.

## Hooks for the transformer track

- `CandidateProvider`: the model becomes one more provider, ranked against the
  deterministic ones.
- `GrammarState::allowed_next()`: the decoder mask for grammar-constrained
  generation.
- `closers()`: lets a model stop mid-structure and still produce valid output.
- The catalog: the seed vocabulary for a KaTeX-aware tokenizer (one token per command).
- The M9 evaluation set and oracle harness: the benchmark the model must beat.

## Open questions for the owner

1. ~~The public crate and npm names (D7).~~ Decided 2026-12-30: the
   `katex-complete` family. The license is Apache-2.0.
2. ~~Which editor component Lattice uses~~: a textarea when this was answered
   (F18 of [the M5 design](rust-tauri-design.md)); CodeMirror 6 since (see
   "Lattice integration" above).
3. ~~Whether Lattice offers user-defined macros~~: no. It renders with fresh
   `macros: {}` and refuses definitions (F1, F2 and K4).
4. ~~Whether to start in this repository~~: yes, decided (D6).
