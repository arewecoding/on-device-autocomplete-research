# Docs

This folder is the working documentation set for the standalone KaTeX
completion engine. It keeps the implementation plan, architecture decisions, and
phase notes with the project that they describe.

## Reading order

1. [Implementation plan](implementation-plan.md)
2. [Phase 0 foundation note](phases/phase-0-foundation.md)
3. [Phase 1 language profile note](phases/phase-1-language-profile.md)
4. [ADR 0001: Standalone engine](adr/0001-standalone-engine.md)
5. [ADR 0002: Versioned KaTeX profile](adr/0002-versioned-katex-profile.md)

## Documentation rules

- Every implementation phase gets a short note in `docs/phases/`.
- Durable architectural decisions go in `docs/adr/`.
- Research citations stay attached to the project README or the phase note that
  uses them.
- Host-specific integration details belong in later adapter docs, not in the
  standalone core contracts.
