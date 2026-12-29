# KaTeX Autocomplete

A Rust library that completes KaTeX math while you type. It also tells you what
is open at the cursor and what is wrong in a formula. It runs locally and uses
no neural model.

Nothing is published to crates.io or npm yet. Package names are not final.

## What is here

| Part | Where |
| ---- | ----- |
| Core library (lexer, grammar, checker, engine) | [rust/crates/katex-complete](rust/crates/katex-complete) |
| Command-line tool | [rust/crates/katex-complete-cli](rust/crates/katex-complete-cli) |
| Tauri v2 plugin | [rust/crates/tauri-plugin-katex](rust/crates/tauri-plugin-katex/README.md) |
| WASM npm package with TypeScript types | [packages/katex-complete-wasm](packages/katex-complete-wasm/README.md) |
| Browser playground (Svelte) | [apps/katex-playground](apps/katex-playground) |

The library follows KaTeX 0.19.1. Its command tables are generated from KaTeX,
and the real KaTeX is used in tests to check its answers.

The other folders in `packages/` are the earlier TypeScript prototype. They are
kept for reference. `katex-language-profile` also holds the data extracted from
KaTeX that the Rust tables are generated from.

## Try it

You need:

- Node 22.12 or later;
- Rust stable, from rustup (tested with 1.101; on Windows, with the MSVC build
  tools);
- the WASM target: `rustup target add wasm32-unknown-unknown`;
- wasm-pack 0.14.0: `cargo install wasm-pack --version 0.14.0 --locked`.

On Windows, use PowerShell. In Git Bash, its own `link.exe` hides the MSVC
linker.

### Playground

From this folder:

```powershell
npm ci
npm run playground
```

This builds the engine to WASM, builds the package, starts Vite and opens the
page. Vite prints the address, normally <http://localhost:5173/>. The engine
runs in the page; there is no server API. The first build compiles Rust and
takes about a minute. wasm-pack also downloads a tool on its first run.

These warnings are expected and can be ignored:

- wasm-pack: the `target_features` custom section is missing. The build strips
  that section on purpose.
- Vite, on a fresh clone: cannot find `./.svelte-kit/tsconfig.json`.
- npm 11.19, during `npm ci`: install scripts not yet covered by
  `allowScripts`.

In the editor, Tab accepts a suggestion and then moves through its tab stops.
Enter accepts only a preselected row, or one you moved to with the arrows.
Ctrl+Space asks for suggestions. Ctrl+Enter closes what is open. Escape
dismisses the list.

### Command line

From the `rust/` folder:

```powershell
cargo run -q -p katex-complete-cli -- complete '\frac{\al'
cargo run -q -p katex-complete-cli -- analyze '\left( x'
cargo run -q -p katex-complete-cli -- check --display '\begin{aligned} a &= b'
cargo run -q -p katex-complete-cli -- --help
```

Each command prints JSON. `check` exits with code 1 when it finds errors, as the
third line does. The CLI counts positions in UTF-8 bytes unless you pass
`--encoding utf16`.

## Develop

From this folder:

```powershell
npm test
npm run typecheck
npm run wasm:parity
npm run lint
npm run format:check
```

`npm test`, `npm run typecheck`, `npm run build`, `npm run wasm:parity` and the
`playground:*` scripts build the WASM first, so they need Rust and wasm-pack.
`lint`, `format:check`, `eval:check` and `profile:check` do not.
`wasm:parity` checks that the native library and the WASM build give the same
answers. Rust commands are in [rust/README.md](rust/README.md).

## Continuous integration

Three GitHub workflows, in `.github/workflows/` at the repository root:

- `katex-engine-phase0.yml`, on Node 22 and 24: format, lint, evaluation,
  profile and oracle checks, the WASM build, type checks (also against the
  golden files), tests, build, native and WASM parity, and the playground check
  and build.
- `katex-rust.yml`: format, clippy, tests, docs and the comparisons with KaTeX,
  plus a build and test run on Rust 1.85.
- `katex-tauri-plugin.yml`: the Tauri plugin, which has its own Cargo workspace.

## Read more

- [Docs index](docs/README.md)
- [Plan and progress](docs/rust-engine-plan.md)
- Designs: [grammar](docs/rust-grammar-design.md),
  [checker](docs/rust-checker-design.md), [engine](docs/rust-engine-design.md),
  [Tauri plugin](docs/rust-tauri-design.md),
  [WASM and playground](docs/rust-wasm-design.md)
- [Using the library in Lattice](docs/lattice-integration.md)
- [ADR 0009: Rust library](docs/adr/0009-rust-library.md)

## The TypeScript prototype

The project began as a TypeScript workspace with a CLI, an LSP package and a
memory store. Its documents describe that version:

- [Phase plan](docs/implementation-plan.md) and
  [playground plan](docs/phase-1-implementation-plan.md)
- [Phase 7 note](docs/phases/phase-7-hardening-v1.md)
- [Playground handoff contract](docs/standalone-playground-handoff.md)
- ADRs [0001](docs/adr/0001-standalone-engine.md),
  [0002](docs/adr/0002-versioned-katex-profile.md),
  [0003](docs/adr/0003-bounded-structural-analyzer.md),
  [0004](docs/adr/0004-strict-hypothetical-validation.md),
  [0005](docs/adr/0005-authoritative-records-derived-indexes.md),
  [0006](docs/adr/0006-frozen-evaluation-fixtures.md),
  [0007](docs/adr/0007-thin-adapter-boundaries.md) and
  [0008](docs/adr/0008-non-neural-v1.md)

## Data planning track

This track feeds the later transformer work. It is TypeScript and Node.

Execution policy: [Cloud execution plan](docs/data/cloud-execution-plan.md).
Develop code and small tests locally; run corpus collection, processing, and
transformer training in Google Colab with durable cloud storage. This is the
default for future data and training work.

The data track starts with Phase 2A, which defines the formula taxonomy and
coverage matrix before any large corpus is collected or generated. Personal
notes remain out of scope for this stage. The checked-in artifacts are:

- [docs/data/phase-2a-taxonomy.md](docs/data/phase-2a-taxonomy.md)
- [data/phase-2a/coverage-matrix.json](data/phase-2a/coverage-matrix.json)
- [data/phase-2a/seed-fixtures.json](data/phase-2a/seed-fixtures.json)

Phase 2B defines the dataset contracts that future ingestion, synthetic
generation, validation, splitting, and replay tooling must follow:

- [docs/data/phase-2b-dataset-contracts.md](docs/data/phase-2b-dataset-contracts.md)
- [data/phase-2b/dataset-contracts.json](data/phase-2b/dataset-contracts.json)
- [data/phase-2b/contract-fixtures.json](data/phase-2b/contract-fixtures.json)
- [data/phase-2b/schemas](data/phase-2b/schemas)

## Research trail

This project was informed by:

- KaTeX docs and source for the supported syntax boundary:
  <https://katex.org/docs/api> and <https://github.com/KaTeX/KaTeX>
- Language Server Protocol design references:
  <https://microsoft.github.io/language-server-protocol/> and
  <https://github.com/microsoft/vscode-languageserver-node>
- SQLite FTS5 for a future local retrieval layer:
  <https://sqlite.org/fts5.html>
- JetBrains work on local completion systems:
  <https://arxiv.org/abs/2405.08704> and <https://arxiv.org/abs/2402.09230>
- math-language-model and constrained-decoding references considered during the
  research phase:
  <https://arxiv.org/abs/2108.05002>,
  <https://arxiv.org/abs/2403.01632>,
  <https://github.com/ServiceNow/picard>

## Relationship to the earlier projects

The RNN, LSTM, and hybrid prose-autocomplete projects in this repository are not
dead ends. They are the reason this project is scoped the way it is. They showed
where a small local model helps, where it does not, and why retrieval,
validation, and narrow product boundaries matter.

## License

Licensed under the [Apache License, Version 2.0](LICENSE). See [NOTICE](NOTICE)
and [third-party notices](THIRD_PARTY_NOTICES.md) for attribution, including
KaTeX (MIT).
