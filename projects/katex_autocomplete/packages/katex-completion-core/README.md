# @arewecoding/katex-completion-core (legacy)

The first completion engine, written in TypeScript. The engine is now
[`rust/crates/katex-complete`](../../rust/crates/katex-complete/README.md), and
the playground runs it through WASM. Do not add completion features here.

Do not delete it yet. It is still used by:

- the data validation and ingestion tooling, which stays in TypeScript
- the other legacy packages (`katex-lsp`, `katex-completion-cli`,
  `katex-memory-sqlite`)
- `scripts/generate-phase5-report.mjs`, the `scripts/smoke-*.mjs` checks and
  `rust/oracle/build-corpus.mjs`, which reads its sources
- the old playground in `local_web/`
