# Phase 1 Language Profile

> Describes the TypeScript prototype; the current design is the
> [Rust plan](../rust-engine-plan.md).

Status: completed locally on the `standalone-katex-completion-engine` branch

## Goal

Turn the placeholder profile package into a versioned, checked-in source of
truth for the exact KaTeX subset supported by the standalone engine.

## Delivered in this phase

- Pinned KaTeX runtime dependency at `0.17.0` (moved to `0.19.1` in
  [M5](../rust-tauri-design.md))
- Curated checked-in source catalog with provenance URLs, completion metadata,
  safety classification, snippet signatures, and examples
- Deterministic profile generator with a stable checksum and drift-check mode
- Public validation policy for strict, trust-disabled rendering
- Checked-in generated profile module exported by the profile package
- Tests proving enabled examples render under the pinned runtime and blocked
  entries carry explicit reasons
- Support for safe one-line `matrix`, `cases`, and `aligned` environments

## Decisions made in this phase

- The profile is curated from public KaTeX sources and docs instead of scraping
  or relying on private runtime internals.
- The engine treats the profile as a versioned artifact with provenance and a
  reproducible checksum.
- Commands requiring `trust: true` are explicitly blocked in v1 rather than
  silently omitted.

## Explicitly deferred

- Partial-formula state analysis
- Completion generation and ranking
- Persistent macro definitions
- SQLite-backed retrieval
- Host integrations and editor adapters

## Verification run

- `npm.cmd install`
- `npm.cmd run format:check`
- `npm.cmd run lint`
- `npm.cmd run typecheck`
- `npm.cmd test`
- `npm.cmd run build`
