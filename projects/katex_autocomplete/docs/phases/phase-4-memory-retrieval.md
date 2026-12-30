# Phase 4 Memory And Retrieval

> Describes the TypeScript prototype; the current design is the
> [Rust plan](../rust-engine-plan.md).

Status: completed locally on the `standalone-katex-completion-engine` branch

## Goal

Add typed formula memory, a replaceable reference implementation, and a SQLite
adapter that can rebuild and query hybrid retrieval indexes.

## Delivered in this phase

- Typed memory contracts with privacy, provenance, and usage metadata
- Core normalization and feature-derivation helpers for formula records
- In-memory formula store, retriever, and feedback store
- Hybrid retrieval scoring that combines prefix, lexical, structural, scope,
  and usage signals with transparent score evidence
- SQLite-backed record store and retriever with rebuildable derived indexes
- Tests for CRUD, feedback updates, scope isolation, rebuild behavior, and
  deterministic ranking
- Phase 4 docs and ADR updates

## Decisions made in this phase

- Authoritative records stay minimal and human-owned; indexes are derived and
  rebuildable.
- The core package exposes replaceable in-memory implementations for testing and
  non-persistent hosts.
- SQLite is a Node reference adapter, not a core dependency for browser-safe
  code.

## Explicitly deferred

- Learned ranking
- Acceptance-driven tuning
- Vector retrieval
- LSP and CLI surfaces for the memory system

## Verification run

- `npm.cmd install`
- `npm.cmd run format:check`
- `npm.cmd run lint`
- `npm.cmd run typecheck`
- `npm.cmd test`
- `npm.cmd run build`
