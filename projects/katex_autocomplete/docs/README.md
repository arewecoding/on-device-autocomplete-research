# Docs

This folder is the working documentation set for the standalone KaTeX
completion engine. It keeps the implementation plan, architecture decisions, and
phase notes with the project that they describe.

## Reading order

For the current direction, start with the
[Rust deterministic engine plan](rust-engine-plan.md): the engine is being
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

For current data and transformer work, first read the
[cloud execution plan](data/cloud-execution-plan.md), which maps Phase 2A–2G
to local development and Colab execution responsibilities.

1. [Implementation plan](implementation-plan.md)
2. [Phase 0 foundation note](phases/phase-0-foundation.md)
3. [Phase 1 language profile note](phases/phase-1-language-profile.md)
4. [Phase 2 analyzer note](phases/phase-2-analyzer.md)
5. [Phase 3 deterministic engine note](phases/phase-3-deterministic-engine.md)
6. [Phase 4 memory and retrieval note](phases/phase-4-memory-retrieval.md)
7. [Phase 5 evaluation note](phases/phase-5-evaluation.md)
8. [Phase 6 CLI and LSP note](phases/phase-6-cli-lsp.md)
9. [Phase 7 hardening and v1 note](phases/phase-7-hardening-v1.md)
10. [Phase 2A data taxonomy](data/phase-2a-taxonomy.md)
11. [Phase 2B dataset contracts](data/phase-2b-dataset-contracts.md)
12. [ADR 0001: Standalone engine](adr/0001-standalone-engine.md)
13. [ADR 0002: Versioned KaTeX profile](adr/0002-versioned-katex-profile.md)
14. [ADR 0003: Bounded structural analyzer](adr/0003-bounded-structural-analyzer.md)
15. [ADR 0004: Strict hypothetical validation](adr/0004-strict-hypothetical-validation.md)
16. [ADR 0005: Authoritative records, derived indexes](adr/0005-authoritative-records-derived-indexes.md)
17. [ADR 0006: Frozen evaluation fixtures](adr/0006-frozen-evaluation-fixtures.md)
18. [ADR 0007: Thin adapter boundaries](adr/0007-thin-adapter-boundaries.md)
19. [ADR 0008: Non-neural v1](adr/0008-non-neural-v1.md)
20. [ADR 0009: Rust library](adr/0009-rust-library.md)

## Documentation rules

- Every implementation phase gets a short note in `docs/phases/`.
- Data planning notes go in `docs/data/` and should point to the
  machine-readable artifacts under `data/`.
- Durable architectural decisions go in `docs/adr/`.
- Research citations stay attached to the project README or the phase note that
  uses them.
- Host-specific integration details belong in later adapter docs, not in the
  standalone core contracts.
