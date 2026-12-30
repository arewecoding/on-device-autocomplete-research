# tauri-plugin-katex-complete

A Tauri v2 plugin for grammar-aware KaTeX completion, analysis and checking. It
wraps `katex-complete`; the commands do no I/O. It needs Rust 1.92 and tauri
2.13 or later. It is not published. It is not affiliated with the KaTeX
project.

The crate is a Cargo workspace of its own, so run `cargo` in this folder, not in
`rust/`. Mobile has not been built.

## Setup

In the app's `Cargo.toml`, with a path to this folder:

```toml
tauri-plugin-katex-complete = { path = ".../rust/crates/tauri-plugin-katex" }
```

After the first release on crates.io, the registry form will take its place. It
does not work yet:

```toml
tauri-plugin-katex-complete = "0.1"
```

Register it, with the settings the app needs:

```rust
use tauri_plugin_katex_complete::katex_complete::{Definitions, Macro};

tauri::Builder::default().plugin(
    tauri_plugin_katex_complete::Builder::new()
        .definitions(Definitions::Refuse)
        .macros(vec![Macro::new(r"\RR", r"\mathbb{R}")])
        .build(),
);
```

`tauri_plugin_katex_complete::init()` is the same with KaTeX's own settings. `Builder`
also has `strictness` and `provider`. A macro that cannot be compiled fails the
app's startup.

Set the app's macros in the builder. A request may carry `macros` too, but then
a grammar is compiled on every call.

### Remembered formulas

[`katex-complete-memory`](https://github.com/arewecoding/on-device-autocomplete-research/blob/main/projects/katex_autocomplete/rust/crates/katex-complete-memory/README.md) plugs in with
`provider`; the plugin needs no other change. Depend on it by path
(`features = ["serde"]` to save it). The app keeps a clone of the memory and
feeds it through commands of its own:

```rust
use katex_complete_memory::{FormulaId, Memory, MemoryConfig, SharedMemory};

/// What one block of a note holds now.
#[tauri::command]
fn remember_math(memory: tauri::State<'_, SharedMemory>, origin: String, formulas: Vec<String>) {
    memory.write(|m| m.set_origin(&origin, formulas.iter().map(String::as_str)));
}

/// The user took a candidate; `data` is the candidate's own.
#[tauri::command]
fn math_accepted(memory: tauri::State<'_, SharedMemory>, data: String) {
    if let Some(id) = FormulaId::from_data(&data) {
        memory.write(|m| m.accepted(id));
    }
}

pub fn with_math<R: tauri::Runtime>(app: tauri::Builder<R>) -> tauri::Builder<R> {
    let memory = SharedMemory::new(Memory::new(MemoryConfig::default()));
    let katex = tauri_plugin_katex_complete::Builder::new()
        .provider(Box::new(memory.provider()))
        .build();
    app.plugin(katex)
        .manage(memory)
        .invoke_handler(tauri::generate_handler![remember_math, math_accepted])
}
```

A response's candidate then has `source: "memory"` and `data` to send to
`math_accepted`. `invoke_handler` replaces the app's handler, so list these
commands in the app's own. Never log responses: they hold the formulas.

Grant the commands in a capability:

```json
{ "permissions": ["katex-complete:default"] }
```

## JavaScript

Build the package with `npm ci && npm run build`, and add this folder to the
app as a dependency. Its name is `tauri-plugin-katex-complete-api`.

```ts
import { complete } from "tauri-plugin-katex-complete-api";

const source = String.raw`\al`;
const response = await complete({
  source,
  selection: { start: source.length, end: source.length },
});
```

| Function   | Request                                                                                                         | Response             |
| ---------- | --------------------------------------------------------------------------------------------------------------- | -------------------- |
| `complete` | `source`, `selection`, `encoding?`, `mode?`, `trigger?`, `maxCandidates?` (5 by default, at most 50), `macros?` | `CompletionResponse` |
| `analyze`  | `source`, `cursor`, `encoding?`, `mode?`, `macros?`                                                             | `AnalysisReport`     |
| `check`    | `source`, `encoding?`, `mode?`, `macros?`                                                                       | `CheckResult`        |

Positions are UTF-16 code units, as in JavaScript strings, unless `encoding` is
`"utf8"`. `mode` is `"inline"` unless it says `"display"`. An unknown field of a
request is refused (inside `selection` and `macros` it is ignored).

A rejection is a `KatexError`, `{ code: "invalidMacro", message }`, for a macro
of the request that cannot be compiled, or a plain string from Tauri, for
arguments it cannot read and for a missing permission.

## Tests

`cargo test`. The IPC tests use Tauri's mock runtime, which is unstable, so a
tauri update may break them.

`tests/acl.rs` checks the permission. It builds the plugin's ACL manifest from
the permission files the build script lists, resolves a capability with the
function Tauri's build uses, and calls the commands over the mock IPC.
`katex-complete:default` allows `complete`, `analyze` and `check` and nothing
else; a capability without it is refused all three. It also checks the command
names that `guest-js` calls.

`tests/golden/` holds one response of each kind, and `golden.ts`, the same JSON
as typed literals. After a deliberate change, run `UPDATE_GOLDEN=1 cargo test`,
then `npx tsc -p tsconfig.golden.json`, which checks the hand-written types of
`guest-js` against them. Only the values that the golden files hold are checked.
In PowerShell, set the variable with `$env:UPDATE_GOLDEN = "1"`, and remove it
afterwards with `Remove-Item Env:UPDATE_GOLDEN`.

The build writes the files in `permissions/`, and CI compares them with the
committed ones. Commit them as written; do not run prettier on them.

### Check in a real app

The mock tests run neither `tauri-build` nor a `WebView`, so a pass in a
throwaway app outside the repository is still worth doing by hand. It has not
been done since the plugin was renamed. It should check that:

- an app whose capability holds only `katex-complete:default` builds;
- a page calls `complete`, `analyze` and `check` through the built `guest-js`;
- `document.execCommand("insertText")` keeps native undo in WebView2.

The invoke round trip has not been timed.

The one pass so far was on 2026-12-28 (Windows 11, tauri 2.13.1, WebView2),
under the plugin's old name: with a capability that held only `katex:default`,
a page called the three commands through `guest-js` and got their responses,
with UTF-16 positions. An unknown field was refused with Tauri's string, and a
bad macro with `{ code, message }`.
