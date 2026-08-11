# ADR 0004: Validate hypothetical edits before showing candidates

Status: accepted

## Context

The first deterministic completion engine can easily generate candidates that
look structurally plausible but still produce invalid KaTeX when inserted into
the real formula. Showing those candidates would make the feature feel noisy and
unsafe, especially before retrieval or learned ranking exists.

## Decision

Validate every emitted candidate by applying its text edit to a hypothetical
copy of the full source and checking that result against the pinned KaTeX
runtime and strict validation policy.

Candidates that fail validation are rejected instead of being shown. The engine
is allowed to abstain when every plausible candidate fails.

## Consequences

Positive:

- The engine establishes a safe quality floor early.
- Later ranking and retrieval layers can build on validated candidates.
- Tests can assert that deterministic suggestions are not only plausible, but
  renderable under the exact shipping policy.

Tradeoffs:

- Completion generation is slightly more expensive because it performs
  hypothetical validation.
- Some otherwise useful partial suggestions are withheld if they cannot produce
  a valid finished formula on their own.
- The deterministic engine is conservative by design and may sacrifice coverage.

## References

- KaTeX API: <https://katex.org/docs/api>
- KaTeX options: <https://katex.org/docs/options>
