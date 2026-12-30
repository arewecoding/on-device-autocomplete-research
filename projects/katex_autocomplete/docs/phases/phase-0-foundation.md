# Phase 0 Foundation

> Describes the TypeScript prototype; the current design is the
> [Rust plan](../rust-engine-plan.md).

Status: completed locally on the `standalone-katex-completion-engine` branch

## Goal

Reframe the KaTeX work as an independent engine and leave the repository with a
compilable, testable workspace that defines the public contracts before any
language intelligence is implemented.

## Delivered in this phase

- Private npm workspace rooted inside `projects/katex_autocomplete/`
- Five package boundaries for the planned engine, storage, LSP, CLI, and
  language profile
- Strict TypeScript project references and ESM defaults
- Public contract types for completion, analysis, validation, memory,
  retrieval, feedback, scope, and macros
- Contract fixtures for command completion, structural snippets, selection
  replacement, mid-formula edits, memory-backed evidence, and abstention
- ADR documenting why the engine is standalone and host-neutral
- Updated repository and project READMEs that route readers from the research
  trail to the implementation workspace

## Explicitly deferred

- Real KaTeX syntax catalog generation
- Partial-formula analysis
- Completion generation
- SQLite persistence
- LSP behavior
- Host-specific adapters, including Sushi

## Verification target

The workspace should install, type-check, lint, test, and build with only Phase
0 code present.

## Verification run

- `npm.cmd install`
- `npm.cmd run format:check`
- `npm.cmd run lint`
- `npm.cmd run typecheck`
- `npm.cmd test`
- `npm.cmd run build`
