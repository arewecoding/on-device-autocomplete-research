# Integrating KaTeX completion into Lattice

Status: written 2026-12-28; section 7 (formula memory) added 2026-12-30; the
editor-facing parts rewritten for CodeMirror 6 the same day. Nothing in Lattice
has been changed by this work.

This guide is for the session that wires the `katex-complete` library into
Lattice. It is meant to be enough together with Lattice's own documents. Follow
Lattice's process (Linear issue, plan, checks); this is a starting shape, not an
approved plan.

`L:` means `C:\Users\ADMIN\Development\Lattice`. Claims about Lattice, and its
line numbers, refer to commit `4e2b169` (branch `feat/LAT-010-notes-editing`),
which is not merged into `main`. The working tree then held only uncommitted
check scripts and a `design/` folder. Lattice is under active work, so check
again before you start.

"Verified" below means it was run. "**Assumed**" means it was not.

## 1. What the library does

`katex-complete` (package name; Rust name `katex_complete`) is a pure Rust
library. Given a formula and a caret, it returns completions that KaTeX's
grammar accepts at that point. It does no I/O, and its only dependencies are its
own `katex-complete-catalog` and, behind the off-by-default `serde` feature, `serde`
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

Do not use the `tauri-plugin-katex-complete` crate from this repository. It would name
commands outside Lattice's generated bindings, which Lattice's rules forbid
(`L:agent_docs/frontend-rules.md` line 41, `L:agent_docs/ipc-contract.md`
section 2). The plugin's commands are `plugin:katex-complete|complete`,
`analyze` and `check`, allowed by the permission set `katex-complete:default`;
Lattice needs neither. Call the `katex-complete` crate from Lattice's own
backend.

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
- The command count and table: `L:app/README.md`, "Commands", and the
  count in `L:AGENTS.md` line 36 (now 16 in both), with whatever policy-log entry that needs.

### 2.3 Frontend

The focused text block is a CodeMirror 6 editor (ADR-0026, Proposed), so the
list is an editor extension, not a Svelte component. `TextBlock.svelte` does not
change. Paths are under `L:app/src/lib/features/notes/`.

| File                                                                             | Change                                                                      |
| -------------------------------------------------------------------------------- | --------------------------------------------------------------------------- |
| `editor/math-accept.ts` (new)                                                    | inserting, snippet slots and undo (section 5.3)                             |
| `editor/math-completion.ts` (new)                                                | asking, the list and its keys (section 5.1)                                 |
| `blocks/text/text-editor.ts`                                                     | add the extension to the array `extensions(doc)` returns (lines 182-214)    |
| `blocks/text/math-preview-state.svelte.ts` and `MathPreview.svelte` (same place) | keep the preview clear of the list (section 5.2)                            |
| tests that mock `$lib/ipc/bindings`                                              | give the mock `completeMath` (`L:agent_docs/testing-validation.md` line 42) |

In `text-editor.ts`, with `commands` imported from `$lib/ipc/bindings` (not
compiled, **Assumed**):

```ts
mathCompletion({
  complete: (request) => commands.completeMath(request),
  report: (error) => this.report(error),
}),
```

`this.report` already drops the message, which could quote the text.

**A view plugin of Lattice's own, not `@codemirror/autocomplete`.** The package
is not a direct dependency of Lattice (6.20.4 is in its lockfile, under
`@codemirror/lang-markdown`), and ADR-0026 pins one set of packages, so taking
it needs the record of section 6.1. It also fits less well: `selectOnOpen` is
one setting for all results, while `preselect` changes per response; and its
`snippet()` takes a template string in which `${...}` marks a field, while the
library returns text and offsets. It would give a finished popup, so decide
again if the list grows.

## 3. Positions

Everything is in UTF-16 code units, the same units as CodeMirror's positions
and JavaScript strings. The service asks for `PositionEncoding::Utf16`; the
library's default is UTF-8 bytes, which would be wrong here.

`mathAtCaret(state)` (`L:app/src/lib/features/notes/editor/caret-math.ts`) reads
the editor's syntax tree and gives `{ from, to, tex }` or `null`. `from` is the
position of the opening `$`.

| Value                                       | Formula                              |
| ------------------------------------------- | ------------------------------------ |
| `source`                                    | `tex`                                |
| `cursor`                                    | `head - from - 1`                    |
| a returned `replace` or `range` in the text | add `from + 1` to both ends          |
| a tab stop in the text                      | add the start of the shifted `range` |

Tab stop ranges are relative to `newText`, not to the formula.

Verified example, with non-ASCII text before and inside. In the block
`é𝑥 $\al$ z` with the caret after `l` (position 8), `mathAtCaret` gives
`{ from: 4, to: 9, tex: "\al" }`, so the cursor is 3. A returned range 0..3 is
5..8 in the document. For the formula `\text{é𝑥} \fra` the CLI returns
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

Anchor the list with a CodeMirror tooltip (`showTooltip`) whose `pos` is the
shifted start of `replace`. CodeMirror finds the screen place with
`coordsAtPos`, which also works when `replace` is empty, follows the text, and
puts the list above when there is no room below. Do not use
`features/notes/caret-rect.ts`: it measures a textarea and now serves the title.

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

[profile.dev.package.katex-complete-catalog]
opt-level = 3
```

The existing `[profile.dev.package."*"] debug = false` (lines 48-49) stays.

Calls are asynchronous, so drop a response when the editor's document or
selection is no longer what was asked about.

Release builds use `panic = "abort"` (`L:app/Cargo.toml` line 55): a panic in
the library ends the app. The library forbids `unsafe` and has fuzz tests
(`rust/crates/katex-complete/tests/engine_fuzz.rs`), which reduce that risk but
do not remove it.

## 5. Editor rules

The modules in sections 5.1, 5.3 and 7.4 were type-checked in strict mode and
run in jsdom, outside Lattice's tree, with Lattice's installed packages
(`@codemirror/view` 6.44.3, `state` 6.7.6, `commands` 6.11.2), its parser,
`mathAtCaret`, `noteKeymap` and `madeStep`, and a fake `complete`. They were not
run in the app: layout, the tooltip's place, focus on a real click, input
methods, screen readers and WebView2 are **Assumed**.

### 5.1 The list, keys and focus

`app/src/lib/features/notes/editor/math-completion.ts`:

```ts
// The completion list at the caret of a formula: asking, showing and the keys.
import { Prec, StateEffect, StateField, type Extension } from "@codemirror/state";
import { EditorView, keymap, showTooltip, tooltips, type Command } from "@codemirror/view";

import type {
  CompleteMathRequest,
  MathCandidate,
  MathCompletions,
  MathTrigger,
} from "$lib/ipc/bindings";

import { mathAtCaret } from "./caret-math";
import { acceptSpec, nextSlot, slots } from "./math-accept";

export type CompletionHost = {
  complete(request: CompleteMathRequest): Promise<MathCompletions>;
  /** A failure of `complete`. Log it without the formula. */
  report(error: unknown): void;
  /** True when the response is shown another way, so that no list opens. */
  takeOver?(
    view: EditorView,
    response: MathCompletions,
    shift: number,
    trigger: MathTrigger,
  ): boolean;
  /** The user took a candidate from the list. */
  accepted?(candidate: MathCandidate): void;
};

type Open = {
  /** Where the formula's text starts in the document. */
  shift: number;
  rows: readonly MathCandidate[];
  replace: number;
  preselect: boolean;
  selected: number;
};

const setOpen = StateEffect.define<Open | null>();
const LIST_ID = "math-completions";

/** The candidates, and `close` unless a candidate already makes the same edit. */
function rowsOf({ candidates, close }: MathCompletions): MathCandidate[] {
  const twice = candidates.some(
    (c) =>
      c.newText === close?.newText &&
      c.range.start === close.range.start &&
      c.range.end === close.range.end,
  );
  return close && !twice ? [...candidates, close] : candidates;
}

/** Built with `textContent` only: a label must never be read as HTML. */
function list(view: EditorView, open: Open, host: CompletionHost): HTMLElement {
  const box = document.createElement("ul");
  box.id = LIST_ID;
  box.className = "cm-math-completions";
  box.setAttribute("role", "listbox");
  box.setAttribute("aria-label", "Math completions");
  // A press in the list must not take the focus from the editor.
  box.addEventListener("mousedown", (event) => event.preventDefault());
  open.rows.forEach((row, index) => {
    const item = box.appendChild(document.createElement("li"));
    item.id = `${LIST_ID}-${index}`;
    item.setAttribute("role", "option");
    item.setAttribute("aria-selected", String(index === open.selected));
    item.textContent = `${row.label}  ${row.detail}`;
    item.addEventListener("click", () => take(view, open, host, index));
  });
  return box;
}

function take(view: EditorView, open: Open, host: CompletionHost, index = open.selected): boolean {
  const row = open.rows[index]!;
  view.dispatch(acceptSpec(open.shift, row, view.state.field(slots)));
  host.accepted?.(row);
  return true;
}

/** The open list. Any change of the text or the selection closes it: its ranges are stale. */
const listField = (host: CompletionHost) =>
  StateField.define<Open | null>({
    create: () => null,
    update(value, tr) {
      for (const effect of tr.effects) if (effect.is(setOpen)) return effect.value;
      return tr.docChanged || tr.selection ? null : value;
    },
    provide: (field) => [
      showTooltip.from(field, (open) =>
        open
          ? { pos: open.shift + open.replace, create: (view) => ({ dom: list(view, open, host) }) }
          : null,
      ),
      EditorView.contentAttributes.from(field, (open): Record<string, string> =>
        open
          ? { "aria-controls": LIST_ID, "aria-activedescendant": `${LIST_ID}-${open.selected}` }
          : {},
      ),
    ],
  });

export function mathCompletion(host: CompletionHost): Extension {
  const completionList = listField(host);

  /** A command that only acts while the list is open. */
  const whenOpen =
    (run: (view: EditorView, open: Open) => boolean): Command =>
    (view) => {
      const open = view.state.field(completionList);
      return !!open && !view.compositionStarted && run(view, open);
    };

  const move = (by: number): Command =>
    whenOpen((view, open) => {
      const selected = (open.selected + by + open.rows.length) % open.rows.length;
      view.dispatch({ effects: setOpen.of({ ...open, selected }) });
      return true;
    });

  const ask = (view: EditorView, trigger: MathTrigger): boolean => {
    const math = mathAtCaret(view.state);
    if (!math || view.compositionStarted) return false;
    const asked = view.state;
    const shift = math.from + 1;
    const request = { source: math.tex, cursor: asked.selection.main.head - shift, trigger };
    host.complete(request).then(
      (response) => {
        // Drop the answer if the view is gone or the text or caret has moved on.
        const { state } = view;
        if (!view.dom.isConnected || state.doc !== asked.doc) return;
        if (!state.selection.eq(asked.selection) || view.compositionStarted) return;
        if (host.takeOver?.(view, response, shift, trigger)) return;
        const rows = rowsOf(response);
        const open = {
          shift,
          rows,
          replace: response.replace.start,
          preselect: response.preselect,
          selected: 0,
        };
        view.dispatch({ effects: setOpen.of(rows.length > 0 ? open : null) });
      },
      (error: unknown) => host.report(error),
    );
    return true;
  };

  return [
    slots,
    completionList,
    // Above the editor's own keys. Each returns false when it has nothing to do.
    Prec.highest(
      keymap.of([
        { key: "ArrowDown", run: move(1) },
        { key: "ArrowUp", run: move(-1) },
        { key: "Enter", run: whenOpen((view, open) => open.preselect && take(view, open, host)) },
        { key: "Tab", run: whenOpen((view, open) => take(view, open, host)) },
        { key: "Tab", run: nextSlot },
        {
          key: "Escape",
          run: whenOpen((view) => (view.dispatch({ effects: setOpen.of(null) }), true)),
        },
        { key: "Ctrl-Space", run: (view) => ask(view, "invoked") },
      ]),
    ),
    EditorView.updateListener.of((update) => {
      const quiet = ["undo", "redo", "input.complete"];
      if (update.transactions.some((tr) => quiet.some((event) => tr.isUserEvent(event)))) return;
      if (update.docChanged || update.selectionSet) ask(update.view, "automatic");
    }),
    EditorView.domEventHandlers({
      // Later, not now: a block moved in the page is blurred inside Svelte's update.
      blur: (_event, view) =>
        void setTimeout(() => {
          if (view.dom.isConnected) view.dispatch({ effects: setOpen.of(null) });
        }),
    }),
    // Outside the editor, whose `contain: paint` would clip the list.
    tooltips({ parent: document.body }),
    EditorView.theme({
      ".cm-tooltip.cm-math-completions": {
        listStyle: "none",
        margin: "0",
        padding: "0",
        border: "1px solid var(--lattice-dialog-border)",
        background: "var(--lattice-dialog-bg)",
        color: "var(--lattice-text)",
      },
      ".cm-math-completions li[aria-selected=true]": {
        background: "var(--lattice-surface-strong)",
      },
    }),
  ];
}
```

- **Key order.** `noteKeymap` (`editor/keymap.ts` lines 38-62) binds Mod+Z and
  the format keys at `Prec.highest`, and Enter, Backspace, Tab, Mod+Enter,
  Escape and the up and down arrows at `Prec.high`, over `standardKeymap`. The
  list's keys are at `Prec.highest`, so they come first, and each returns
  `false` when there is nothing to do: closed, Tab indents and Escape reaches
  the preview and then leaves the block (`text-editor.ts` lines 191-194). No DOM
  listener is needed. The block frame ignores keys whose target is not the
  frame itself (`block-keys.ts` line 135).
- Enter accepts only when `preselect` is true. Tab accepts whenever the list is
  open.
- While an input method composes, nothing is asked and no key acts.
- The list is in `document.body`, because the editor's theme has
  `contain: paint` (`editor/live-preview-theme.ts` line 14), which would clip
  it. So a press in it must be prevented, or the editor blurs and the block
  swaps to its rendered view.
- Ctrl+Space sends `trigger: "invoked"`. It does not list all commands where no
  word is typed. An input method may take that key on Windows (**Assumed**).
- Accessibility (`L:agent_docs/frontend-rules.md` line 22): a `listbox` with
  `option` items, and `aria-controls` and `aria-activedescendant` on the
  editor's content, which keeps the focus. Do not add `aria-expanded`: a textbox
  does not support it.
- The list closes at every change and opens again with the answer, so it may
  flicker, and Tab pressed in between indents (**Assumed** not noticeable at the
  latency of section 4).

### 5.2 The list and the preview

The preview is a `position: fixed` box drawn **below** the formula, above only
when there is no room below (`MathPreview.svelte` lines 19-21). A CodeMirror
tooltip has a higher `z-index` and would cover it. Make the preview prefer
above while the list is open. One way, not compiled (**Assumed**):

```ts
// math-preview-state.svelte.ts: add `above: boolean` to `Preview`, and in `preview()`
const above = view.contentDOM.hasAttribute("aria-controls");
return { html: this.last.html, anchor, above };

// MathPreview.svelte
const { anchor, above: preferAbove } = preview.shown;
let top = anchor.bottom + GAP;
const above = anchor.top - GAP - height;
if ((preferAbove || top + height > innerHeight) && above >= 0) top = above;
```

Where neither has room on its side, the two can still overlap.

### 5.3 Inserting, snippet slots and undo

`app/src/lib/features/notes/editor/math-accept.ts`:

```ts
// Inserting a completion, and the places left to fill in.
import { isolateHistory } from "@codemirror/commands";
import { MapMode, StateEffect, StateField, type TransactionSpec } from "@codemirror/state";
import type { Command } from "@codemirror/view";

import type { MathCandidate } from "$lib/ipc/bindings";

type Slot = { from: number; to: number };

const setSlots = StateEffect.define<readonly Slot[]>();

/** The places still to visit, in order. Positions follow the document's changes. */
export const slots = StateField.define<readonly Slot[]>({
  create: () => [],
  update(value, tr) {
    if (tr.isUserEvent("undo") || tr.isUserEvent("redo") || tr.isUserEvent("select.pointer")) {
      return [];
    }
    if (tr.docChanged) {
      // A place whose text was deleted is dropped.
      value = value.flatMap((slot) => {
        const from = tr.changes.mapPos(slot.from, -1, MapMode.TrackDel);
        const to = tr.changes.mapPos(slot.to, 1, MapMode.TrackDel);
        return from === null || to === null ? [] : [{ from, to }];
      });
    }
    for (const effect of tr.effects) if (effect.is(setSlots)) value = effect.value;
    // Leaving the line leaves the formula: inline math has no line break.
    const next = value[0];
    const { doc, selection } = tr.state;
    return next && doc.lineAt(selection.main.head).number !== doc.lineAt(next.from).number
      ? []
      : value;
  },
});

/** One transaction, so one undo step. `shift` is where the formula's text starts. */
export function acceptSpec(
  shift: number,
  candidate: MathCandidate,
  outer: readonly Slot[],
): TransactionSpec {
  const from = shift + candidate.range.start;
  const to = shift + candidate.range.end;
  const end = from + candidate.newText.length;
  const own = candidate.tabStops.map((stop) => ({
    from: from + stop.range.start,
    to: from + stop.range.end,
  }));
  // After the last place, Tab goes to the end of the inserted text.
  if (own.length > 0) own.push({ from: end, to: end });
  // The places of an enclosing completion stay, moved by what this edit adds.
  const added = end - to;
  const kept = outer
    .filter((slot) => slot.from >= to)
    .map((slot) => ({ from: slot.from + added, to: slot.to + added }));
  const first = own[0];
  return {
    changes: { from, to, insert: candidate.newText },
    selection: first ? { anchor: first.from, head: first.to } : { anchor: end },
    effects: setSlots.of([...own.slice(1), ...kept]),
    annotations: isolateHistory.of("full"),
    userEvent: "input.complete",
    scrollIntoView: true,
  };
}

/** Tab: select the next place. False when there is none, so that Tab indents. */
export const nextSlot: Command = (view) => {
  const [next, ...rest] = view.state.field(slots);
  if (!next || view.compositionStarted) return false;
  view.dispatch({
    selection: { anchor: next.from, head: next.to },
    effects: setSlots.of(rest),
    scrollIntoView: true,
  });
  return true;
};
```

- **One undo step.** The text, the selection and the slots go in one
  transaction. `isolateHistory.of("full")` keeps typing that follows from
  joining it. The history is already in the editor's state
  (`editor/lifecycle.ts` line 85), `madeStep` (lines 41-46) then tells the note,
  and Mod+Z goes through the note as for any edit (`editor/keymap.ts` line 39).
  Nothing more is needed, and `document.execCommand` is not used.
- **Slots.** Tab goes forward through them and ends after the inserted text.
  There is no Shift+Tab. A completion accepted inside a slot puts its own slots
  first and keeps the outer ones. Undo, redo, a click and leaving the line drop
  them all.

### 5.4 Where there is no formula

Lattice's `$` rule decides (`editor/language.ts` lines 29-56 for the editor,
`markdown/rules.ts` lines 13-34 for the rendered view), so the list cannot open
in these cases. All were run against the committed `mathAtCaret`, with `‸` as
the caret:

| Typed                                      | Why                                          |
| ------------------------------------------ | -------------------------------------------- |
| `$\al‸` with no closing `$`                | unclosed; there is no `$` auto-pairing       |
| `$\‸$` (a lone backslash)                  | the backslash escapes the closing `$`        |
| `$x + ‸$` (a space before the closing `$`) | a closing `$` may not follow white space     |
| `$ x‸$`                                    | an opening `$` may not be followed by it     |
| `$x‸$5`                                    | a closing `$` may not be followed by a digit |
| a line break or a backtick inside          | not allowed in inline math                   |
| `$$x‸$$`                                   | display math is slice 6f                     |
| `![$x‸$](a.png)`                           | an image's alt text is shown as written      |

So when the `\` is right before the closing `$`, the list appears at the first
letter after it, not at the `\` itself. With text after it, as in `$x \‸ y$`,
there is a formula and a lone `\` already lists commands. The third row matters
most: someone who types `$x + $` first and then fills it in
gets nothing until a non-space character is before the closing `$`.

`mathAtCaret` also returns `null` for a block over 2,500 UTF-16 units, a formula
over 2,000, or a selection that is not empty.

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

Slice 6b is merged into `main`. Slice 6c (the CodeMirror editor, its keys and
undo) is on `feat/LAT-010-notes-editing` and not yet merged; this guide builds on
it, so start after the merge or on that branch. Display math completion goes
with 6f; the service would then need the request's mode.

### 6.3 How Lattice gets the crate

The session picks the source and records it in that ADR; a new dependency is not
a reason to stop (`L:agent_docs/workflow.md` section 6). A Git dependency is
possible now: `origin/rust-engine` is at `7eef469`. That commit is not yet merged
into `main`, which holds an older copy without the memory crate.

| Option                            | State today                                                     | Cost                                                                                                                            |
| --------------------------------- | --------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------- |
| Path dependency (below)           | works; an edition 2021 crate built it                           | breaks a fresh clone; follows whatever branch is checked out there; `Cargo.lock` pins no revision                               |
| Git dependency with `rev = "..."` | possible; Cargo fetching it was not tried (**Assumed** to work) | network and read access on first fetch; fetches the whole research repository; pinned                                           |
| Vendored copy in Lattice          | possible                                                        | about 25,000 lines; a new top-level component with its own ADR (`L:agent_docs/architecture-rules.md` section 1); manual updates |
| crates.io                         | not possible: `publish = false`, nothing is released            | the cleanest, later                                                                                                             |

The Git dependency, in `L:app/Cargo.toml`:

```toml
katex-complete = { git = "https://github.com/arewecoding/on-device-autocomplete-research.git", rev = "7eef469a80911931c1859315515ec742ceddcf74" }
```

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

Whether to auto-pair `$` (section 5.4), where the list goes relative to the
preview (section 5.2), and whether to keep the own view plugin (section 2.3).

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

The library is `Apache-2.0 AND MIT`; Lattice bans only AGPL and GPL dependencies
(`L:agent_docs/rust-rules.md` line 63). A distributed binary must carry the
Apache licence text, this project's `NOTICE`, and the KaTeX MIT notice from
`THIRD_PARTY_NOTICES.md` (the tables are generated from KaTeX). The three files
are at the root of this project; a Git or vendored copy does not add them to
Lattice's bundle by itself.

## 7. Memory

Optional, after completion works. `katex-complete-memory` remembers the formulas
of the notes and offers the rest of one while it is typed again. The library's
side is in [the M8 design](rust-memory-design.md); its
[README](../rust/crates/katex-complete-memory/README.md) has the API. Lattice
decides under its own process whether to take it.

### 7.1 Prerequisites

- The completion service of section 2.1. Lattice has not built it.
- **A math region while a formula is typed.** Under Lattice's `$` rule
  (section 5.4) an unclosed `$\int_0` is not math, nor is `$\int_0^\infty $`
  (white space before the closing `$`), and nothing auto-pairs `$`. Memory needs
  a few tokens already typed, so typing a new formula from left to right, its
  main use, would almost never reach it. Lattice needs `$` auto-pairing, or a
  lenient region around the caret for completion only, with the renderer's rule
  unchanged, **before memory is worth turning on** (Q4 below).

### 7.2 Questions for the owner

These are open. The recommendation is not a decision.

| #   | Question                                                                      | Recommendation                                                                                                                               |
| --- | ----------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------- |
| Q1  | Should formula memory be off until the user turns it on?                      | Off. A suggestion can show one note's formula while another is on screen, for example when the screen is shared.                             |
| Q2  | Keep memory across restarts, as a plaintext file per vault, or rebuild it?    | Keep it, with the reconcile step of 7.4. Without a vault scan a session-only memory knows little.                                            |
| Q3  | Show a memory suggestion as ghost text at the caret, or as a row of the list? | Ghost text while typing; list rows on Ctrl+Space.                                                                                            |
| Q4  | Auto-pair `$`, or find a lenient math region around the caret for completion? | Both: auto-pairing for the common case, and a completion-only region, from an unclosed `$` to the caret, white space before the `$` allowed. |

### 7.3 Backend

In `L:app/Cargo.toml`, beside `katex-complete` (section 6.3), and in
`app/backend/Cargo.toml` as `katex-complete-memory.workspace = true`:

```toml
katex-complete-memory = { path = "../../Machine Learning/Tokenizer/projects/katex_autocomplete/rust/crates/katex-complete-memory", features = ["serde"] }

[profile.dev.package.katex-complete-memory]
opt-level = 3
```

The code below was compiled in a scratch crate (edition 2021, Lattice's
`Cargo.lock` versions, its clippy denials, `clippy.toml` and `rustfmt.toml`,
`cargo clippy -- -D warnings` clean), with a copy of `platform/atomic_file.rs`
and `platform/app_paths.rs` and a stand-in for `VaultId`. A test there
remembered a formula, was offered it with `preselect: false`, saved, restored,
reconciled a deleted note, kept a damaged file aside, left a newer file
unchanged and deleted the files.

A new file, `app/backend/src/math_completion/memory.rs`:

```rust
//! The formulas remembered from notes, and the file they are kept in.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::UNIX_EPOCH;

use katex_complete_memory::{
    FormulaId, Memory, MemoryConfig, MemoryProvider, RestoreError, SharedMemory, Snapshot, SnapshotHeader,
};
use serde::{Deserialize, Serialize};

use crate::platform::atomic_file::write_atomically;

/// A note as it was when memory last learned from it.
#[derive(Clone, Serialize, Deserialize)]
struct SeenNote {
    /// The file name in the vault's top folder.
    file: String,
    /// Its modification time, in milliseconds.
    modified: u128,
}

/// The file: the notes by `file_id`, and the snapshot.
#[derive(Serialize, Deserialize)]
struct Saved {
    notes: BTreeMap<String, SeenNote>,
    memory: Snapshot,
}

/// What is read first, so that a newer file is told from a damaged one.
#[derive(Deserialize)]
struct SavedHeader {
    memory: SnapshotHeader,
}

/// The open vault. It has no `Debug`: it holds note names.
struct Vault {
    folder: PathBuf,
    /// `None` when nothing is to be written.
    file: Option<PathBuf>,
    notes: BTreeMap<String, SeenNote>,
}

/// Owns the memory. No vault is open while the setting is off.
#[derive(Default)]
struct State {
    vault: Option<Vault>,
}

/// The formulas of the open vault.
pub struct MathMemory {
    shared: SharedMemory,
    state: Mutex<State>,
}

impl std::fmt::Debug for MathMemory {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // Counts only.
        f.debug_struct("MathMemory").field("shared", &self.shared).finish_non_exhaustive()
    }
}

impl Default for MathMemory {
    fn default() -> Self {
        Self { shared: SharedMemory::new(empty()), state: Mutex::default() }
    }
}

impl MathMemory {
    pub(super) fn provider(&self) -> MemoryProvider {
        self.shared.provider()
    }

    /// Saves the previous vault's memory and takes this one's. Call it only while the setting is
    /// on. `file` is `None` if memory is not to be kept across restarts.
    pub fn open_vault(&self, folder: PathBuf, file: Option<PathBuf>) -> io::Result<()> {
        let mut state = self.state();
        let saved = state.save(&self.shared);
        let (memory, notes, file) = match file {
            Some(file) => load(file),
            None => (empty(), BTreeMap::new(), None),
        };
        self.shared.replace(memory);
        state.vault = Some(Vault { folder, file, notes });
        drop(state);
        self.reconcile(None);
        saved
    }

    /// Learns what one live block holds now. An empty list forgets the block.
    pub fn remember(&self, file_id: &str, file: &str, block_id: &str, formulas: &[String]) {
        let mut state = self.state();
        let Some(vault) = state.vault.as_mut() else { return };
        let origin = format!("{file_id}/{block_id}");
        let formulas = formulas.iter().map(String::as_str);
        self.shared.write(|memory| memory.set_origin(&origin, formulas));
        let modified = modified(&vault.folder.join(file)).unwrap_or(0);
        vault.notes.insert(file_id.to_owned(), SeenNote { file: file.to_owned(), modified });
    }

    /// Notes the new modification time after Lattice itself wrote the note's file.
    pub fn note_written(&self, file_id: &str) {
        let mut state = self.state();
        let Some(vault) = state.vault.as_mut() else { return };
        let Some(seen) = vault.notes.get_mut(file_id) else { return };
        seen.modified = modified(&vault.folder.join(&seen.file)).unwrap_or(0);
    }

    /// Forgets every note whose file is gone or was changed by someone else. `open` is the
    /// `file_id` of the open note, which Lattice may be writing.
    pub fn reconcile(&self, open: Option<&str>) {
        let mut state = self.state();
        let Some(vault) = state.vault.as_mut() else { return };
        // A vault that cannot be reached says nothing about its notes.
        if !vault.folder.is_dir() {
            return;
        }
        let folder = &vault.folder;
        vault.notes.retain(|file_id, seen| {
            open == Some(file_id.as_str()) || modified(&folder.join(&seen.file)) == Some(seen.modified)
        });
        let notes = &vault.notes;
        self.shared.write(|memory| {
            memory
                .retain_origins(|origin| origin.split_once('/').is_some_and(|(file_id, _)| notes.contains_key(file_id)))
        });
    }

    /// The user took a candidate that came from memory.
    pub fn accepted(&self, data: &str) -> bool {
        FormulaId::from_data(data).is_some_and(|id| self.shared.write(|memory| memory.accepted(id)))
    }

    /// Writes the file, if memory is kept. Call it a few seconds after a change and on exit.
    pub fn save(&self) -> io::Result<()> {
        self.state().save(&self.shared)
    }

    /// The setting was turned off: forgets everything, and deletes the files of every vault and
    /// the copies kept of damaged ones.
    pub fn turn_off(&self) -> io::Result<()> {
        let mut state = self.state();
        self.shared.write(Memory::clear);
        let file = state.vault.take().and_then(|vault| vault.file);
        let Some(folder) = file.as_deref().and_then(Path::parent) else { return Ok(()) };
        match fs::remove_dir_all(folder) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl State {
    fn save(&self, shared: &SharedMemory) -> io::Result<()> {
        let Some(Vault { file: Some(file), notes, .. }) = &self.vault else { return Ok(()) };
        let saved = Saved { notes: notes.clone(), memory: shared.read(Memory::snapshot) };
        let bytes = serde_json::to_vec(&saved)?;
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        write_atomically(file, &bytes)?;
        log::info!("math_memory_saved records={}", shared.read(Memory::len));
        Ok(())
    }
}

fn empty() -> Memory {
    Memory::new(MemoryConfig::default())
}

fn modified(path: &Path) -> Option<u128> {
    let time = fs::metadata(path).ok()?.modified().ok()?;
    Some(time.duration_since(UNIX_EPOCH).ok()?.as_millis())
}

type Loaded = (Memory, BTreeMap<String, SeenNote>, Option<PathBuf>);

/// Reads a vault's file. The last value is where to write, or `None` if the file must be left
/// as it is. Errors are logged by kind: a parser's message can quote the file.
fn load(file: PathBuf) -> Loaded {
    let none = || (empty(), BTreeMap::new(), None);
    let bytes = match fs::read(&file) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return (empty(), BTreeMap::new(), Some(file));
        }
        Err(error) => {
            log::warn!("math_memory_load_failed cause={:?}", error.kind());
            return none();
        }
    };
    let header: SavedHeader = match serde_json::from_slice(&bytes) {
        Ok(header) => header,
        Err(error) => return damaged(file, error.classify()),
    };
    match header.memory.check() {
        Ok(()) => {}
        Err(RestoreError::UnsupportedVersion { found }) => {
            // Written by a newer Lattice: neither read nor overwritten.
            log::warn!("math_memory_load_failed cause=newer_version version={found}");
            return none();
        }
        Err(error) => return damaged(file, error),
    }
    let saved: Saved = match serde_json::from_slice(&bytes) {
        Ok(saved) => saved,
        Err(error) => return damaged(file, error.classify()),
    };
    match Memory::restore(saved.memory, MemoryConfig::default()) {
        Ok((memory, _)) => (memory, saved.notes, Some(file)),
        Err(error) => damaged(file, error),
    }
}

/// Keeps a damaged file beside the new one and starts empty.
fn damaged(file: PathBuf, cause: impl std::fmt::Debug) -> Loaded {
    log::warn!("math_memory_load_failed cause={cause:?}");
    let kept = fs::rename(&file, file.with_extension("damaged"));
    (empty(), BTreeMap::new(), kept.is_ok().then_some(file))
}
```

Changes to `math_completion/mod.rs` of section 2.1:

```rust
mod memory;

pub use memory::MathMemory;
pub use types::{CompleteMathRequest, MathCandidate, MathCompletions, MathRange, MathSource, MathTabStop, MathTrigger};

use katex_complete::CandidateSource; // with the other imports

/// Owns the completion engine and the formula memory.
#[derive(Debug)]
pub struct MathCompletionService {
    engine: Engine,
    memory: MathMemory,
}

// In `impl MathCompletionService`, `new` ends so, and `memory` is added.
pub fn new() -> Result<Self, MacroError> {
    let config = EngineConfig::default().with_definitions(Definitions::Refuse);
    let memory = MathMemory::default();
    let engine = Engine::new(config)?.with_provider(Box::new(memory.provider()));
    Ok(Self { engine, memory })
}

/// The formula memory, for the commands that feed it.
pub fn memory(&self) -> &MathMemory {
    &self.memory
}

// `fn candidate` also fills the two new fields.
let source = match found.source {
    CandidateSource::Memory => MathSource::Memory,
    _ => MathSource::BuiltIn,
};
MathCandidate {
    source,
    data: found.data,
    // ... the fields of section 2.1
}
```

In `math_completion/types.rs`, `MathCandidate` gains two fields and loses its
derived `Debug`, which would print the user's text:

```rust
/// Where a candidate comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub enum MathSource {
    /// The completion engine.
    BuiltIn,
    /// A formula remembered from the notes.
    Memory,
}

/// One completion. Its `Debug` is written by hand: the text is the user's.
#[derive(Serialize, specta::Type)]
#[serde(rename_all = "camelCase")]
pub struct MathCandidate {
    // ... the fields of section 2.1
    /// Where it comes from.
    pub source: MathSource,
    /// For a remembered formula, the name to send back on accept.
    pub data: Option<String>,
}

impl std::fmt::Debug for MathCandidate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MathCandidate")
            .field("source", &self.source)
            .field("range", &self.range)
            .finish_non_exhaustive()
    }
}
```

In `platform/app_paths.rs`, since nothing else names files in app data:

```rust
/// `<data_dir>/math-memory/<vault_id>.json`, the formulas remembered for a vault.
pub fn math_memory_file(&self, vault_id: &VaultId) -> PathBuf {
    self.data_dir.join("math-memory").join(format!("{}.json", vault_id.as_str()))
}
```

### 7.4 What Lattice must do

The shell and frontend parts were not compiled or run (**Assumed**).

1. **Setting.** `mathMemory: bool` in `Settings`, default off (Q1), with a
   sentence saying that formulas are copied from notes into memory on this
   device only. While it is off, never call `open_vault`, so nothing is learned.
   Turning it off calls `turn_off`; turning it on calls `open_vault`.
2. **Vault.** Where the vault is set or switched (`vault_change.rs`), after
   `set_vault` has closed the open note, call `note_written` for that note, then
   `open_vault` with the new folder. The file is `math_memory_file` of the
   vault's `VaultId`, or `None` if Q2 is no or the vault has no identity yet.
   One vault's formulas never show in another.
3. **Feeding.** The frontend takes formulas with the editor's own Markdown
   parser, so memory and renderer share one `$` rule, and sends one block at a
   time: when a block loses focus (not on each keystroke, so half-typed formulas
   are not learned), for all text blocks when a note is opened, in idle time,
   and with an empty list when a deferred block delete becomes final. Only live
   blocks: never history or comments. An unfocused block has no editor view; the
   parser runs on its text without one (run on a string). An image's alt text
   is skipped, as the editor skips it (section 5.4).

   `app/src/lib/features/notes/editor/math-formulas.ts`:

   ```ts
   import { noteLanguage } from "./language";

   export function formulas(content: string): string[] {
     const found: string[] = [];
     noteLanguage.parser.parse(content).iterate({
       enter: ({ name, from, to }) => {
         if (name === "Image") return false;
         if (name === "InlineMath") found.push(content.slice(from + 1, to - 1));
         return true;
       },
     });
     return found;
   }
   ```

4. **Commands.** `remember_math { noteId, blockId, formulas }` maps `noteId` to
   the note's `file_id` and file name and calls `remember`; `NotesService` has no
   public method for that yet. `math_accepted { data }` calls `accepted` with a
   memory candidate's `data`. Both are `(async)`: a write can wait.
5. **Reconcile. Required when memory is kept across restarts.** Notes are
   deleted, renamed and synced outside Lattice, and a kept memory would otherwise
   suggest their formulas for good and hold its 50,000 places (nothing is
   evicted). The file holds, per `file_id`, the note's file name and
   modification time, and `reconcile` forgets a note whose file is gone or has
   another time. Its formulas come back when it is opened; a renamed note is so
   forgotten until then.
   - Call `reconcile(open_file_id)` whenever the notes are listed.
   - On opening a note, call `note_written` for the note that was closed, then
     `reconcile(None)`, **then** feed the new note. Feeding first would accept a
     changed file while keeping the origins of blocks removed outside Lattice.
   - Lattice writes a note's file after it has been fed, so without
     `note_written` its own save looks like an outside change. Call it after a
     note is closed, and at exit after `NotesService::shutdown`, before `save`.
     After a crash the open note is forgotten until it is opened again.
6. **Saving.** `save` a few seconds after a change and on exit. The file is
   plaintext, in app data, never in the vault. A damaged file is renamed beside
   it and memory starts empty; a file of a newer version is left alone; both are
   logged by kind only. A "Clear" action calls `turn_off` then `open_vault`.
7. **Logs.** Counts only. Never format candidates, requests, responses,
   snapshots or a `serde_json` error. Release builds abort on a panic, and a
   panic message can quote a formula: check that nothing logs panic payloads
   (**Assumed** that nothing does today).
8. **Editor** (recommendation, Q3). Show an `automatic` candidate with source
   `memory` as ghost text at the caret, not as a list row. CodeMirror has no
   ghost text of its own; it is a widget decoration with `side: 1`. In the
   module below, a ghost replaces the automatic list; Ctrl+Space opens the list,
   where memory rows come below the built-ins. Tab accepts (with no ghost, Tab
   works as in section 5.1), Escape dismisses the ghost before it leaves the
   block, and Enter never accepts it. No ghost appears during composition, stale
   answers are dropped before it, and an accept is one undo step. A candidate's
   range can end after the caret, to replace closers such as the `}{}` of an
   accepted `\frac`, so accepting a ghost ends any open slots.

`app/src/lib/features/notes/editor/math-ghost.ts`:

```ts
// A remembered formula as grey text after the caret.
import { Prec, StateEffect, StateField, type Extension } from "@codemirror/state";
import { Decoration, EditorView, keymap, WidgetType, type Command } from "@codemirror/view";

import type { MathCandidate, MathCompletions, MathTrigger } from "$lib/ipc/bindings";

import { acceptSpec } from "./math-accept";

type Ghost = { shift: number; candidate: MathCandidate; at: number; rest: string };

const setGhost = StateEffect.define<Ghost | null>();

class GhostText extends WidgetType {
  readonly text: string;
  constructor(text: string) {
    super();
    this.text = text;
  }
  override eq(other: GhostText): boolean {
    return other.text === this.text;
  }
  toDOM(): HTMLElement {
    const span = document.createElement("span");
    span.className = "cm-math-ghost";
    span.setAttribute("aria-hidden", "true");
    span.textContent = this.text;
    return span;
  }
}

const ghost = StateField.define<Ghost | null>({
  create: () => null,
  update(value, tr) {
    for (const effect of tr.effects) if (effect.is(setGhost)) return effect.value;
    return tr.docChanged || tr.selection ? null : value;
  },
  provide: (field) =>
    EditorView.decorations.from(field, (value) =>
      value
        ? Decoration.set(
            Decoration.widget({ widget: new GhostText(value.rest), side: 1 }).range(value.at),
          )
        : Decoration.none,
    ),
});

/** True when the ghost was shown, so that no list is opened. */
export function showGhost(
  view: EditorView,
  response: MathCompletions,
  shift: number,
  trigger: MathTrigger,
): boolean {
  const candidate = response.candidates.find((c) => c.source === "memory");
  if (trigger !== "automatic" || !candidate) return false;
  const at = view.state.selection.main.head;
  const typed = view.state.sliceDoc(shift + candidate.range.start, at);
  // Only text that continues what is typed can be drawn after the caret.
  if (!candidate.newText.startsWith(typed)) return false;
  const rest = candidate.newText.slice(typed.length);
  if (!rest) return false;
  view.dispatch({ effects: setGhost.of({ shift, candidate, at, rest }) });
  return true;
}

export function mathGhost(accepted: (candidate: MathCandidate) => void): Extension {
  const take: Command = (view) => {
    const value = view.state.field(ghost);
    if (!value || view.compositionStarted) return false;
    view.dispatch(acceptSpec(value.shift, value.candidate, []));
    accepted(value.candidate);
    return true;
  };
  const dismiss: Command = (view) => {
    if (!view.state.field(ghost) || view.compositionStarted) return false;
    view.dispatch({ effects: setGhost.of(null) });
    return true;
  };
  return [
    ghost,
    Prec.highest(
      keymap.of([
        { key: "Tab", run: take },
        { key: "Escape", run: dismiss },
      ]),
    ),
    EditorView.theme({ ".cm-math-ghost": { opacity: "0.5" } }),
  ];
}
```

In `text-editor.ts`, `mathGhost` goes **before** `mathCompletion`, so that its
Tab comes before the slots' (not compiled, **Assumed**):

```ts
const report = (error: unknown) => this.report(error);
const accepted = ({ data }: MathCandidate) => {
  if (data) commands.mathAccepted(data).catch(report);
};
// in the array that `extensions(doc)` returns
mathGhost(accepted),
mathCompletion({
  complete: (request) => commands.completeMath(request),
  report,
  accepted,
  takeOver: showGhost,
}),
```

9. **Limits.** Lattice has no display math yet, so memory's display-only offers
   do not arise. Without a vault scan memory grows as notes are opened.
   Completion time with memory was not measured in Lattice; on synthetic data it
   can exceed the 1 ms budget at 200 characters, narrowly for an `invoked`
   request and by more when thousands of formulas share a long typed start (M8
   design, section 18).
