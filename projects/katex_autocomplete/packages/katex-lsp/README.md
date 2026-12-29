# @arewecoding/katex-lsp (legacy)

An early TypeScript prototype: an in-memory session object with LSP-shaped
types. It does not speak JSON-RPC, so no editor can use it. The language server
is now [`rust/crates/katex-lsp`](../../rust/crates/katex-lsp/README.md).

Do not delete it yet: `local_web/bridge.mjs`,
`scripts/smoke-svelte-playground.mjs` and `scripts/smoke-adapters.mjs` still
use it.
