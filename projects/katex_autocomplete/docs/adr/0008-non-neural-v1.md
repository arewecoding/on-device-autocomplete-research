# ADR 0008: Non-neural v1 remains the right next product boundary

Status: accepted; the non-neural boundary still holds. The TypeScript
implementation described below is superseded by
[ADR 0009](0009-rust-library.md), which rebuilds the engine in Rust (note added
2026-12-31).

## Context

This project began after broader prose autocomplete experiments showed that a
small local model could achieve tolerable metrics without feeling reliably
useful in an editor. The KaTeX pivot worked because the target language is
finite, structured, and validation-friendly. By the end of Phase 7 we have:

- a versioned KaTeX syntax profile
- a bounded structural analyzer
- deterministic completion and strict validation
- local memory and retrieval
- frozen evaluation fixtures and baseline reports
- standalone CLI and LSP-facing adapters

The question for v1 is whether we should keep pushing toward a neural component
before integration, or treat the current non-neural system as the first real
product boundary.

## Decision

Treat the current standalone engine as a non-neural v1.

- Deterministic completion plus retrieval is the official first implementation
  target.
- Future learned components are optional extensions, not prerequisites for the
  first host integration.
- Integration work should validate this boundary in a real note-taking product
  before we widen the architecture around a model.

## Consequences

### Positive

- The system stays local, inspectable, and easy to debug.
- Suggestion quality is bounded by explicit KaTeX syntax and retrieval evidence,
  which fits the product problem well.
- Integration feedback can tell us where a neural layer would actually help,
  instead of us guessing too early.

### Tradeoffs

- The system will miss some stylistic and longer-range completions a learned
  model might infer.
- Ranking remains mostly heuristic until a later reranker or learned component
  is justified by host-side feedback.
