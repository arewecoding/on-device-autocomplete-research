# Integrating KaTeX completion into Lattice

Status: written 2026-12-28. Nothing in Lattice has been changed by this work.

This guide is for the session that wires the `katex-complete` library into
Lattice. It is meant to be enough together with Lattice's own documents. Follow
Lattice's process (Linear issue, plan, checks); this is a starting shape, not an
approved plan.

`L:` means `C:\Users\ADMIN\Development\Lattice`. Claims about Lattice refer to
commit `a90766c` (branch `feat/LAT-010-notes-markdown`). Lattice is under active
work: `TextBlock.svelte` already had uncommitted changes, so check line numbers
and behaviour again before you start.

"Verified" below means it was run. "**Assumed**" means it was not.

## 1. What the library does

`katex-complete` (package name; Rust name `katex_complete`) is a pure Rust
library. Given a formula and a caret, it returns completions that KaTeX's
grammar accepts at that point. It does no I/O, and its only dependencies are its
own `katex-catalog` and, behind the off-by-default `serde` feature, `serde`
(`rust/crates/katex-complete/Cargo.toml` in this repository). It targets one
KaTeX version, exported as `katex_complete::KATEX_VERSION`, now `"0.19.1"`.
Lattice pins exactly that version (`L:app/package.json`).

It needs three settings to match Lattice's renderer
(`L:app/src/lib/features/notes/markdown/math.ts`):

| Lattice renders with                                      | Library setting                                                            |
| --------------------------------------------------------- | -------------------------------------------------------------------------- |
| `strict: "ignore"` (line 32)                              | the default `Strictness::Default`; only `strict: "error"` rejects more     |
| a pattern that refuses macro definitions (lines 9-10, 26) | `EngineConfig::default().with_definitions(Definitions::Refuse)`            |
| `displayMode: false` (line 36), fresh `macros: {}` (38)   | request `mode` left at the default (inline), no config or request `macros` |

`trust: false`, `maxSize: 20` and `maxExpand: 1000` need no setting. The first
two do not make KaTeX throw, and 1000 is the limit the library assumes.
Commands that need trust (`\href`, `\url`, `\includegraphics`, `\htmlClass` and
so on) are never offered.

### 1.1 What it offers, and when

Verified with the CLI, under `Refuse`:

- With no word typed, an automatic request usually returns nothing (`x + `, `x`,
  `a `). After `x^` it offers `{}`.
- A lone `\` lists popular commands with `preselect: false`. `\al` lists
  `\alpha` first with `preselect: true`.
- `\begin{` lists environments. The inserted text holds the matching `\end`.
- Inside a comment or a URL it returns nothing.
- `\newc`, `\gde`, `\hre`, `\url` and `\incl` get nothing.
- `close` is a separate field: the candidate that closes the innermost open
  construct. In `\frac{a}{` the candidate list is empty and `close` is `}`. In
  `\left( x \ri` the same `\right)` is in both `close` and `candidates`, so
  remove the duplicate if you show both.

### 1.2 Trying it from this repository

From `rust/`, in PowerShell:

```powershell
cargo run -q -p katex-complete-cli -- complete --refuse-definitions --encoding utf16 '\fra'
cargo run -q -p katex-complete-cli -- check --refuse-definitions '\def\a{x} \a'
```

## 2. Shape

A backend service, a thin shell command and a frontend component. Only
completion is needed now; `check` can wait until Lattice shows diagnostics.

Do not use the `tauri-plugin-katex` crate from this repository. It would name
commands outside Lattice's generated bindings, which Lattice's rules forbid
(`L:agent_docs/frontend-rules.md` line 41, `L:agent_docs/ipc-contract.md`
section 2).

### 2.1 Backend

`L:app/backend` cannot import Tauri (`L:app/backend/src/lib.rs` lines 1-5). Add
a module `math_completion` there, and `pub mod math_completion;` with a row in
the module table of `lib.rs`.

The workspace dependency goes in `L:app/Cargo.toml` (`[workspace.dependencies]`,
see section 6.3 for the choice of source), and
`katex-complete.workspace = true` in `L:app/backend/Cargo.toml`. No `serde`
feature is needed: the library's types cannot cross to the frontend anyway,
because they do not derive `specta::Type`, which every crossing type must
(`L:agent_docs/ipc-contract.md` section 2).

The two files below were compiled and run in a scratch crate with edition 2021,
a path dependency, `specta` `=2.0.0-rc.29` and Lattice's clippy denials
(`L:app/Cargo.toml` lines 39-44), with `cargo clippy -- -D warnings` clean.

`app/backend/src/math_completion/mod.rs`:

```rust
//! Completions for the formula being typed.

mod types;

pub use types::{
    CompleteMathRequest, MathCandidate, MathCompletions, MathRange, MathTabStop, MathTrigger,
};

use katex_complete::{
    Candidate, CompletionRequest, Definitions, Engine, EngineConfig, MacroError, PositionEncoding,
    Span, TriggerKind,
};

/// The longest formula that is completed, in UTF-16 units: the renderer's own limit.
const MAX_TEX_LENGTH: usize = 2_000;
/// How many candidates the list shows.
const MAX_CANDIDATES: usize = 5;

/// Owns the completion engine. It has no other state.
#[derive(Debug)]
pub struct MathCompletionService {
    engine: Engine,
}

impl MathCompletionService {
    /// Builds the engine. With no host macros this cannot fail.
    pub fn new() -> Result<Self, MacroError> {
        // The renderer refuses definitions. The library's default strictness accepts
        // what the renderer's `strict: "ignore"` accepts.
        let config = EngineConfig::default().with_definitions(Definitions::Refuse);
        Ok(Self { engine: Engine::new(config)? })
    }

    /// The candidates at the cursor. A formula the renderer would not take gets none.
    pub fn complete(&self, request: &CompleteMathRequest) -> MathCompletions {
        let cursor = request.cursor;
        if request.source.encode_utf16().count() > MAX_TEX_LENGTH {
            return MathCompletions::empty(cursor);
        }
        let trigger = match request.trigger {
            MathTrigger::Automatic => TriggerKind::Automatic,
            MathTrigger::Invoked => TriggerKind::Invoked,
        };
        let asked = CompletionRequest::new(request.source.as_str(), 0)
            .with_selection(Span { start: cursor, end: cursor })
            .with_encoding(PositionEncoding::Utf16)
            .with_trigger(trigger)
            .with_max_candidates(MAX_CANDIDATES);
        match self.engine.complete(&asked) {
            Ok(response) => MathCompletions {
                candidates: response.candidates.into_iter().map(candidate).collect(),
                close: response.close.map(candidate),
                replace: range(response.replace),
                preselect: response.preselect,
                is_incomplete: response.is_incomplete,
            },
            // Only a request's own macros can fail to compile, and this one has none.
            Err(error) => {
                log::error!("math_completion_failed cause={error}");
                MathCompletions::empty(cursor)
            }
        }
    }
}

fn range(span: Span) -> MathRange {
    MathRange { start: span.start, end: span.end }
}

fn candidate(found: Candidate) -> MathCandidate {
    MathCandidate {
        label: found.label,
        detail: found.detail,
        range: range(found.edit.range),
        new_text: found.edit.new_text,
        tab_stops: found
            .tab_stops
            .into_iter()
            .map(|stop| MathTabStop { index: stop.index, range: range(stop.range) })
            .collect(),
    }
}
```

`app/backend/src/math_completion/types.rs`:

```rust
//! What crosses to the frontend. All offsets are UTF-16 code units.

use serde::{Deserialize, Serialize};

/// Why completions are asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum MathTrigger {
    /// The user is typing.
    Automatic,
    /// The user pressed the completion key.
    Invoked,
}

/// The formula at the caret, without its dollar signs.
#[derive(Debug, Deserialize, specta::Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CompleteMathRequest {
    /// The formula.
    pub source: String,
    /// The caret inside the formula.
    pub cursor: u32,
    /// Why completions are asked for.
    pub trigger: MathTrigger,
}

/// A range of text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct MathRange {
    /// Where it starts.
    pub start: u32,
    /// Where it ends.
    pub end: u32,
}

/// A place in an inserted text to fill in.
#[derive(Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct MathTabStop {
    /// The order of the visit, from 1.
    pub index: u8,
    /// The range inside the inserted text.
    pub range: MathRange,
}

/// One completion.
#[derive(Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct MathCandidate {
    /// What the list shows.
    pub label: String,
    /// A short description.
    pub detail: String,
    /// The part of the formula to replace.
    pub range: MathRange,
    /// What replaces it.
    pub new_text: String,
    /// The places to fill in.
    pub tab_stops: Vec<MathTabStop>,
}

/// The completions at the caret.
#[derive(Debug, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct MathCompletions {
    /// Best first.
    pub candidates: Vec<MathCandidate>,
    /// Closes the innermost open construct.
    pub close: Option<MathCandidate>,
    /// The part of the formula being completed.
    pub replace: MathRange,
    /// Whether Enter may accept the first candidate.
    pub preselect: bool,
    /// Whether more matched than are listed.
    pub is_incomplete: bool,
}

impl MathCompletions {
    pub(super) fn empty(cursor: u32) -> Self {
        Self {
            candidates: Vec::new(),
            close: None,
            replace: MathRange { start: cursor, end: cursor },
            preselect: false,
            is_incomplete: false,
        }
    }
}
```

Notes on these choices:

- `Engine::complete` returns `Result<_, MacroError>`, and Lattice denies
  `unwrap`, `expect` and `panic!`. The error arm cannot be reached without
  request macros. It logs rather than hides it
  (`L:agent_docs/rust-rules.md` line 41 forbids silent fallbacks). If you prefer
  a command error instead, you need a new `ErrorCode`, and a code is added only
  when a command can return it (`L:app/src-tauri/src/commands/error.rs` line 19).
- The log line holds no TeX. Never log it (`L:agent_docs/rust-rules.md`
  line 56).
- No trait: there is no I/O boundary (`L:agent_docs/rust-rules.md` section 3).
- Offsets are `u32` and the candidate count is a constant, because 64-bit
  integers cannot cross (`L:agent_docs/ipc-contract.md` section 2). Doc comments
  are copied into the bindings, so they name no files.
- Add a backend test that keeps the two KaTeX versions equal, in
  `app/backend/tests/math_completion.rs`, where Lattice's "Path symmetry" rule
  puts a domain's tests (`L:agent_docs/architecture-rules.md` section 2):

```rust
//! The completion engine and the renderer must use one KaTeX version.

#[test]
fn completes_for_the_katex_that_renders() {
    let package: serde_json::Value =
        serde_json::from_str(include_str!("../../package.json")).unwrap();
    assert_eq!(package["dependencies"]["katex"], katex_complete::KATEX_VERSION);
}
```

(Compiled and passed in the scratch crate against the committed
`app/package.json`. `unwrap` is allowed in tests by `L:app/clippy.toml`.)

### 2.2 Shell

The command file has the module's name, `math_completion`, by the same rule. The
component stays with the text block (section 2.3), because it is part of it.

`app/src-tauri/src/commands/math_completion.rs`:

```rust
//! Commands about formulas.

use lattice_backend::math_completion::{
    CompleteMathRequest, MathCompletionService, MathCompletions,
};

/// The completions at the caret of a formula.
#[tauri::command(async)]
pub fn complete_math(
    math: tauri::State<'_, MathCompletionService>,
    request: CompleteMathRequest,
) -> MathCompletions {
    math.complete(&request)
}
```

(**Assumed**: not compiled, and the bindings export was not run on it.)
`(async)` keeps the call off the main thread, where a plain sync command runs. A
plain `async fn` with a `State` argument would have to return a `Result`.

Also:

- `pub mod math_completion;` in `commands/mod.rs`.
- `commands::math_completion::complete_math,` in `collect_commands!` in
  `L:app/src-tauri/src/bindings.rs`.
- `app.manage(MathCompletionService::new()?);` in the `setup` closure of
  `L:app/src-tauri/src/lib.rs` (lines 36-43).
- Run `cargo test` in `app/`: the bindings test rewrites
  `app/src/lib/ipc/bindings.ts` and fails once; review the diff and rerun
  (`L:agent_docs/ipc-contract.md` section 2,
  `L:build_docs/permanent/adr/ADR-0017-generated-ipc-bindings-with-tauri-specta.md`).
  The file is never edited by hand.
- A contract test for the command (`L:agent_docs/ipc-contract.md` section 6).
  The mock window in `bindings.rs` manages each service it calls, so it must
  manage this one too.
- No capability entry: the app's own commands are not gated
  (`L:app/src-tauri/src/commands/links.rs` lines 8-10).
  `L:agent_docs/ipc-contract.md` section 1 says "Every command needs a
  capability"; the code does not do that today, so record the difference.
- No new error code. A rejection can then only be Tauri's plain string, for a
  bad argument (`L:agent_docs/ipc-contract.md` section 3). The caller still has
  to handle it (`L:agent_docs/frontend-rules.md` line 42): close the list and
  log it. Section 3 also says a command returns `Result<T, CommandError>`.
  `complete_math` cannot fail, so it returns the value, as `app_info` and
  `get_settings` do (`L:app/src-tauri/src/commands/app.rs` and `settings.rs`).
  Record this too.
- The command count and table: `L:app/README.md`, "Commands" (now 14), and the
  count in `L:AGENTS.md` line 36, with whatever policy-log entry that needs.

### 2.3 Frontend

A `MathCompletion.svelte` with its state in a `.svelte.ts` module, next to
`MathPreview` in `app/src/lib/features/notes/blocks/text/`, mounted from
`TextBlock.svelte` inside the same `{#if block.editing}` (lines 56-58). It calls
`commands.completeMath(request)` from the generated bindings.

`TextBlock.svelte` is 243 lines at this commit and the limit for a Svelte
component is a hard 250 (`L:agent_docs/code-quality.md` line 26), so add only
the import and the tag there.

Component tests mock `$lib/ipc/bindings`
(`L:agent_docs/testing-validation.md` line 42).

## 3. Positions

Everything is in UTF-16 code units, the same units as `textarea.value`,
`selectionStart` and `setSelectionRange`. The service asks for
`PositionEncoding::Utf16`; the library's default is UTF-8 bytes, which would be
wrong here.

`mathAtCaret(value, caret)`
(`L:app/src/lib/features/notes/markdown/math-at-caret.ts`) gives
`{ from, to, tex }` or `null`. `from` is the index of the opening `$`.

| Value                                       | Formula                              |
| ------------------------------------------- | ------------------------------------ |
| `source`                                    | `tex`                                |
| `cursor`                                    | `caret - from - 1`                   |
| a returned `replace` or `range` in the text | add `from + 1` to both ends          |
| a tab stop in the text                      | add the start of the shifted `range` |

Tab stop ranges are relative to `newText`, not to the formula.

Verified example, with non-ASCII text before and inside. In the block
`é𝑥 $\al$ z` with the caret after `l` (index 8), `mathAtCaret` gives
`{ from: 4, to: 9, tex: "\al" }`, so the cursor is 3. A returned range 0..3 is
5..8 in the textarea. For the formula `\text{é𝑥} \fra` the CLI returns
`replace` 11..15 with `--encoding utf16` and 14..18 with the default UTF-8.

A real response of the service for `\fra`, cursor 4 (first candidate only):

```json
{
  "candidates": [
    {
      "label": "\\frac",
      "detail": "fractions",
      "range": { "start": 0, "end": 4 },
      "newText": "\\frac{}{}",
      "tabStops": [
        { "index": 1, "range": { "start": 6, "end": 6 } },
        { "index": 2, "range": { "start": 8, "end": 8 } }
      ]
    }
  ],
  "close": null,
  "replace": { "start": 0, "end": 4 },
  "preselect": true,
  "isIncomplete": false
}
```

A tab stop can cover a filler to type over: `\hspace{1em}` has the stop 8..11.
Stops come in visiting order.

Anchor the list with `rangeRect(textarea, start, end)`
(`L:app/src/lib/features/notes/blocks/text/caret-rect.ts` lines 44-66), using
the shifted `replace`. Hold the mirror with `holdMirror()` and release it on
unmount (lines 23-31). When `replace` is empty the range has no width;
**Assumed** that `rangeRect` still gives the caret's place.

## 4. Latency and the dev profile

Measured through the service above on the development laptop, median of 51
calls, while other builds were running (so treat as rough):

| Formula length | release | dev    | dev with `opt-level = 3` on the two crates |
| -------------- | ------- | ------ | ------------------------------------------ |
| 22             | 0.14 ms | 1.1 ms | 0.17 ms                                    |
| 202            | 0.26 ms | 1.9 ms | 0.25 ms                                    |
| 1,996          | 1.0 ms  | 8.5 ms | 1.3 ms                                     |

Building the service took under 1 ms. The IPC round trip was not measured
(**Assumed** a few milliseconds or less). Calling on every keystroke is fine.

For development builds, add to `L:app/Cargo.toml`:

```toml
[profile.dev.package.katex-complete]
opt-level = 3

[profile.dev.package.katex-catalog]
opt-level = 3
```

The existing `[profile.dev.package."*"] debug = false` (lines 48-49) stays.

Calls are asynchronous, so drop a response when the textarea's value or caret
is no longer what was asked about.

Release builds use `panic = "abort"` (`L:app/Cargo.toml` line 55): a panic in
the library ends the app. The library forbids `unsafe` and has fuzz tests
(`rust/crates/katex-complete/tests/engine_fuzz.rs`), which reduce that risk but
do not remove it.

## 5. Editor rules

### 5.1 Keys and focus

- The preview already listens for `keydown` on the textarea and dismisses
  itself on Escape (`math-preview-state.svelte.ts` lines 71 and 118-123). Escape
  must close the list first. The preview's listener is added first, so add the
  list's with `{ capture: true }` and call `stopImmediatePropagation()` and
  `preventDefault()` when the list handles the key. That order was checked in
  jsdom (**Assumed** the same in WebView2).
- Take Tab, Enter and the arrows only while the list is open. Take Enter only
  when `preselect` is true. Closed, Tab moves the focus as today.
- A click in the list must not blur the textarea, or the block swaps to its
  rendered view (`TextBlock.svelte` line 52). Call `preventDefault()` on the
  list's `pointerdown`.
- Do nothing while an input method is composing, as the preview does (`math-preview-state.svelte.ts`
  lines 92 and 120).
- Ask again on `input` and `selectionchange`, only while the textarea is the
  active element and the selection is empty. Hide on blur, and place the list
  again on scroll and resize (lines 56-81 of the same file show the preview doing
  this).
- A completion key such as Ctrl+Space can send `trigger: "invoked"`. It does
  not list all commands where no word is typed.
- Make the list accessible (`L:agent_docs/frontend-rules.md` line 22): a
  `role="listbox"` with `role="option"` items and `aria-selected` on the active
  one, not `aria-hidden` as the preview is. While it is open, the textarea, which
  keeps the focus, gets `aria-controls` and `aria-activedescendant`
  (`L:build_docs/sessions/2026-12-28-notes-markdown/research/caret-preview.md`
  line 115 plans the same for slice 6c's popups). Do not put `aria-expanded` on
  the textarea: Svelte's compiler warns that a textbox does not support it.

### 5.2 The list and the preview

The preview is drawn **below** the formula, and goes above only when there is no
room below (`MathPreview.svelte` lines 20-24). A list under the caret would
overlap it. Either make the preview prefer above while the list is open, or
stack the list under the preview. This needs a change to the preview or a shared
piece of state.

The preview caches its `mathAtCaret` answer, but in private members
(`math-preview-state.svelte.ts` lines 37-38 and 101-108). Calling `mathAtCaret`
again costs another parse (`math-at-caret.ts` line 48), and that file's comment
(lines 9-10) says two already have to fit in a frame. Prefer sharing the
preview's answer.

### 5.3 Inserting with undo

The textarea is "never written by code, so that native undo survives"
(`TextBlock.svelte` lines 42-43). Accepting a completion is the first write.
The likely way:

```ts
const shift = math.from + 1;
field.setSelectionRange(shift + c.range.start, shift + c.range.end);
document.execCommand("insertText", false, c.newText);
const stop = c.tabStops[0];
if (stop) {
  const at = shift + c.range.start;
  field.setSelectionRange(at + stop.range.start, at + stop.range.end);
}
```

**Assumed**: `execCommand("insertText")` keeps native undo and fires `input` in
WebView2. It is deprecated, and `setRangeText` probably does not join the undo
stack
(`L:build_docs/sessions/2026-12-28-notes-markdown/research/caret-preview.md`
line 116). Probe it in the running app first; jsdom cannot test it. Slice 6c
needs the same mechanism for Tab and lists.

In v1 place the caret on the first tab stop only. After an insert, check that
`mathAtCaret` still finds the formula.

### 5.4 Where there is no formula

Lattice's `$` rule (`L:app/src/lib/features/notes/markdown/rules.ts` lines
13-34) decides, so the list cannot open in these cases. All were verified
against the committed `mathAtCaret`, with `‸` as the caret:

| Typed                                      | Why                                          |
| ------------------------------------------ | -------------------------------------------- |
| `$\al‸` with no closing `$`                | unclosed; there is no `$` auto-pairing       |
| `$\‸$` (a lone backslash)                  | the backslash escapes the closing `$`        |
| `$x + ‸$` (a space before the closing `$`) | a closing `$` may not follow white space     |
| `$ x‸$`                                    | an opening `$` may not be followed by it     |
| `$x‸$5`                                    | a closing `$` may not be followed by a digit |
| a line break or a backtick inside          | not allowed in inline math                   |
| `$$x‸$$`                                   | display math is slice 6f                     |

So when the `\` is right before the closing `$`, the list appears at the first
letter after it, not at the `\` itself. With text after it, as in `$x \‸ y$`,
there is a formula and a lone `\` already lists commands. The third row matters
most: someone who types `$x + $` first and then fills it in
gets nothing until a non-space character is before the closing `$`.

`mathAtCaret` also returns `null` for a block over 2,500 UTF-16 units, a formula
over 2,000, deeply nested Markdown or a text holding U+E000 (lines 36-39, 56).

## 6. What Lattice must decide

The Lattice session decides these itself and records them. It stops for the owner
only on the conditions in `L:agent_docs/workflow.md` section 6, of which pushing
is the one that arises here.

### 6.1 Process

A Linear issue must exist before the work starts
(`L:agent_docs/workflow.md` line 21). Phase 6's slices (6a to 6h) include no
completion (`L:build_docs/permanent/plans/phase-06-notes.md`), so it needs a
slice or a plan of its own. The dependency must be recorded in that plan: what
it is for, why nothing existing does it, licence and maintenance
(`L:agent_docs/rust-rules.md` section 7). A choice about dependencies is also
recorded as an ADR (`L:AGENTS.md` line 45).

### 6.2 Timing

Slice 6b is not merged into `main` at this commit. Slice 6c brings key handling
and has to settle undo-safe edits, so completion is easier after it. Display
math completion goes with 6f; the service would then need the request's mode.

### 6.3 How Lattice gets the crate

The session picks the source and records it in that ADR; a new dependency is not
a reason to stop (`L:agent_docs/workflow.md` section 6). Only the Git option
needs the owner, because `rust-engine` must be pushed first.

| Option                            | State today                                                                           | Cost                                                                                                                            |
| --------------------------------- | ------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------- |
| Path dependency (below)           | works; an edition 2021 crate built it                                                 | breaks a fresh clone; follows whatever branch is checked out there; `Cargo.lock` pins no revision                               |
| Git dependency with `rev = "..."` | not possible yet: `rust-engine` is not pushed, and `origin/main` has no `rust/` files | the owner must push; network on first fetch; fetches the whole research repository; pinned                                      |
| Vendored copy in Lattice          | possible                                                                              | about 25,000 lines; a new top-level component with its own ADR (`L:agent_docs/architecture-rules.md` section 1); manual updates |
| crates.io                         | not possible: `publish = false`, names are not chosen                                 | the cleanest, later                                                                                                             |

The path, from `L:app/Cargo.toml`:

```toml
katex-complete = { path = "../../Machine Learning/Tokenizer/projects/katex_autocomplete/rust/crates/katex-complete" }
```

Cargo treats a path dependency as local code. Keep `cargo fmt -p ...` and
`cargo clippy --no-deps` as `check:rust` already does (`L:app/package.json`).
Never run `cargo fmt --all` without `--check` in `app/`: it would rewrite the
library too
(`L:build_docs/permanent/solutions/2026-12-28-cargo-checks-reach-a-path-dependency.md`).
The library needs Rust 1.85; Lattice requires 1.95.

### 6.4 Editing

How to insert text with undo (section 5.3), whether to auto-pair `$`, and where
the list goes relative to the preview (section 5.2).

### 6.5 Diagnostics, if they are wanted

A formula for which `check` reports nothing can still not be shown by Lattice.
There are two gaps.

**The definition pattern.** Lattice refuses, before KaTeX, any formula matching
this (`L:app/src/lib/features/notes/markdown/math.ts` lines 9-10):

```js
/\\(?:[gex]?def|let|futurelet|global|long|(?:new|renew|provide)command)(?![A-Za-z])/;
```

It is a text match. `Definitions::Refuse` refuses the commands `\def`, `\gdef`,
`\edef`, `\xdef`, `\let`, `\futurelet`, `\global`, `\long`, `\newcommand`,
`\renewcommand` and `\providecommand` only where KaTeX would read one. The
pattern matches, and the library under `Refuse` accepts, all of these (each
checked with the CLI, and against KaTeX 0.19.1 with `strict: "ignore"`):

- in a comment: `x % \def`;
- in `\verb`, also inside text: `\verb|\def|`, `\text{\verb|\def|}`;
- in a URL or raw argument: `\url{\def}`, `\includegraphics{\def.png}`,
  `\href{\def}{x}`, `\htmlClass{\def}{x}`, `\htmlData{a=\def}{x}`;
- after a double backslash: `a\\def`, `a\\let x`, `a\\long b` (KaTeX reads `\\`
  and then letters);
- in the discarded argument of `\TextOrMath{\def}{a}`;
- as a name that is taken as a token, not run: after `\show`, inside
  `\message{}` or `\errmessage{}`, and after `` \char` ``.

(Under `strict: "error"`, which Lattice does not use, `\htmlClass` and
`\htmlData` are reported as `blockedByStrict` first, then `definitionRefused`.)

To close the gap for diagnostics, the service could apply the same test to the
source before calling `check`. Do not change the library for it.

**The output cap.** Lattice shows "Formula too large" when KaTeX's HTML is over
64 \* 1024 characters (`math.ts` lines 5 and 43). The library produces no HTML,
so it cannot model this. 51 copies of `\sqrt{x}` (408 characters) render to
66,263 characters; `check` calls that formula valid.

A block's rendered view has its own limits too: it shows the source when the
block's formulas cost over 100 ms or the block over 4,500 tags
(`L:app/src/lib/features/notes/markdown/render-limits.ts` lines 4-8). The
preview at the caret does not go through them.

How refusals look:

- `check` returns `{ diagnostics: [{ span, kind, opener }] }`. A refused
  definition is `definitionRefused` on the control word.
- The refused definition is not read. Later uses of its name are
  `unknownCommand` and its `#` is `invalidCharacter`, so one formula can give
  many diagnostics. A host that shows one error should show the first.
- `x^\def` is reported as `notAllowedAsArgument`, not `definitionRefused`.
- "Broken from that point" applies to `check` diagnostics only. Completion goes
  on: `\def\a{x} \fra` still offers `\frac`.

### 6.6 Licence

The library is Apache-2.0; Lattice bans only AGPL and GPL dependencies
(`L:agent_docs/rust-rules.md` line 63). A distributed binary must carry the
Apache licence text, this project's `NOTICE`, and the KaTeX MIT notice from
`THIRD_PARTY_NOTICES.md` (the tables are generated from KaTeX). The three files
are at the root of this project; a Git or vendored copy does not add them to
Lattice's bundle by itself.
