# Phase 6: CLI and standalone LSP adapter

> Describes the TypeScript prototype; the current design is the
> [Rust plan](../rust-engine-plan.md).

Status: completed locally on `standalone-katex-completion-engine`

## Goal

Expose the standalone KaTeX engine through two thin adapter surfaces:

- a local CLI for inspection, testing, and debugging
- an LSP-oriented session layer that manages document state without coupling the
  core engine to a specific editor host

## Delivered

- a deterministic CLI with `analyze`, `validate`, `complete`, and `help`
  commands
- JSON and human-readable CLI output modes
- a standalone LSP session with open, update, close, diagnostics, completion,
  and stable capability reporting
- single-line document enforcement at the LSP adapter boundary
- adapter-focused tests for CLI parsing, CLI execution, LSP completions,
  diagnostics, stale-version rejection, and capability stability

## Decisions

- The CLI stays intentionally small and works as a debugging surface over the
  core engine rather than becoming a second product surface.
- The LSP package owns document/session state, while parsing, validation, and
  completion remain inside the core engine.
- The LSP package exports LSP-shaped types and capabilities without depending on
  a concrete editor runtime yet.

## Deferred

- JSON-RPC wiring to `vscode-languageserver` or another transport runtime
- incremental text sync beyond full-document updates
- workspace-wide retrieval, feedback, and persistence orchestration through the
  LSP layer
- richer CLI file loading and replay workflows

## Verification

- `npm.cmd run typecheck`
- `npm.cmd test`
- `npm.cmd run eval:check`
- `npm.cmd run format:check`
- `npm.cmd run lint`
- `npm.cmd run build`

## Notes

- The standalone LSP currently enforces the project invariant of one physical
  line per KaTeX document and reports a dedicated adapter diagnostic when that
  invariant is broken.
- These adapters are designed so Sushi or any future host can integrate by
  translation rather than by forking core logic.
