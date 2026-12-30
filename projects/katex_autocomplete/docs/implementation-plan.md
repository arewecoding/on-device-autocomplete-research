# Standalone KaTeX Completion Engine

> Describes the TypeScript prototype; the current design is the
> [Rust plan](rust-engine-plan.md). "Sushi" below was the planned host then; the
> first host is now Lattice (note added 2026-12-31).

Status: historical (was the active plan for the TypeScript prototype)

This plan describes the engine foundation. Subsequent data collection and
transformer work follow the [cloud execution plan](data/cloud-execution-plan.md):
local development, Google Colab compute, and persistent cloud artifact storage.

## Summary

Build a complete non-neural KaTeX autocomplete engine as an independent
TypeScript workspace. Sushi remains a future adapter, not the implementation
target for this branch.

## Package map

- `@arewecoding/katex-language-profile`: versioned KaTeX syntax catalog
- `@arewecoding/katex-completion-core`: contracts, analysis, validation, and
  deterministic completion engine
- `@arewecoding/katex-memory-sqlite`: SQLite-backed memory and retrieval adapter
- `@arewecoding/katex-lsp`: standalone LSP adapter for `.katex` documents
- `@arewecoding/katex-completion-cli`: local CLI for inspection, testing, and
  debugging

## Phase sequence

1. Phase 0: workspace foundation, contracts, fixtures, docs, and tests
2. Phase 1: versioned KaTeX language profile
3. Phase 2: tolerant partial-formula analyzer
4. Phase 3: deterministic completion and strict validation
5. Phase 4: typed memory, SQLite storage, and hybrid retrieval
6. Phase 5: evaluation and quality reporting
7. Phase 6: CLI and standalone LSP adapter
8. Phase 7: hardening, final docs, and non-neural v1 decision

## Invariants fixed in Phase 0

- TypeScript and ESM are the default across the workspace.
- Public contracts use UTF-16 offsets and one physical source line.
- All packages remain private while the repository is unlicensed.
- Host applications own documents and decide when formulas are persisted.
- Custom macros are host-provided, bounded, immutable, and request scoped.
- Retrieval and storage are replaceable interfaces, not hardcoded infrastructure.

## Primary references

- KaTeX repository and documentation: <https://katex.org/> and
  <https://github.com/KaTeX/KaTeX>
- Language Server Protocol: <https://microsoft.github.io/language-server-protocol/>
- `vscode-languageserver` reference implementation:
  <https://github.com/microsoft/vscode-languageserver-node>
- SQLite FTS5 documentation: <https://sqlite.org/fts5.html>
