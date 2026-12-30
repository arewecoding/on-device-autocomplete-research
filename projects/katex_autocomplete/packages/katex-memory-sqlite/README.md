# @arewecoding/katex-memory-sqlite (legacy)

A SQLite store for the formula memory of the early TypeScript prototype. Formula
memory is now
[`rust/crates/katex-complete-memory`](../../rust/crates/katex-complete-memory/README.md).
That crate uses no database: your app keeps the formulas.

It has not been deleted: its tests still run with `npm test`.
