# Phase 2 Analyzer

> Describes the TypeScript prototype; the current design is the
> [Rust plan](../rust-engine-plan.md).

Status: completed locally on the `standalone-katex-completion-engine` branch

## Goal

Add a tolerant partial-formula analyzer that can describe unfinished KaTeX
source around the caret without trying to become a full TeX parser.

## Delivered in this phase

- Bounded analyzer implementation in the core package
- Replacement-range detection for commands, tokens, and explicit selections
- Tracking for command prefixes, group stack, environments, row index, mode,
  pending scripts, and argument expectations
- Windowed scanning with explicit truncation metadata for oversized sources
- Tests for nested arguments, scripts, malformed input, environments,
  mid-formula edits, Unicode offsets, and length bounds
- Public analyzer exports and docs describing the scanner boundary

## Decisions made in this phase

- The analyzer is a linear structural scanner, not a TeX parser.
- It tolerates malformed and incomplete source instead of rejecting it.
- It uses UTF-16 code-unit offsets because the engine and future LSP must match
  editor selection semantics.

## Explicitly deferred

- Candidate generation and ranking
- Strict final KaTeX validation during completion
- Memory-backed retrieval
- LSP request handling

## Verification run

- `npm.cmd run format:check`
- `npm.cmd run lint`
- `npm.cmd run typecheck`
- `npm.cmd test`
- `npm.cmd run build`
