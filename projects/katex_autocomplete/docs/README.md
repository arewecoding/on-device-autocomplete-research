# Docs

This folder is the working documentation set for the standalone KaTeX
completion engine. It keeps the implementation plan, architecture decisions, and
phase notes with the project that they describe.

## Reading order

For the current direction, start with the
[Rust deterministic engine plan](rust-engine-plan.md): the engine has been
rebuilt as a Rust library (crate, npm/WASM, LSP, Tauri plugin) that later
becomes the grammar layer for the transformer track. Its designs, by milestone,
are [M2 grammar](rust-grammar-design.md), [M3 checker](rust-checker-design.md),
[M4 engine](rust-engine-design.md),
[M5 KaTeX 0.19.1 and Tauri plugin](rust-tauri-design.md),
[M6 WASM, npm package and playground](rust-wasm-design.md),
[M7 language server](rust-lsp-design.md),
[M8 remembered formulas](rust-memory-design.md) and
[M9 evaluation set, docs and release readiness](rust-release-design.md). To
use the library in
Lattice, read [the integration guide](lattice-integration.md).

For users and the owner: the [project README](../README.md), the
[editor setups](../editors/README.md), the
[evaluation set](../rust/fixtures/eval/README.md), the
[release guide](releasing.md) and the [changelog](../CHANGELOG.md). For
contributors: the [Rust workspace](../rust/README.md) and the
[comparisons with KaTeX](../rust/oracle/README.md).

For current data and transformer work, first read the
[cloud execution plan](data/cloud-execution-plan.md), which maps Phase 2A–2G
to local development and Colab execution responsibilities, and the
[research background](research-background.md).

## Data planning

- [Phase 2A data taxonomy](data/phase-2a-taxonomy.md)
- [Phase 2B dataset contracts](data/phase-2b-dataset-contracts.md)

## Decisions

- [ADR 0001: Standalone engine](adr/0001-standalone-engine.md)
- [ADR 0002: Versioned KaTeX profile](adr/0002-versioned-katex-profile.md)
- [ADR 0003: Bounded structural analyzer](adr/0003-bounded-structural-analyzer.md)
- [ADR 0004: Strict hypothetical validation](adr/0004-strict-hypothetical-validation.md)
- [ADR 0005: Authoritative records, derived indexes](adr/0005-authoritative-records-derived-indexes.md)
- [ADR 0006: Frozen evaluation fixtures](adr/0006-frozen-evaluation-fixtures.md)
- [ADR 0007: Thin adapter boundaries](adr/0007-thin-adapter-boundaries.md)
- [ADR 0008: Non-neural v1](adr/0008-non-neural-v1.md)
- [ADR 0009: Rust library](adr/0009-rust-library.md)

## TypeScript prototype (legacy)

These describe the earlier TypeScript version, kept for reference.

1. [Implementation plan](implementation-plan.md)
2. [Playground plan](phase-1-implementation-plan.md)
3. [Playground handoff contract](standalone-playground-handoff.md)
4. [Phase 0 foundation note](phases/phase-0-foundation.md)
5. [Phase 1 language profile note](phases/phase-1-language-profile.md)
6. [Phase 2 analyzer note](phases/phase-2-analyzer.md)
7. [Phase 3 deterministic engine note](phases/phase-3-deterministic-engine.md)
8. [Phase 4 memory and retrieval note](phases/phase-4-memory-retrieval.md)
9. [Phase 5 evaluation note](phases/phase-5-evaluation.md)
10. [Phase 6 CLI and LSP note](phases/phase-6-cli-lsp.md)
11. [Phase 7 hardening and v1 note](phases/phase-7-hardening-v1.md)

## Documentation rules

- Every implementation phase gets a short note in `docs/phases/`.
- Data planning notes go in `docs/data/` and should point to the
  machine-readable artifacts under `data/`.
- Durable architectural decisions go in `docs/adr/`.
- Research citations stay attached to the project README or the phase note that
  uses them.
- Host-specific integration details belong in later adapter docs, not in the
  standalone core contracts.
