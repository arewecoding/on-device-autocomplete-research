# Phase 3 Deterministic Engine

> Describes the TypeScript prototype; the current design is the
> [Rust plan](../rust-engine-plan.md).

Status: completed locally on the `standalone-katex-completion-engine` branch

## Goal

Build the first real completion engine: deterministic candidate generation plus
strict validation of every hypothetical edit.

## Delivered in this phase

- Strict KaTeX validator in the core package
- Deterministic completion engine built from the language profile and analyzer
- Safe candidate generation for command prefixes, snippets, environments,
  selection wrapping, and pending scripts
- Deduplication, transparent score evidence, range-safe edits, and abstention
- Tests proving emitted candidates validate or get filtered out
- Public engine exports and Phase 3 docs/ADR updates

## Decisions made in this phase

- Every candidate is validated after applying its edit to a hypothetical formula.
- Invalid candidates are dropped rather than shown with low confidence.
- The deterministic engine prefers short, structural suggestions and may abstain
  when the prefix or context is weak.

## Explicitly deferred

- Memory-backed retrieval and ranking fusion
- Learned candidate generation
- LSP transport
- Host integration work

## Verification run

- `npm.cmd run format:check`
- `npm.cmd run lint`
- `npm.cmd run typecheck`
- `npm.cmd test`
- `npm.cmd run build`
