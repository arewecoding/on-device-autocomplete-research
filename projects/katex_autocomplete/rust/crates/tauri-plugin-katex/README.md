# tauri-plugin-katex

A Tauri v2 plugin for grammar-aware KaTeX completion, analysis and checking. It
wraps `katex-complete`; the commands do no I/O. It needs Rust 1.92 and tauri
2.13 or later. It is not published.

The crate is a Cargo workspace of its own, so run `cargo` in this folder, not in
`rust/`. Mobile has not been built.

## Setup

In the app's `Cargo.toml`, with a path to this folder:

```toml
tauri-plugin-katex = { path = ".../rust/crates/tauri-plugin-katex" }
```

Register it, with the settings the app needs:

```rust
use tauri_plugin_katex::katex_complete::{Definitions, Macro};

tauri::Builder::default().plugin(
    tauri_plugin_katex::Builder::new()
        .definitions(Definitions::Refuse)
        .macros(vec![Macro::new(r"\RR", r"\mathbb{R}")])
        .build(),
);
```

`tauri_plugin_katex::init()` is the same with KaTeX's own settings. `Builder`
also has `strictness` and `provider`. A macro that cannot be compiled fails the
app's startup.

Set the app's macros in the builder. A request may carry `macros` too, but then
a grammar is compiled on every call.

Grant the commands in a capability:

```json
{ "permissions": ["katex:default"] }
```

## JavaScript

Build the package with `npm ci && npm run build`, and add this folder to the
app as a dependency. Its name is `tauri-plugin-katex-api` until the public
names are chosen.

```ts
import { complete } from "tauri-plugin-katex-api";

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

`tests/golden/` holds one response of each kind, and `golden.ts`, the same JSON
as typed literals. After a deliberate change, run `UPDATE_GOLDEN=1 cargo test`,
then `npx tsc -p tsconfig.golden.json`, which checks the hand-written types of
`guest-js` against them. Only the values that the golden files hold are checked.
In PowerShell, set the variable with `$env:UPDATE_GOLDEN = "1"`, and remove it
afterwards with `Remove-Item Env:UPDATE_GOLDEN`.

The build writes the files in `permissions/`, and CI compares them with the
committed ones. Commit them as written; do not run prettier on them.

### Check in a real app

The mock tests cannot show that `katex:default` grants access, so it is checked
by hand, in a throwaway app outside the repository that calls the commands.

- 2026-12-28, Windows 11, tauri 2.13.1, WebView2: passed. With a capability
  that held only `katex:default`, a page called `complete`, `analyze` and
  `check` through the built `guest-js` and got their responses, with UTF-16
  positions. An unknown field was refused with Tauri's string, and a bad macro
  with `{ code, message }`.
