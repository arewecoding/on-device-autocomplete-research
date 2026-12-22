# KaTeX completion engine (Rust)

The Rust rebuild of the deterministic engine, following
[the Rust engine plan](../docs/rust-engine-plan.md) and
[ADR 0009](../docs/adr/0009-rust-library.md).

| Crate | What it holds |
| --- | --- |
| `crates/katex-catalog` | Tables generated from the pinned KaTeX source |
| `crates/katex-complete` | Lexer, grammar state, checker and completion engine |

More crates (CLI, language server, WASM, Tauri plugin) are added in the
milestones that need them.

## Commands

Run from this folder:

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Crates are not publishable yet: the license and public names are still open.
