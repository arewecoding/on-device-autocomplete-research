# M5 design: KaTeX 0.19.1, host options, Tauri plugin and Lattice guide

Status: done, 2026-12-29, on branch `rust-engine`; results in
section 10. Builds on
[the plan](rust-engine-plan.md) and the [M2](rust-grammar-design.md),
[M3](rust-checker-design.md) and [M4](rust-engine-design.md) designs. It
merges three research reports (KaTeX diff, Lattice, Tauri plugin); where they
disagreed, the decisions say which won and why.

**Changes to the plan.** The plan's "Lattice integration" section had Lattice
use the plugin. This design changes that: Lattice calls `katex-complete` from
its own backend service and generated commands (K1). The plugin is still built,
for other Tauri apps. The plan's M5 row also says "Lattice shows suggestions
while typing math". That part moves to Lattice's own process and is not a task
here. Here, M5 is done when the library targets KaTeX 0.19.1, has the host
option Lattice needs, the plugin passes its gates and the integration guide is
written. Of the host options the plan's scope suggested, only one is needed
(K4).

Paths: `L:` is `C:\Users\ADMIN\Development\Lattice` (read-only for this work).
Source paths without a prefix are under `rust/crates/katex-complete/src/`.
"error" is `strict: "error"` (`Strictness::Error`); "default" is KaTeX's
default `"warn"` (`Strictness::Default`). Section 9 lists what was not
verified and where each item stands.

The packages were renamed after M5. Outside section 9, this file uses the old
names: the plugin `tauri-plugin-katex` is now `tauri-plugin-katex-complete`, its
commands are under `plugin:katex-complete|` and its permission is
`katex-complete:default`. The crate `katex-catalog` is now
`katex-complete-catalog`. Their folders, `rust/crates/tauri-plugin-katex` and
`rust/crates/katex-catalog`, kept their names.

## 1. Goals and non-goals

Goals:

1. Check and complete against the KaTeX version Lattice renders with, 0.19.1.
   Only one supported version at a time.
2. Add the one host option Lattice needs: refusing macro definitions.
3. Ship `tauri-plugin-katex` (Rust plugin plus guest JS) for any Tauri v2 app,
   without slowing the core crates' CI or raising their Rust 1.85 minimum.
4. Write a guide that a Lattice session can follow under Lattice's own process.

Non-goals: any edit in Lattice; display-mode completion in Lattice (its slice
6f); ghost text; publishing (the names, D7, were chosen later); a WASM or npm
build of the engine (M6); an example Tauri app in this repository.

## 2. Facts that drive the design

| #   | Fact                                                                                                                                                                                                                                                                                                                                       | Source                                                                                     |
| --- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------ |
| F1  | Lattice pins `katex` 0.19.1, and that version is installed. It renders with `strict: "ignore"`, `trust: false`, `throwOnError: false`, `maxSize: 20`, `maxExpand: 1000`, `displayMode: false` and fresh `macros: {}`. It shows "Formula too large" in place of HTML over 64 KiB; about 51 copies of `\sqrt{x}` (408 characters) pass that. | `L:\app\package.json`, `L:\app\src\lib\features\notes\markdown\math.ts`                    |
| F2  | Before KaTeX, Lattice shows TeX over 2,000 characters as code and refuses any match of `/\\(?:[gex]?def\|let\|futurelet\|global\|long\|(?:new\|renew\|provide)command)(?![A-Za-z])/`.                                                                                                                                                      | `math.ts`                                                                                  |
| F3  | In KaTeX 0.19.1 only `"error"` (or `true`) throws on a strict code; `"ignore"` and `"warn"` accept the same input. So Lattice is `Strictness::Default`.                                                                                                                                                                                    | `src/strict.ts`, `handleStrict`                                                            |
| F4  | `trust: false` and `maxSize` never make KaTeX throw: `\href`, `\url`, `\includegraphics` and `\htmlClass` render as red error text, and `\rule{100em}{1em}` renders. `maxExpand: 1000` is KaTeX's default and the grammar's `MAX_EXPAND`.                                                                                                  | Probe on 0.19.1 with Lattice's options; `grammar/state.rs:19`                              |
| F5  | The trust-gated commands are never offered: the profile policy blocks them. Completion also offers nothing for `\newc`, `\gde`, `\hre`, `\url`, `\incl`.                                                                                                                                                                                   | `katex-catalog.json` ("trust-dependent; blocked by the profile policy"); CLI probes        |
| F6  | `check` calls `\def\a{x*200}\def\b{\a*200}\b` valid. Lattice refuses it (F2).                                                                                                                                                                                                                                                              | CLI probe                                                                                  |
| F7  | 0.17.0 and 0.19.1 differ as section 4.1 lists. 0.19.1 and 0.19.4 differ in `src/` only in `MacroExpander.ts`, `buildMathML.ts` and `domTree.ts`.                                                                                                                                                                                           | `diff -rq` of the three `src/` trees; probes on all three                                  |
| F8  | The new `symbolNotInFont` refusals happen under "error" only and carry no position.                                                                                                                                                                                                                                                        | Probes: `\imageof`, `\char12`, `\textit{<}` refused under "error", accepted under "ignore" |
| F9  | Library request types default to `encoding: Utf8` and ignore unknown JSON fields. D3 wants UTF-16 for Tauri.                                                                                                                                                                                                                               | `position.rs` (`#[default] Utf8`), `engine/types.rs` (`serde(default)`)                    |
| F10 | `Analysis` has no serde derive; the CLI assembles `analyze` JSON by hand.                                                                                                                                                                                                                                                                  | `grammar/analyze.rs:15`, `katex-complete-cli/src/main.rs:114-130`                          |
| F11 | tauri 2.13.0 and 2.13.1, tauri-plugin 2.8.0 and 2.8.1 declare `rust-version = "1.92"`. Lattice locks tauri 2.13.0, tauri-plugin 2.8.0, specta `=2.0.0-rc.29`, tauri-specta `=2.0.0-rc.30`, Rust 1.95, edition 2021.                                                                                                                        | Registry manifests; `L:\app\Cargo.toml`, `L:\app\Cargo.lock`                               |
| F12 | In a workspace with `rust-version = "1.85"`, a member asking for `tauri = "2.11"` resolves tauri 2.11.6; with 1.92 it resolves 2.13.1.                                                                                                                                                                                                     | `cargo generate-lockfile` in a scratch workspace                                           |
| F13 | A plugin spike (tauri 2.13 without default features, `test` feature in dev) builds and passes IPC tests on Windows: UTF-16 positions, camelCase keys, `deny_unknown_fields` rejection, and rejection without a permission. Clean build 111 s, 0.99 GB.                                                                                     | Scratch spike against the real `katex-complete`                                            |
| F14 | `tauri-plugin`'s build requires `links` equal to the name, without `_`. `build.rs` writes `permissions/autogenerated/**` and `permissions/schemas/schema.json`; `default.toml` is hand-written.                                                                                                                                            | `tauri-plugin-2.8.0/src/build/mod.rs:152-162`; spike output                                |
| F15 | `tauri::test` (`mock_builder`, `mock_context`, `get_ipc_response`) is marked unstable. A test must grant commands with the `#[doc(hidden)]` `__allow_command`. On Windows the invoke URL must be `http://tauri.localhost`.                                                                                                                 | `tauri-2.13.0/src/test/mod.rs:9`, `src/ipc/authority.rs:137`; spike                        |
| F16 | Plain sync commands run on the main thread; `#[tauri::command(async)]` does not.                                                                                                                                                                                                                                                           | `tauri-macros-2.8.0/src/lib.rs:46-52`                                                      |
| F17 | Lattice's backend crate cannot import Tauri. Its frontend calls commands only through the `tauri-specta` bindings, and every crossing type derives `specta::Type`.                                                                                                                                                                         | `L:\app\backend\src\lib.rs:1-5`; `L:\agent_docs\ipc-contract.md`, `frontend-rules.md`      |
| F18 | Lattice edits text in one always-mounted textarea per block that code never writes. `mathAtCaret(source, caret)` gives `{from, to, tex}` in UTF-16 units, `from` at the opening `$`, or null (block over 2,500, TeX over 2,000, caret not inside).                                                                                         | `L:\app\src\lib\features\notes\blocks\text\TextBlock.svelte`, `markdown\math-at-caret.ts`  |
| F19 | Lattice has no git remote. This repository's `origin/main` has no `rust/` files and `rust-engine` was not pushed (it was later).                                                                                                                                                                                                           | `git remote`, `git ls-tree origin/main`                                                    |
| F20 | `rust/crates/tauri-plugin-katex/target/` and `dist-js/` would not be git-ignored today (only `rust/target` is).                                                                                                                                                                                                                            | `git check-ignore`                                                                         |
| F21 | Release `complete` took 0.15 ms at about 20 characters and 0.9 ms at about 2,000; debug 1.2 ms and 8 ms. `Engine::new` took under 0.5 ms.                                                                                                                                                                                                  | Report R2, one run each, not re-run                                                        |

## 3. Decisions

| #   | Decision                                                                                                                                                          | Rejected, and why                                                                                                                                                                                                                                                                                                           |
| --- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| K1  | Lattice depends on `katex-complete` and wraps it in its own backend service and specta command.                                                                   | **Plugin plus guest JS** as an exception to Lattice's IPC contract: a second owner of command names, outside the backend (F17). **Plugin with a specta feature**: ties the plugin to Lattice's exact rc pins, and the core would move in lockstep with Lattice.                                                             |
| K2  | Target KaTeX **0.19.1** only.                                                                                                                                     | **0.19.4**: report R1 found every regenerated check label identical to 0.19.1, but Lattice renders with 0.19.1, and the oracle should run the code users see. A later move is a bump and a regeneration. **0.17 and 0.19 together**: two sets of tables, no consumer.                                                       |
| K3  | Under "error", model the font-dependent `symbolNotInFont` refusals from generated tables. Where a case cannot be modelled, refuse it (over-strict, listed).       | **Allow-list the over-lenient rows**: the differential gate allows none. **Drop `Strictness::Error`**: the oracle, CLI and other hosts use it.                                                                                                                                                                              |
| K4  | Host options: only `Definitions::{Allow, Refuse}`.                                                                                                                | **`maxExpand`**: Lattice uses 1000, the grammar's constant. **`maxSize`, `trust`**: never change validity (F4), and completion already hides trust-gated commands (F5). **A length cap**: the host measures and caps already (F2, F18). **An output cap**: it limits KaTeX's HTML, which the library does not produce (F1). |
| K5  | `Refuse` acts on definition commands wherever the grammar reads a command (`grammar/defs.rs` names).                                                              | **Copy Lattice's regex into the library**: it is Lattice's render policy and also matches inside comments, `\verb` and raw arguments, where KaTeX reads no command. The differences are listed (section 5).                                                                                                                 |
| K6  | The plugin is its own Cargo workspace, excluded from `rust/Cargo.toml`.                                                                                           | **A member**: the MSRV job (`cargo test --workspace` on 1.85) would compile tauri, which needs 1.92; the resolver holds tauri at 2.11.6 (F12); the verify job would need Linux system libraries.                                                                                                                            |
| K7  | Plugin: `rust-version = "1.92"`, `tauri = "2.13"` without default features, `tauri-plugin = "2.8"`.                                                               | **Keep 1.85**: impossible with tauri 2.13 (F11). **tauri 3**: alpha only.                                                                                                                                                                                                                                                   |
| K8  | Plugin-owned request DTOs (UTF-16 default, unknown fields refused); library response types directly; a new library `AnalysisReport` shared by the CLI and plugin. | **Library request types over IPC**: wrong default and silent unknown fields (F9). **A plugin-only analyze DTO**: drifts from the CLI's JSON.                                                                                                                                                                                |
| K9  | Commands are `#[tauri::command(async)]`; logic lives in plain functions over `&Engine`.                                                                           | **Sync commands**: run on the main thread (F16).                                                                                                                                                                                                                                                                            |
| K10 | Managed state is a plugin newtype holding the `Engine`; config is fixed at build time; bad host macros fail app startup.                                          | **Manage `Engine` directly**: collides with an app that manages its own `Engine`.                                                                                                                                                                                                                                           |
| K11 | Guest JS: hand-written TypeScript built with `tsc`, `private`; golden JSON files checked by Rust, and a generated TypeScript copy of them checked by `tsc`.       | **specta-generated types**: rc pins. **Importing the JSON into TypeScript**: strings widen to `string`, so enum fields fail to type-check, and extra fields pass. **rollup, as official plugins do**: extra dependencies for no gain while private.                                                                         |
| K12 | Plugin CI is its own workflow; the core workflow ignores plugin-only changes.                                                                                     | **A job in `katex-rust.yml`**: about two minutes of build plus `apt-get` on every core change.                                                                                                                                                                                                                              |

## 4. KaTeX upgrade plan (0.17.0 to 0.19.1)

### 4.1 Changes that affect acceptance

From report R1, which diffed `src/`; the probes marked "probed" were re-run for
this design on 0.17.0, 0.19.1 and 0.19.4.

| #   | Change (file)                                                                                       | Effect, 0.17 to 0.19.1                                                                                                                                                                                                                                                                                                                                                                                                                                                       |
| --- | --------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1   | Strict code `symbolNotInFont` (`buildCommon.ts`, `strict.ts`)                                       | Under "error" only, no position: `\imageof`, `\origof`, `\char<n>` for many code points (about 23,000 sampled). In italic text (`\textit`, `\emph`): literal `< > \| £ © ® · ⋮` and `\S \P \dag \ddag \textbardbl \$ \textdollar \pounds \textbackslash \{ \} \copyright \textcircled`. In bold text: `\S \P \vdots`. `©`, `®` and `\textcircled` fail on the glyph `◯`, `·` on `⋅`. Literal `¶ § † ‡ ∥` were already refused on 0.17.0. Probed (the italic and bold cases). |
| 2   | One-item group unwrapped for `\big` sizes (`functions/delimsizing.ts`)                              | `\big{(}`, `\bigl{[}` now accepted; `\big{ab}`, `\big{}`, `\big{{(}}` still refused; `\left{(}` unchanged. Probed.                                                                                                                                                                                                                                                                                                                                                           |
| 3   | `alignat`, `alignat*`, `alignedat` column count is digits, at least 1 (`environments/array.ts`)     | `{0}`, `{}`, `{1.5}` now refused; `{a}`, `{-1}`, `{{1}}` now positioned errors. Probed (`{}`, `{0}`).                                                                                                                                                                                                                                                                                                                                                                        |
| 4   | `%` literal in `raw` arguments (`Parser.ts`)                                                        | `\htmlClass{a%b}{x}` (default) and `\includegraphics[width=1em%]{a.png}` accepted. Probed (first).                                                                                                                                                                                                                                                                                                                                                                           |
| 5   | `{,}` escapes a comma in `\htmlData` (`functions/html.ts`)                                          | `\htmlData{a=1{,}2}{x}` accepted under default. Probed.                                                                                                                                                                                                                                                                                                                                                                                                                      |
| 6   | New `\reflectbox` (1 `hbox` argument) and `\mathreflectbox` (math only) (`functions/reflectbox.ts`) | `\reflectbox{a}` accepted. Probed.                                                                                                                                                                                                                                                                                                                                                                                                                                           |
| 7   | New `\mapsfrom` and `↤`, math only (`macros.ts`)                                                    | `\mapsfrom` accepted; `\text{↤}` refused under default (was accepted). Probed.                                                                                                                                                                                                                                                                                                                                                                                               |
| 8   | The new names exist                                                                                 | `\newcommand\mapsfrom{}` refused; `\renewcommand` of them accepted. Probed (first).                                                                                                                                                                                                                                                                                                                                                                                          |
| 9   | `\char` upper bound inclusive (`functions/char.ts`)                                                 | `\char"10FFFF` accepted under default. Probed.                                                                                                                                                                                                                                                                                                                                                                                                                               |
| 10  | Non-character environment names are a ParseError (`functions/environment.ts`)                       | `\begin{matrix }` refused in both, now with a position instead of a JavaScript `Error`. Probed.                                                                                                                                                                                                                                                                                                                                                                              |
| 11  | `\@char` with a non-number is a ParseError (`functions/char.ts`)                                    | `\@char{a}`, `\@char{1a}`, `\@char{{1}}` refused in both, now with a position instead of a JavaScript `Error`. Probed.                                                                                                                                                                                                                                                                                                                                                       |

The other changed files (`Lexer.ts`, `Namespace.ts`, `Settings.ts`, the strict
refactor in `accent.ts`, `cr.ts`, `enclose.ts`, `kern.ts`, and rendering files)
change no acceptance. R1 also reports error positions that moved (`\big{x}`
from 4 to 5). Because of change 1, the catalog loses its strict-safe examples
for `\char`, `\imageof` and `\origof`.

### 4.2 Pin sites

All under `projects/katex_autocomplete/`:

- `katex` pinned exactly at 0.17.0 in `packages/katex-language-profile/package.json`,
  `packages/katex-completion-core/package.json`, `apps/katex-playground/package.json`
  and `package-lock.json`.
- Hand-edited constants: `katexVersion` in
  `packages/katex-language-profile/data/profile-source.json`, and
  `KATEX_VERSION` in `rust/crates/katex-catalog/src/lib.rs:31` (a test checks
  it against the generated files). The same file's doc comment at line 935
  names 0.17.0 above hard-coded copy counts (the counts were re-probed by the
  review on 0.19.1 and are unchanged).
- Generated: `katex-catalog.json`, `katex-grammar.json`, `generated-profile.ts`
  (language profile), `rust/crates/katex-catalog/src/generated.rs`,
  `rust/fixtures/corpus.jsonl`, `rust/fixtures/check/*.jsonl` except
  `spans.jsonl` and `allow.jsonl`, which are reviewed by hand.
- Hand-labelled, to review: `rust/fixtures/grammar/*.jsonl`,
  `rust/fixtures/complete/{oracle-allow,ranking}.jsonl`, `rust/fixtures/nested.txt`.
- Version-specific script logic: `rust/oracle/label.mjs` (the message class
  table lacks `symbolNotInFont`; `URL_COMMANDS` lacks the new `raw` commands),
  `scripts/extract-katex-grammar.mjs` (`MACRO_PROBES`, line 248),
  `scripts/extract-katex-catalog.mjs` (examples; maybe a category for
  `reflectbox`, Assumed).
- Text: `THIRD_PARTY_NOTICES.md:7`, `docs/adr/0002-versioned-katex-profile.md:26`,
  `docs/phases/phase-1-language-profile.md:12`, the headers of the three
  `rust-*-design.md` files, `rust-engine-design.md:1074` ("0.17 has no
  `\par`": 0.19.1 has none either, so only reword), and test comments in
  `engine/validate.rs`, `tests/targets.rs` and `tests/text_or_math.rs`.

CI needs no version edit.

### 4.3 Regeneration (project root)

1. `npm install katex@0.19.1 --save-exact` in each of the three workspaces.
2. Edit `katexVersion`; bump `KATEX_VERSION`.
3. `npm run profile:catalog`. Per R1 it exits 0 but drops `\char`, `\imageof`
   and `\origof` and adds `\mapsfrom`, `\reflectbox`, `\mathreflectbox`. Give
   `\char` an example that renders under "error" (`\char"41`). Let
   `\imageof` and `\origof` lose completion: they have no glyph in KaTeX's
   fonts. The grammar still knows them.
4. `npm run profile:generate`.
5. `npm run grammar:extract`. Per R1 it fails today on `\char` until
   `MACRO_PROBES` has a strict-safe call.
6. `npm run grammar:rust`.
7. Fix `label.mjs`, then `npm run oracle:corpus` and `npm run oracle:expectations`.
8. Run the gates of 4.5.

### 4.4 Grammar work

Under `grammar/` (report R1, file names checked):

- `literal/preamble.rs` (`Kind::Alignat`): a count of at least one digit and
  at least 1, so the closer is `{1}`; `literal/envname.rs`: positions of change 10.
- `leftright.rs` and `args.rs`: a one-item braced delimiter after a `\big`
  size command only. `literal/verbatim.rs`, `../lexer.rs`
  (`percent_is_literal`) and `args.rs`: literal `%` in raw arguments, and
  `{,}` in `HtmlData`.
- Under "error" only (K3): a generated table of the glyphs each KaTeX font
  lacks, from `fontMetricsData` through the existing esbuild bundling in
  `extract-katex-grammar.mjs`, carried by `generated.rs`. It is keyed by the
  glyph KaTeX emits and the font it falls back to, not by the input character
  (`\textit{\copyright}` fails on `◯`; `\textsf{\textit{<}}` fails in
  Main-Italic). `types.rs` already tracks family, weight and shape; `check.rs`
  refuses what the font in effect lacks; `literal/number.rs` refuses a `\char`
  code point the font lacks, and its closer must be a code point that renders,
  not `0`.
- New names `\mapsfrom`, `\reflectbox`, `\mathreflectbox` and `↤` come from the
  regenerated tables; fixtures confirm their modes.

### 4.5 Gates

All must pass before M5's upgrade is done, as in CI (`katex-rust.yml`; gate 6
runs in `katex-engine-phase0.yml`, the plugin gates of section 6.6 in
`katex-tauri-plugin.yml`):

1. `npm run profile:check`, `npm run oracle:check`, `npm run oracle:expectations -- --check`.
2. `npm run prefix:check`, `npm run walk:check`, `npm run oracle:completions`
   (full), `npm run oracle:notes:selftest`.
3. `cargo fmt --all --check`; clippy with `-D warnings` on the workspace, with
   all features, and on the library alone; `cargo test --workspace`; the
   library's doc tests without `serde`; `cargo doc --workspace --no-deps`;
   `cargo bench --no-run`.
4. Release: `differential` (at least 99.5% pooled, zero over-lenient rows,
   every disagreement listed, token-span floors met), the mask test,
   `many_mutated_rows`, and `engine_latency` (printed; p99 under 1 ms at 200
   characters and 5 ms at 4,000 on the laptop).
5. Rust 1.85: `cargo build --workspace --lib --locked` and
   `cargo test --workspace --locked`.
6. TypeScript: `npm run typecheck`, `npm test`, `npm run build`,
   `npm run playground:check`. The legacy engine's tests also run on KaTeX; an
   expectation changed by the upgrade is updated with its reason.
7. New fixtures for each row of 4.1, in both settings, including the italic and
   bold `symbolNotInFont` command forms, which the corpus barely covers.
8. **The notes run, counts only.**
   `KATEX_NOTES_DIR=<folder> npm run -s oracle:notes` must still show at
   least 99.5% agreement over distinct formulas with no over-lenient row, in
   both settings. Only the owner runs it. No agent is given the folder, runs
   the script on it or opens a file in it. The owner passes on the output,
   which holds counts and closed ids only, and `KATEX_NOTES_REPORT` stays
   unset. An agent reproduces a miss with a made-up formula.

The gates do not catch over-refusal of newly accepted input (`\big{(}`), which
only fixtures and mutation rows see; that is why gate 7 exists.

## 5. Host option

```rust
/// Whether the formula may define macros.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(Serialize, Deserialize), serde(rename_all = "camelCase"))]
#[non_exhaustive]
pub enum Definitions {
    #[default]
    Allow,   // as KaTeX
    Refuse,  // for a host that refuses them with a pattern before KaTeX
}

// EngineConfig gains `definitions` and `with_definitions`.
// Grammar::with_options(mode, &GrammarOptions { strictness, definitions, macros });
// Grammar::new(mode, strictness, macros) stays and delegates.
// CheckOptions gains `definitions` too.
// ErrorKind gains DefinitionRefused.
```

Under `Refuse`, the grammar rejects `\def`, `\gdef`, `\edef`, `\xdef`, `\let`,
`\futurelet`, `\global`, `\long`, `\newcommand`, `\renewcommand` and
`\providecommand` (the `grammar/defs.rs` names but `\message`, `\errmessage`
and `\show`) as a terminal. That includes a host macro that expands to one.
`check` reports `DefinitionRefused` on the control word; completion already
offers none of them (F5), and the validator treats such a formula as broken
from that point.

The setting must reach every grammar. `Engine::grammar_for` rebuilds one with
`Grammar::new` when a request carries macros, which would fall back to `Allow`;
it passes the config's `definitions` instead. The public `check()` builds its
own grammar, so `CheckOptions` gets the field too. It is not marked
`#[non_exhaustive]`: callers build it with `..CheckOptions::default()`, which
the attribute forbids outside the crate. (Changed before 0.1.0: it is now
`#[non_exhaustive]` and has `with_*` methods; see
[the release design](rust-release-design.md), section 16.)

Lattice's regex and `Refuse` are not the same. Lattice also refuses these,
which the library accepts:

- the names inside a comment, `\verb`, or a raw or URL argument;
- `a\\def`, `a\\let x`, `a\\long b`: the regex matches the second backslash,
  but KaTeX reads `\\` followed by letters;
- a definition in the argument `\TextOrMath` discards, as in
  `\TextOrMath{\def}{a}`.

Both refuse `\text{\def}`. A further difference is the output cap (F1): it is
host policy the library cannot model, so `check` calls valid some formulas that
Lattice will not show. `tests/definitions.rs` holds the pattern as
`HOST_DEFINITION_PATTERN`, matched by a few lines of test code (no new
dependency). It runs pattern and grammar over the committed corpus and requires
agreement apart from the listed cases, and has a made-up row for each case,
since the corpus has no double-backslash one. The source of the pattern is
noted in the integration guide, not in the core crate. The CLI gains
`--refuse-definitions`.

`AnalysisReport { diagnostics, partial, mode, open, closers }` (serde, camelCase)
is built by `Analysis::report()`. The CLI prints it after `schemaVersion`, with
unchanged output; the plugin returns it.

Not options, by design: the input length cap (the host's; Lattice caps at 2,000
UTF-16 units), `maxExpand`, `maxSize`, `trust` (K4).

## 6. Plugin crate

### 6.1 Layout and manifest

```text
rust/Cargo.toml                          exclude = ["crates/tauri-plugin-katex"]
rust/crates/tauri-plugin-katex/
  Cargo.toml   Cargo.lock (committed)   .gitignore (/target, /dist-js)
  build.rs                               COMMANDS = ["complete", "analyze", "check"]
  permissions/default.toml               hand-written
  permissions/autogenerated/**, permissions/schemas/schema.json   from build.rs, committed
  src/lib.rs        init, Builder
  src/commands.rs   the three commands and their plain functions
  src/error.rs      Error and its Serialize
  tests/ipc.rs      mock-runtime tests
  tests/golden/{complete,analyze,check,error}.json
  tests/golden/golden.ts                 generated from the JSON, committed
  tests/golden/wasm-types.ts             the WASM package's types must equal these
  guest-js/index.ts
  package.json  package-lock.json  README.md
  tsconfig.json  tsconfig.golden.json
```

`Cargo.toml` has its own `[workspace]`, so it repeats the package fields and
lints it cannot inherit: `version = "0.0.0"`, `edition = "2024"`,
`rust-version = "1.92"`, `license = "Apache-2.0"`, `publish = false`,
`links = "tauri-plugin-katex"`, `unsafe_code = "forbid"`,
`missing_docs = "warn"`, clippy `all` and `pedantic` as warnings. Dependencies:
`katex-complete = { path = "../katex-complete", features = ["serde"] }`,
`serde`, `tauri = { version = "2.13", default-features = false }`;
build: `tauri-plugin = { version = "2.8", features = ["build"] }`; dev:
`tauri = { version = "2.13", default-features = false, features = ["test"] }`
and `serde_json`. The dev entry needs `default-features = false` too, or Cargo
turns the defaults (`wry`, `common-controls-v6`) back on for tests. Add
`[profile.dev.package."*"] debug = false`. The `2.13` floor matches Lattice's
lock. No mobile paths: the commands are pure Rust (mobile not built, Assumed).

### 6.2 Permissions, state and builder

- `default.toml`: `[default]` with `allow-complete`, `allow-analyze` and
  `allow-check`. The commands do no I/O, so the default allows all three. An
  app adds `"katex:default"` to a capability.
- State: `struct Katex(Engine)`, managed in `setup`. `Engine` is
  `Send + Sync`, so no lock.
- API: `init()` is `Builder::new().build()`. `Builder` has `strictness`,
  `definitions`, `macros` and `provider`, then
  `build<R: Runtime>() -> TauriPlugin<R>`. The engine is made in `setup`; a
  `MacroError` fails startup with its message. Mode, encoding and per-request
  macros are request fields. Per-request macros compile a grammar on each call
  (`grammar_for`); the README tells apps to set macros in the builder.

### 6.3 Commands and types

Each command takes one `request` argument, camelCase. The request DTOs are in
`katex_complete::host` (feature `host`), shared with the WASM build. They were in
the plugin's `src/models.rs` until M6 ([M6 design](rust-wasm-design.md),
section 4), which also made `maxCandidates` a `u32`.

| Command    | Request DTO                                                                                                                                 | Response                             |
| ---------- | ------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------ |
| `complete` | `source`, `selection: Span`, `encoding = utf16`, `mode = inline`, `trigger = automatic`, `maxCandidates = 5` (clamped to 50), `macros = []` | library `CompletionResponse`         |
| `analyze`  | `source`, `cursor: u32`, `encoding = utf16`, `mode`, `macros`                                                                               | library `AnalysisReport` (section 5) |
| `check`    | `source`, `encoding = utf16`, `mode`, `macros`                                                                                              | library `CheckResult`                |

DTOs use `#[serde(deny_unknown_fields)]` and convert through the library's
`new` and `with_*` builders. They reuse the library's `Span`, `MathMode`,
`PositionEncoding`, `TriggerKind` and `Macro`. No `schemaVersion`: the
plugin's version is the contract.

Errors: `Error::Macro(MacroError)`, serialized by hand as
`{ "code": "invalidMacro", "message": "..." }`. Tauri itself rejects bad
arguments with a plain string (F13), so the guest's rejection type is
`KatexError | string`.

### 6.4 Guest JS

`guest-js/index.ts` exports the request, response and error types, written by
hand, and `complete`, `analyze` and `check`, each
`invoke<T>("plugin:katex|<name>", { request })`. `tsc` builds ESM and `.d.ts`
into `dist-js`, with `rootDir: guest-js`. Dependency `@tauri-apps/api ^2`. The
package is `private`, named after D7.

Drift check: `tests/golden/golden.ts` holds each golden JSON text as an object
literal, `export const check = {...} satisfies CheckResult;`. A Rust test
builds the file from the JSON and fails if the committed copy differs.
`tsc -p tsconfig.golden.json` (`noEmit`) then type-checks it: a literal gets
excess-property and string-union checks, which an imported JSON file does not.
Only values the golden files contain are checked, so an enum variant that no
golden file holds can still drift.

### 6.5 Tests

- Unit tests in `commands.rs` over `&Engine`: defaults (UTF-16 when `encoding`
  is absent), clamping, conversion, error mapping.
- `tests/ipc.rs` with `mock_builder`, `mock_context(noop_assets())` and
  `get_ipc_response`, invoke URL `http://tauri.localhost` on Windows and
  Android and `tauri://localhost` elsewhere
  (`tauri-2.13.0/src/test/mod.rs:221-225`), commands granted through `__allow_command` (F15): each command answers; a non-ASCII source
  gives UTF-16 ranges; an unknown field is refused; a command without a grant
  is refused; a bad macro gives `{code, message}`; each response equals its
  golden file.
- Once, by hand: a throwaway app outside this repository with
  `"katex:default"` calls the three commands. The README records the date.
  `tests/ipc.rs` cannot prove that the permission set grants access;
  `tests/acl.rs`, added after the rename, checks that over the mock IPC
  (section 9).
- No example app in the plugin's workspace: with default tauri features it
  would turn on `common-controls-v6`, which R3 found breaks the test binary on
  Windows (`STATUS_ENTRYPOINT_NOT_FOUND`; not re-run here).

### 6.6 CI

New `.github/workflows/katex-tauri-plugin.yml`, triggered by changes to the
plugin, `rust/crates/katex-complete/**`, `rust/crates/katex-catalog/**`,
`rust/Cargo.toml` (the library's inherited fields and dependencies),
`rust/clippy.toml` (clippy finds it from the plugin's folder) and itself. `katex-rust.yml` adds
`!projects/katex_autocomplete/rust/crates/tauri-plugin-katex/**` to both
`paths` lists. Its `verify` and `msrv` jobs need no other change.

- `linux` (ubuntu-latest, working directory the plugin): `sudo apt-get update`
  and `sudo apt-get install -y libwebkit2gtk-4.1-dev` (tauri-runtime needs
  webkit2gtk and gtk on Linux even without default features); stable with
  rustfmt and clippy; rust-cache on this directory; `cargo fmt --check`;
  `cargo clippy --all-targets --locked -- -D warnings`; `cargo test --locked`;
  `cargo doc --no-deps`; a step that fails if
  `cargo tree --locked -e features -i tauri` mentions `common-controls-v6`;
  a step that fails if `git status --porcelain -- permissions` shows a change
  or a new file; then `npm ci`, `npm run build`,
  `npx tsc -p tsconfig.golden.json`.
- `windows` (windows-latest): `cargo test --locked`.
- `msrv` (windows-latest, so it needs no system libraries): Rust 1.92,
  `cargo check --locked`.

## 7. Lattice integration guide

This is the shape the Lattice session should start from. It changes nothing in
Lattice by itself.

### 7.1 Shape

- **Backend** `L:\app\backend\src\math_completion\`: a service that owns one
  `Engine`, built with `EngineConfig::default().with_definitions(Definitions::Refuse)`
  (strictness stays `Default`, as F3). DTOs derive serde and `specta::Type`;
  the library types do not. Offsets are `u32`. `max_candidates` is a backend
  constant. A source over 2,000 UTF-16 units gets an empty answer, not an
  error. No I/O, so no trait. Never log the TeX.
- **Shell** `L:\app\src-tauri\src\commands\math.rs`: an async `complete_math`
  of a few lines, registered in the specta builder (`bindings.rs`) and managed
  in `lib.rs` setup. With no host macros the library cannot fail, so no new
  `ErrorCode` is needed.
- **Frontend**: a `MathCompletion.svelte` with its `.svelte.ts` state, next to
  `MathPreview`, mounted in `TextBlock.svelte`, calling the generated binding.
- A Lattice test should assert `katex_complete::KATEX_VERSION` equals the
  `katex` version in `app/package.json`, so the two never drift.

Only `complete` is needed now. `check` waits until Lattice shows diagnostics.

### 7.2 Positions

All UTF-16, `encoding: Utf16`, `mode: Inline`. From `mathAtCaret`'s
`{from, to, tex}`: request `source = tex`, cursor `caret - from - 1`. Shift
every returned range (`replace`, `edit.range`) by `from + 1`. Tab stops are
relative to `newText`. Anchor the list with `rangeRect` at `replace`.

### 7.3 Latency

At most about 1 ms per call in release up to 2,000 characters (F21; M4's p99
was 0.39 to 0.53 ms at 200 characters). Debug builds are about 8 times slower;
`opt-level = 3` for the packages `katex-complete` and `katex-complete-catalog`
(`[profile.dev.package.<name>]`) fixes that. The invoke round trip was not
measured (a few ms or less, Assumed). Calling on each keystroke is fine. Drop a
response if the value or caret changed since the request. Reuse the preview's
cached `mathAtCaret` answer rather than parsing again. Lattice's release
profile has `panic = "abort"`, so a library panic ends the app; the fuzz gates
guard this.

### 7.4 Editor rules

- Escape closes the list before the preview. Tab and Enter are taken only
  while the list is open; Enter only when `preselect` is true.
- The list and the preview must not overlap (for example list below the caret,
  preview above).
- Accepting writes into the textarea, which Lattice's code never writes today.
  `document.execCommand("insertText")` keeps native undo and fires `input`
  (Assumed for WebView2; needs a probe, and jsdom cannot test it). Slice 6c
  needs the same mechanism for Tab and lists.
- Place the caret on the first tab stop only in v1.
- After an edit, check that `mathAtCaret` still finds the formula.
- Known gaps from Lattice's `$` rule (`rules.ts`): a lone `\` before the
  closing `$` escapes it, so there is no formula until a letter follows; an
  unclosed `$\al` is no formula, and there is no `$` auto-pairing.
- Freeze during IME composition, as the preview does.

### 7.5 What Lattice must decide

1. The Linear issue, the slice or addendum, and the ADR the dependency needs
   (`rust-rules.md` section 7: purpose, why nothing existing, licence,
   maintenance). Phase 6 has no completion slice today.
2. Timing: after 6b merges (in progress on `feat/LAT-010-notes-markdown`), and
   preferably after 6c, which brings key handling and undo-safe edits. Display
   math goes with 6f.
3. How to depend on the crate:

   | Option                                                                                         | State                                        | Cost                                                                                                                |
   | ---------------------------------------------------------------------------------------------- | -------------------------------------------- | ------------------------------------------------------------------------------------------------------------------- |
   | Path `../../Machine Learning/Tokenizer/projects/katex_autocomplete/rust/crates/katex-complete` | works (built from an edition 2021 crate, R2) | breaks a fresh clone; follows whatever branch is checked out; no pin in `Cargo.lock`; cargo treats it as local code |
   | Git with `rev =`                                                                               | not possible yet (F19)                       | needs the owner to push `rust-engine`; network on first fetch; pinned in `Cargo.lock`. Best once pushed             |
   | Vendored copy                                                                                  | possible                                     | about 25,000 lines; a new top-level component with its own ADR; manual sync                                         |
   | crates.io                                                                                      | not possible (`publish = false`, D7)         | cleanest, later                                                                                                     |

4. How to insert text with undo (7.4), and whether to auto-pair `$`.
5. Whether to show `check` diagnostics. A formula with no diagnostics can
   still be refused by Lattice: its definition pattern is wider than `Refuse`
   (section 5), and HTML over 64 KiB shows as "Formula too large" (F1).

Licence: Apache-2.0 allows this (Lattice bans only GPL and AGPL). A
distributed binary must carry the Apache licence text, this project's `NOTICE`
and KaTeX's MIT notice (`THIRD_PARTY_NOTICES.md`).

## 8. Tasks

Tasks in a wave own disjoint files. Cargo runs from PowerShell, one build at a
time in `rust/target`; the plugin builds in its own `target` (about 1 GB; C:
had 22 GB free on 2026-12-28).

| Task | Files                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                 | Done when                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | Depends    |
| ---- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ---------- |
| T1   | the three workspace `package.json`, `package-lock.json`, `profile-source.json`, `scripts/extract-katex-{catalog,grammar}.mjs`, regenerated `katex-catalog.json`, `katex-grammar.json`, `generated-profile.ts`, `generated.rs`, `katex-catalog/src/lib.rs`, `rust/oracle/label.mjs`, regenerated `fixtures/corpus.jsonl` and `fixtures/check/*.jsonl`, `THIRD_PARTY_NOTICES.md`, ADR 0002, the rows of `fixtures/grammar/{arguments,closers,design-examples,environments}.jsonl` that change on 0.19.1 | 4.3 done; `profile:check`, `oracle:check`, `cargo test -p katex-catalog`, gate 6 pass. The flipped fixture rows are relabelled (a row that differs by setting is split by `strict`): `\char` rows with code 0 or a font-less code (`arguments` 2, `closers` 6, `design-examples` 1), `alignat` counts (`design-examples` 2, `environments` 1), `\big{(}` (`design-examples` 1). Catalog and label diffs are summarised in the commit. Rust tests on those rows and other gates may fail until T3 to T5 | -          |
| T2   | `grammar/{defs,types,mod,analyze,expr,state,checker}.rs`, `grammar/{recover,allowed,vocab}.rs` if `Refuse` needs them, `engine/{types,mod}.rs`, `lib.rs`, `katex-complete-cli/src/**` and its tests, new `tests/definitions.rs`                                                                                                                                                                                                                                                                       | section 5: unit tests; an engine with `Refuse` still refuses `\def` in a request with `macros`; `check()` honours the option; the pattern test with its made-up rows; CLI output unchanged; serde round trip; clippy pedantic                                                                                                                                                                                                                                                                          | -          |
| T3   | `grammar/literal/{preamble,envname}.rs`, `fixtures/grammar/environments.jsonl`                                                                                                                                                                                                                                                                                                                                                                                                                        | rows 3 and 10 agree with KaTeX in both settings, the relabelled `alignat` rows included; closer `{1}`; no alignat failure in `prefix:check` or `walk:check`                                                                                                                                                                                                                                                                                                                                            | T1         |
| T4   | `grammar/{leftright,args,closers,mod}.rs`, `grammar/{types,check}.rs` if the braced delimiter needs a state, `grammar/literal/verbatim.rs`, `lexer.rs`, `fixtures/grammar/arguments.jsonl`                                                                                                                                                                                                                                                                                                            | rows 2, 4 and 5 agree in both settings, the relabelled `\big{(}` row included; after `\big{` the closer renders (`}` alone does not); literal `%` is decided in `lex_mode` (`mod.rs`); no raw-`%` failure in `prefix:check` or `walk:check`                                                                                                                                                                                                                                                            | T1, T2     |
| T5   | `scripts/extract-katex-grammar.mjs`, `scripts/generate-rust-catalog.mjs`, regenerated `katex-grammar.json` and `generated.rs`, `katex-catalog/src/lib.rs`, `grammar/{types,check,closers}.rs`, `grammar/literal/number.rs`, `fixtures/grammar/{fonts,closers}.jsonl`                                                                                                                                                                                                                                  | row 1 under "error": a `\char` sweep and the italic and bold command forms agree with KaTeX; no over-lenient row; the `\char` closer renders in both settings; the relabelled `\char` rows pass                                                                                                                                                                                                                                                                                                        | T1, T2, T4 |
| T6   | `rust/crates/tauri-plugin-katex/**`, `rust/Cargo.toml`, `.github/workflows/katex-tauri-plugin.yml`, `.github/workflows/katex-rust.yml`                                                                                                                                                                                                                                                                                                                                                                | section 6 passes on Windows (fmt, clippy pedantic, tests, doc, guest-js build and the golden `tsc` check, no `common-controls-v6` in `cargo tree`); `cargo +1.85 test --workspace --locked` in `rust/` still passes; permissions stable on rebuild; the manual app check recorded                                                                                                                                                                                                                      | T2         |
| T7   | new `docs/lattice-integration.md`                                                                                                                                                                                                                                                                                                                                                                                                                                                                     | section 7 as a standalone guide, checked against Lattice's files without editing them, with the source of the definition pattern and the output cap                                                                                                                                                                                                                                                                                                                                                    | T2         |
| T8   | `fixtures/check/{spans,allow}.jsonl`, `fixtures/complete/{oracle-allow,ranking}.jsonl`, `fixtures/nested.txt`, new `fixtures/grammar/katex-0-19.jsonl` (rows 6 to 9 and 11), comments in `engine/validate.rs`, `tests/targets.rs`, `tests/text_or_math.rs`                                                                                                                                                                                                                                            | every gate of 4.5 passes, the owner's notes run included                                                                                                                                                                                                                                                                                                                                                                                                                                               | T3-T5      |
| T9   | this file, `docs/rust-engine-plan.md`, the headers of the three `rust-*-design.md` files and `rust-engine-design.md:1074`, `docs/phases/phase-1-language-profile.md`                                                                                                                                                                                                                                                                                                                                  | results recorded; the plan's M5 row, progress line and "Lattice integration" section match K1                                                                                                                                                                                                                                                                                                                                                                                                          | T6-T8      |

Waves: (1) T1, T2; (2) T3, T4, T6, T7; (3) T5; (4) T8; (5) T9. T5 runs after
T4 because both change `closers.rs` and may change `types.rs` and `check.rs`,
after T2 because of `types.rs`, and after T1 because both regenerate
`generated.rs`. In wave 2 only T4 may touch `closers.rs`; T3 changes the alignat
closer inside `preamble.rs`. T1 relabels fixtures so that T3 and T4 never edit
the same file.

M5 is done when T1 to T9 are done. Lattice's work follows its own process
afterwards (7.5).

## 9. Risks and what is not verified

The items below were "not verified" when this design was written. Each now says
where it stands on 2026-12-30.

- Report R1's regeneration results. **Verified** by running the regeneration
  (T1, 9edca13): the catalog went from 1,030 to 1,031 entries, `\imageof` and
  `\origof` lost completion and `\char` got the example `\char"41`. **Open:**
  the count of 23,000 sampled `\char` refusals was not repeated (the
  differential and the fonts fixtures cover the rule), and label identity
  between 0.19.1 and 0.19.4 was not repeated (0.19.4 is not targeted).
- R2's figures. **Verified:** a path dependency builds from an edition 2021
  crate ([the Lattice guide](lattice-integration.md), section 2.1), and latency
  was measured again (section 10.2 and the guide, section 4). **Open:** the
  18,200-row comparison of 0.17 and 0.19.1.
- The Tauri invoke round trip. **Open:** not measured (Assumed a few ms or
  less). It needs a throwaway app, which was not built because the disk was too
  full.
- That the default permission grants access. **Verified** by hand in a real
  app on 2026-12-28 under the old name, `"katex:default"` (Windows 11, tauri
  2.13.1, WebView2). Under the new name, `"katex-complete:default"`,
  `tests/acl.rs` in the plugin resolves the permission files with Tauri's own
  resolver and calls the commands over the mock IPC: it allows `complete`,
  `analyze` and `check` and nothing else. **Open:** no real app has been built
  or run since the rename (not done yet: disk space).
- R3's Windows failure with default tauri features (`common-controls-v6`).
  **Open:** not re-run. The plugin turns default features off and its CI fails
  if the feature appears.
- `recover.rs`, `allowed.rs` and `vocab.rs` under `Refuse`. **Verified** for
  `check` diagnostics and completion by `tests/definitions.rs`. **Open:** no
  test of the decoder mask (`allowed.rs`, `vocab.rs`) under `Refuse`.
- The plugin on Linux, on Rust 1.92 and on mobile. **Verified:** the plugin
  workflow has run and passed. It runs the tests on Linux with stable Rust, and
  on 1.92 only `cargo check`, on Windows. **Open:** the tests and
  dev-dependencies have not been built on 1.92, CI has not yet run
  `tests/acl.rs`, and mobile has not been built.
- Clippy pedantic on the plugin. **Verified** as part of T6 (not re-run for
  this section): the three `needless_pass_by_value` warnings on `State` have a
  local `allow` with a reason.
- `document.execCommand("insertText")` in WebView2 (undo, to try in
  the same throwaway app), and an overlay for later ghost text. **Open:** not
  tried yet.
- The TypeScript legacy tests and the playground on KaTeX 0.19.1. **Verified**
  on 2026-12-29: `npm test` passed 136 tests in 19 files and
  `npm run playground:check` reported 0 errors and 0 warnings in 342 files.
- CI. **Verified:** the M5 changes and the plugin workflow have run and passed.

Risks:

- T5 is the hardest task: KaTeX picks fonts through several code paths, and
  R1's sweep covered one level of font nesting. K3's fallback keeps it safe:
  refuse what is not modelled.
- `tauri::test` is unstable and `__allow_command` hidden; a tauri update can
  break the IPC tests. `Cargo.lock` pins tauri; fix the tests on update.
- The plugin's tauri floor (2.13) can run ahead of an app's lock; an app on an
  older 2.x cannot use it.
- Lattice refuses some formulas the library accepts (section 5: the pattern's
  extra matches and the 64 KiB output cap); `check` diagnostics would not show
  them.
- Lattice may move to a newer KaTeX; the library must follow in one change
  (7.1's version test catches it).
- Disk: C: is 96% full; the plugin adds about 1 GB of build output.

## 10. Results

M5 is done: T1 to T9 are committed (10.3 lists the commits up to T5; the T8
and T9 commits follow).

### 10.1 What was delivered

- KaTeX 0.19.1 everywhere, one version at a time.
- The host option `Definitions::{Allow, Refuse}`, `AnalysisReport` and the CLI
  flag `--refuse-definitions`.
- Under `strict: "error"`, the `symbolNotInFont` refusals from generated font
  tables (K3).
- `tauri-plugin-katex` (tauri 2.13.1, Rust 1.92) as its own workspace with its
  own CI workflow.
- [The Lattice integration guide](lattice-integration.md).

### 10.2 Gates

From the final run on the T8 tree, 2026-12-29 (every gate of 4.5 passed). Both
settings unless one is named.

- Release differential: 0 over-lenient rows in either setting. Pooled agreement
  99.73% (default) and 99.75% ("error"), against a floor of 99.5%. 151 listed
  disagreements, one per row and setting over all strata (77 default, 74
  "error"), from the 76 entries of `fixtures/check/allow.jsonl`; 0 unlisted.
- Token-span agreement, `mutants-corpus` / `mutants-composed`: 99.49 / 99.44%
  (default), 99.40 / 99.20% ("error"), against floors of 98.53 / 98.55%.
- `prefix:check`: 78,899 ("error") and 82,029 (default) prefixes, 0 failed.
- `walk:check`: 0 failed. `oracle:completions`: 239,272 requests, 0 failures.
- Grammar fixtures: 8 files, with the new `katex-0-19.jsonl` (69 rows) for rows
  6 to 9 and 11 of section 4.1.
- Validity per stratum (floor 99.5%, same in both settings): `corpus` 99.84%,
  `composed` 99.93%, `mutants-corpus` 99.76%, `mutants-composed` 99.90%.
  `composed-definitions` (no floor) is 86.50%; all its 27 disagreements are
  listed.
- End spans over both mutant strata (floor 99.08%): without scan 99.46%
  (default) and 99.45% ("error"); with scan 99.90% in both.
- `engine_latency` p99: 412 µs up to 200 characters (budget 1 ms) and 1.63 ms
  up to 4,000 (budget 5 ms). Runs during T8 ranged 0.38 to 0.47 ms and 1.4 to
  1.8 ms.
- The mask test passes. Rust 1.85: 473 tests pass. The plugin's tests pass.
- Also passed: gate 1 (`profile:check`; `oracle:check` with 1,619 ("error") and
  1,616 (default) fixtures in 8 files; `oracle:expectations -- --check`,
  18,753 rows), `oracle:notes:selftest`, gate 3 (fmt, the three clippy runs,
  `cargo test --workspace` with 473 passed and 6 ignored, doc tests,
  `cargo doc`, `cargo bench --no-run`), `many_mutated_rows`, gate 6
  (`typecheck`, `npm test` with 136 tests, `build`, `playground:check`), and
  the plugin's fmt, clippy, tests, doc, Rust 1.92 check and `permissions/`
  check.
- Gate 4.5.8, the owner's notes: 69,600 formulas (32,867 unique), run by the
  owner's session with counts only. Agreement is 100.00% in both settings, with
  0 over-strict and 0 over-lenient rows.

### 10.3 Commits

| Commit  | Task   | Subject                                                       |
| ------- | ------ | ------------------------------------------------------------- |
| 736cce9 | design | design M5, KaTeX 0.19.1, host option, Tauri plugin and guide  |
| 9edca13 | T1     | move to KaTeX 0.19.1 and regenerate the catalog               |
| d267a52 | -      | let the random walk name an environment from `\begin`         |
| 4874a91 | T2     | let a host refuse macro definitions                           |
| 940d4b8 | T6     | add a Tauri v2 plugin for KaTeX completion                    |
| 3b36336 | T7     | add a guide for wiring completion into Lattice                |
| 1965d37 | T3     | follow KaTeX 0.19.1 on alignat counts and reserved names      |
| 7c57871 | T4     | accept `\big{(}` and literal `%` in raw arguments             |
| 680d2d9 | T3, T4 | point errors in counts and braced delimiters where KaTeX does |
| 9bd61a1 | T5     | generate the glyphs KaTeX's fonts lack                        |
| e700921 | T5     | refuse glyphs KaTeX lacks under strict "error"                |

The task labels of the last five rows are inferred from the files each commit
touched. The T8 and T9 commits come after this list.

### 10.4 Known limits

Each was run with the release CLI and KaTeX 0.19.1 on 2026-12-29. All but the
prefix cases are formulas KaTeX renders and the library refuses, which is the
safe direction. This is not the full list:
[the M3 design](rust-checker-design.md), table 6.4, and
`rust/fixtures/check/allow.jsonl` hold more.

Under "error" only:

- Font rescue is not modelled (K3): a math or old-style font around a glyph the
  outer font lacks is refused, as in `\textit{$\mathrm{\S}$}`,
  `\mathbb{\char"AE}` and `\textit{$\operatorname{|}$}`.
- `\operatorname` refuses `{'}`, `{x'}` and `{|}` in italic text, a Greek letter
  with a combining mark (`α` then U+0301), scripted Greek
  (`\operatorname{\alpha^2}`, `\operatorname{\alpha'}`) and
  `\operatorname{\alpha\over b}`.

Under both settings:

- A number that a digit-delimited macro continues into a later parameter is
  refused: `\def\a#10#2{#1#2}\a\char2300`.
- Names that KaTeX's own macros use cannot be redefined
  (`\renewcommand\Delta{x}\Delta`; the list is `grammar/reserved.rs`, from M2).
  M5 added `\mapsfrom` and `\mathreflectbox`, which KaTeX's `↤` and `\mapsfrom`
  use. A host macro with a listed name is an error when the grammar is built
  (`MacroError`, so `Engine::new` fails, the CLI exits with 2 and an app using
  the plugin fails to start).
- A macro that reads arguments is refused as an unbraced argument
  (`\set\set{x}`).
- `\tmspace` refuses a command or a braced group in an argument
  (`\tmspace+{1mu}{\alpha}`), text left over after its size
  (`\tmspace{+}{1mu x}{}`), a macro parameter or a host macro's argument in
  one (`\def\x#1{\tmspace+{#1}{}}\x{1mu}`), and itself inside `\set`, `\Set`
  and `\Braket`.
- `\relax` and `\nonumber` are refused inside environment counts
  (`\begin{alignedat}{1\relax}`). Inside environment names they are accepted
  since 2026-12-30, as are `\@char` and redefining non-ASCII characters.
- `\futurelet` inside a braced `\big` delimiter is refused
  (`\big{\futurelet\s(}`). Other definitions there are accepted.
- `\let` and `\show` take the closing brace of a scanned argument only where
  nothing but the end of the input must follow (`\frac{x}{\show}` is accepted,
  `\mathrm{\text{\show}}` is refused).
- Older than M5: `\char` in math inside bold or italic text is refused, because
  it can name an AMS glyph that those fonts lack (`\textbf{$\char65$}`,
  `\textit{$\char65$}`). `\mathbf{\char65}` is accepted.

Prefix cases:

- A combining mark that re-lexes the last token can make a refused prefix
  extendable: `\char1114112` is refused and `\char1114112` then U+0301 is
  accepted under default; `\let e\)e` is refused and `\let e\)é` (`e` and
  U+0301) is accepted. The same after a macro's delimiter letter is Assumed
  (not reproduced here). For the `\let` case,
  [the M2 design](rust-grammar-design.md) ("Changes found during
  implementation") says long random walks meet it about once in a million steps.

Public API: `Terminal::Verb` and `Terminal::OpenVerb` gained a `drawable` field.
The crates are unpublished, so this is no semver concern yet.
