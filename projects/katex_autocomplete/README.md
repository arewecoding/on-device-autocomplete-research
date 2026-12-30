# KaTeX Autocomplete

A Rust library that completes KaTeX math while you type. It also tells you what
is open at the cursor and what is wrong in a formula. It knows the grammar, so
it offers only what may stand at the cursor. It runs locally and uses no neural
model. It is not affiliated with the KaTeX project.

Here `katex-complete complete --max 1 'f(x) = \fr'` asks for one suggestion, with
the cursor at the end. The answer is to replace bytes 7 to 10, `\fr`, with
`\frac{}{}` and to offer two tab stops:

```json
{
  "schemaVersion": 1,
  "candidates": [
    {
      "label": "\\frac",
      "filterText": "\\frac",
      "kind": "snippet",
      "source": "catalog",
      "edit": {
        "range": { "start": 7, "end": 10 },
        "newText": "\\frac{}{}"
      },
      "tabStops": [
        { "index": 1, "range": { "start": 6, "end": 6 } },
        { "index": 2, "range": { "start": 8, "end": 8 } }
      ],
      "score": 0.84800005,
      "detail": "fractions",
      "data": null
    }
  ],
  "close": null,
  "replace": { "start": 7, "end": 10 },
  "preselect": true,
  "isIncomplete": true
}
```

## Status

- **Nothing is published** to crates.io or npm. Install from a clone.
- **Package names are chosen but not reserved**: until the first release anyone
  else can still take them.
- The version is 0.1.0, before 1.0: a minor version may break the API.
- It follows **KaTeX 0.19.1**. The command tables are generated from KaTeX, and
  the real KaTeX is used in tests to check the library's answers.

## Use it from

| Host             | What to use                        | Where                                                                                  |
| ---------------- | ---------------------------------- | -------------------------------------------------------------------------------------- |
| Rust             | `katex-complete` library           | [rust/crates/katex-complete](rust/crates/katex-complete/README.md)                     |
| Command line     | `katex-complete` command           | [rust/crates/katex-complete-cli](rust/crates/katex-complete-cli/README.md)             |
| JavaScript (npm) | WASM package with TypeScript types | [packages/katex-complete-wasm](packages/katex-complete-wasm/README.md)                 |
| Editors (LSP)    | `katex-lsp` server                 | [rust/crates/katex-lsp](rust/crates/katex-lsp/README.md), [editors](editors/README.md) |
| Tauri v2 app     | `tauri-plugin-katex-complete`      | [rust/crates/tauri-plugin-katex](rust/crates/tauri-plugin-katex/README.md)             |

## Quick starts

Each starts from a clone. Until the `rust-engine` branch is merged into `main`,
add `-b rust-engine` to the `git clone` command: `main` lacks some of the crates.

```sh
git clone https://github.com/arewecoding/on-device-autocomplete-research
cd on-device-autocomplete-research/projects/katex_autocomplete
```

You need Rust 1.85 or later from rustup (tested with 1.101), and for the npm
package and the playground Node 22.12 or later. On Windows use the MSVC
toolchain from PowerShell: in Git Bash, its own `link.exe` hides the MSVC
linker.

### Rust

From the folder that holds your projects, next to the clone:

```sh
cargo new katex-demo
cd katex-demo
cargo add katex-complete --path ../on-device-autocomplete-research/projects/katex_autocomplete/rust/crates/katex-complete
```

Put this in `src/main.rs`:

```rust
use katex_complete::{CompletionRequest, Engine, EngineConfig};

fn main() -> Result<(), katex_complete::MacroError> {
    let engine = Engine::new(EngineConfig::default())?;

    // The caret is at the end, 10 bytes in.
    let source = r"f(x) = \fr";
    let response = engine.complete(&CompletionRequest::new(source, 10))?;

    // Apply the first candidate. Positions are UTF-8 bytes.
    let edit = &response.candidates[0].edit;
    let mut text = source.to_owned();
    let range = edit.range.start as usize..edit.range.end as usize;
    text.replace_range(range, &edit.new_text);
    println!("{text}");
    Ok(())
}
```

`cargo run` prints `f(x) = \frac{}{}`. Checking, host macros, strictness, your
own suggestion providers and the grammar and token mask are in
[the library's README](rust/crates/katex-complete/README.md).

### Command line

From `rust/`:

```sh
cargo run -q -p katex-complete-cli -- complete 'f(x) = \fr'
cargo run -q -p katex-complete-cli -- analyze '\left( x'
cargo run -q -p katex-complete-cli -- check --display '\begin{aligned} a &= b'
```

Each prints JSON. `check` exits with code 1 when it finds errors, as the third
line does. Positions are UTF-8 bytes unless you pass `--encoding utf16`.
`cargo install --path crates/katex-complete-cli --locked` installs the command.

### JavaScript

This also needs `rustup target add wasm32-unknown-unknown` and
`cargo install wasm-pack --version 0.14.0 --locked`. From
`projects/katex_autocomplete`:

```sh
npm ci
npm run wasm:build
npx tsc -b --force packages/katex-complete-wasm
```

Save this as `demo.mjs` in the same folder and run `node demo.mjs`. It prints
`\alpha`:

```js
import { createEngine } from "katex-complete";
import { initNode } from "katex-complete/node";

await initNode(); // in a browser: await init()
const engine = createEngine();
const source = "\\frac{\\al";
const { candidates } = engine.complete({
  source,
  selection: { start: source.length, end: source.length },
});
console.log(candidates[0].edit.newText);
engine.dispose();
```

Positions are UTF-16 code units, as in JavaScript strings. To try it in a page,
run `npm run playground`, which builds the engine, starts Vite and opens the
browser (normally <http://localhost:5173/>). There is no server API. In the
editor, Tab accepts a suggestion and moves through its tab stops, Enter accepts
only a preselected row or one you moved to with the arrows, Ctrl+Space asks for
suggestions, Ctrl+Enter closes what is open and Escape dismisses the list.

One build warning is expected: wasm-pack says the `target_features` section is
missing (the build strips it).

### Language server

From `rust/`:

```sh
cargo install --path crates/katex-lsp --locked
katex-lsp --version
```

It speaks LSP over stdio and completes and checks math in Markdown and LaTeX.
[editors/README.md](editors/README.md) has the setup for VS Code (a development
extension, tried by hand), Neovim (tested by a headless script, not by hand) and
Helix (a configuration that has not been tried).

### Tauri

In the app's `src-tauri/Cargo.toml`, with the path to your clone:

```toml
tauri-plugin-katex-complete = { path = "../../on-device-autocomplete-research/projects/katex_autocomplete/rust/crates/tauri-plugin-katex" }
```

Register the plugin:

```rust
tauri::Builder::default().plugin(tauri_plugin_katex_complete::init());
```

and grant its commands in a capability: `{ "permissions": ["katex-complete:default"] }`.
It needs Rust 1.92 and tauri 2.13 or later. The JavaScript bindings and the
settings are in
[the plugin's README](rust/crates/tauri-plugin-katex/README.md).

## What it does not do

- It does not render math.
- It does not predict ordinary letters or what a formula is about: after
  `f(x) = ` it offers nothing. That is the room for a later model, which can
  plug in as a candidate provider.
- It is not KaTeX: where the two are known to disagree, the cases are listed in
  [the checker design](docs/rust-checker-design.md).
- The CLI is a debugging tool and is not meant to be published.
- The plugin has not been built for mobile.

## How well it works

<!-- eval:begin -->

On the `test` split of the frozen evaluation set v1, math from SciPy's
docstrings and scikit-learn's user guide (`katex` and formulas written here are
left out of these figures):

| Figure                                                          | Value                |
| --------------------------------------------------------------- | -------------------- |
| Keystrokes saved in a typing simulation (`ksr`)                 | 19.7% (565 formulas) |
| Right command in the first 5, after 2 letters                   | 97.0% (33 cases)     |
| First candidate useful, after 0 to 3 letters of a command       | 57.1% (105 cases)    |
| First candidate useful in `\begin`, `\end`, delimiters, scripts | 41.0% (39 cases)     |
| Offered edits that KaTeX refuses (all strata, both splits)      | 0 of 1,735           |

The engine does not predict ordinary characters, or a command before its `\` is
typed: those cases score zero. Closers come from a slot of their own, which is
right in 84.4% of the closing cases (45). The samples are small and lean to
statistics. All figures, the method and the other strata are in the
[report](rust/fixtures/eval/v1/report.md) and
[how to run it](rust/fixtures/eval/README.md).

<!-- eval:end -->

## Crates

| Crate                                                                     | What it holds                     | Rust | Features        | To be published   |
| ------------------------------------------------------------------------- | --------------------------------- | ---- | --------------- | ----------------- |
| [`katex-complete-catalog`](rust/crates/katex-catalog/README.md)           | Tables generated from KaTeX       | 1.85 | `serde`         | yes               |
| [`katex-complete`](rust/crates/katex-complete/README.md)                  | Lexer, grammar, checker, engine   | 1.85 | `serde`, `host` | yes               |
| [`katex-complete-memory`](rust/crates/katex-complete-memory/README.md)    | Remembered formulas as candidates | 1.85 | `serde`         | yes               |
| [`katex-complete-cli`](rust/crates/katex-complete-cli/README.md)          | The command                       | 1.85 | none            | no                |
| `katex-complete-wasm`                                                     | WebAssembly bindings              | 1.85 | none            | as an npm package |
| [`katex-complete-lsp`](rust/crates/katex-lsp/README.md)                   | Language server                   | 1.85 | none            | yes               |
| [`tauri-plugin-katex-complete`](rust/crates/tauri-plugin-katex/README.md) | Tauri v2 plugin                   | 1.92 | none            | yes               |

`katex-complete-eval`, the benchmark harness, is never published. The other
folders in `packages/` are the earlier TypeScript prototype, kept for reference;
`katex-language-profile` also holds the data extracted from KaTeX that the Rust
tables are generated from.

## Developing

From this folder:

```sh
npm test
npm run typecheck
npm run wasm:parity
npm run lint
npm run format:check
npm run links:check
npm run evalset:check
```

`npm test`, `npm run typecheck`, `npm run build`, `npm run wasm:parity` and the
`playground:*` scripts build the WASM first, so they need Rust and wasm-pack.
`wasm:parity` checks that the native library and the WASM build give the same
answers. Rust commands are in [rust/README.md](rust/README.md), the comparisons
with KaTeX in [rust/oracle/README.md](rust/oracle/README.md).

## Continuous integration

The workflows are in `.github/workflows/` at the repository root:

- `katex-engine-phase0.yml`, on Node 22 and 24: format, lint, the Markdown link
  check, evaluation, profile and oracle checks, the WASM build, type checks,
  tests, build, native and WASM parity, and the playground.
- `katex-rust.yml`, three jobs. `verify`: format, clippy, tests (the memory
  crate's long ignored tests among them), docs, the latency figures, the
  comparisons with KaTeX and the evaluation set. `msrv`: a build and test run on
  Rust 1.85, and a `wasm32` check of the WASM and memory crates on it.
  `lsp-editors`: the headless Neovim smoke test and a type check of the VS Code
  extension.
- `katex-tauri-plugin.yml`: the plugin, which has its own Cargo workspace.
- `katex-release-check.yml`: checks that the packages are ready to publish.
- `katex-release.yml`: publishes, only for a pushed `katex-v*` tag that the
  owner approves ([how to release](docs/releasing.md)).

This describes the workflows in this tree. Changes not yet pushed have not run
on GitHub.

## Read more

- [Changelog](CHANGELOG.md)
- [Docs index](docs/README.md) and [plan and progress](docs/rust-engine-plan.md)
- Designs: [grammar](docs/rust-grammar-design.md),
  [checker](docs/rust-checker-design.md), [engine](docs/rust-engine-design.md),
  [Tauri plugin](docs/rust-tauri-design.md),
  [WASM and playground](docs/rust-wasm-design.md),
  [evaluation and release](docs/rust-release-design.md)
- [Using the library in Lattice](docs/lattice-integration.md)
- [ADR 0009: Rust library](docs/adr/0009-rust-library.md)
- [Research background](docs/research-background.md): the TypeScript prototype,
  the data track and the earlier projects

## License

Licensed under the [Apache License, Version 2.0](LICENSE). See [NOTICE](NOTICE)
and [third-party notices](THIRD_PARTY_NOTICES.md) for attribution, including
KaTeX (MIT). `katex-complete-catalog`, `katex-complete` and the WASM package are
`Apache-2.0 AND MIT`. The evaluation set v1 holds formulas from SciPy,
scikit-learn (both BSD-3-Clause) and KaTeX (MIT), with their license texts in
[its notices](rust/fixtures/eval/v1/NOTICE.md).
