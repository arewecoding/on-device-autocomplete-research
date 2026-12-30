# KaTeX completion engine (Rust)

The Rust rebuild of the deterministic engine, following
[the Rust engine plan](../docs/rust-engine-plan.md) and
[ADR 0009](../docs/adr/0009-rust-library.md).

| Folder                         | What it holds                                                                                                                                                              |
| ------------------------------ | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `crates/katex-catalog`         | `katex-complete-catalog`: tables from KaTeX                                                                                                                                |
| `crates/katex-complete`        | Lexer, grammar state, checker and completion engine                                                                                                                        |
| `crates/katex-complete-memory` | Optional: remembered formulas as candidates ([README](crates/katex-complete-memory/README.md))                                                                             |
| `crates/katex-complete-cli`    | `katex-complete` command: `complete`, `analyze`, `check`                                                                                                                   |
| `crates/katex-complete-wasm`   | WebAssembly bindings for JavaScript; built by `npm run wasm:build` from the project root                                                                                   |
| `crates/tauri-plugin-katex`    | `tauri-plugin-katex-complete`: Tauri v2 plugin; its own workspace on Rust 1.92 ([README](crates/tauri-plugin-katex/README.md))                                             |
| `crates/katex-complete-eval`   | Benchmark harness `katex-eval`; not published ([evaluation set](fixtures/eval/README.md))                                                                                  |
| `crates/katex-lsp`             | `katex-complete-lsp` (binary `katex-lsp`): language server for Markdown and LaTeX math ([README](crates/katex-lsp/README.md)); setups in [`editors`](../editors/README.md) |

## Commands

Run from this folder:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo doc --workspace --no-deps
cargo test --release -p katex-complete --test mask -- --ignored
cargo bench -p katex-complete
```

The core benches are in `crates/katex-complete/benches/`: `grammar.rs`, with
measured numbers in section 10 of [the design](../docs/rust-grammar-design.md),
and `complete.rs` for the engine's latency. The memory crate has
`benches/recall.rs`. The gates
that compare with KaTeX are npm scripts, run from the project root; see
[oracle/README.md](oracle/README.md). The evaluation set is in
[fixtures/eval](fixtures/eval/README.md), and the packaging lists that
`npm run release:check` compares against are in `release/files/`.

Licensed under Apache-2.0; `katex-complete-catalog` and `katex-complete` are
`Apache-2.0 AND MIT` (see [LICENSE](../LICENSE) and
[the notices](../THIRD_PARTY_NOTICES.md)). Nothing is published: the public
names are chosen but not reserved. [docs/releasing.md](../docs/releasing.md) is the release
guide.
