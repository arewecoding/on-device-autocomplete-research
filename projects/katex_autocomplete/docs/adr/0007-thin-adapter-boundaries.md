# ADR 0007: Thin adapter boundaries

Status: accepted

Note, 2026-12-31: this records the TypeScript adapters. "Sushi" was the planned
host then; the first host is now Lattice ([ADR 0009](0009-rust-library.md)).

## Context

Phase 6 introduces the first host-facing surfaces for the standalone KaTeX
engine: a local CLI and an LSP-oriented adapter. The core engine already owns
the typed contracts, analysis, validation, deterministic completion, and local
memory behavior. We need host surfaces, but we do not want those surfaces to
redefine core behavior or lock the project into one editor stack too early.

## Decision

Keep host adapters thin.

- The CLI delegates analysis, validation, and completion directly to the core
  engine and only adds argument parsing plus output formatting.
- The LSP package owns document lifecycle and LSP-shaped type translation, but
  delegates completion and validation logic to the core engine.
- Adapter packages must enforce host invariants that are outside the core
  contracts, such as the current single-line document restriction for the
  standalone LSP surface.

## Consequences

### Positive

- Core behavior stays testable without an editor runtime.
- Future hosts such as Sushi can reuse the same engine behavior through adapter
  translation rather than custom forks.
- CLI and LSP behavior can evolve independently without destabilizing the core
  ranking and validation logic.

### Tradeoffs

- The current LSP package stops short of a full transport/runtime server.
- Host-specific convenience features need to be layered on top of the adapter
  surface rather than smuggled into the core engine.
