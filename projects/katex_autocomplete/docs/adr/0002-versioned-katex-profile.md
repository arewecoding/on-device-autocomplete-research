# ADR 0002: Use a versioned, curated KaTeX language profile

Status: accepted

## Context

The standalone engine needs one exact answer to a deceptively simple question:
"What KaTeX syntax do we support and how should it be completed?"

There are a few ways to answer that:

- infer behavior directly from live KaTeX runtime internals;
- maintain an ad hoc list in completion code;
- or keep a versioned profile artifact that records syntax, examples, safety
  policy, and provenance.

The first option is brittle because it leans on implementation details outside
  the public API. The second option quickly spreads syntax knowledge across
  multiple packages and makes upgrades hard to audit.

## Decision

Use a curated, versioned KaTeX language profile as the single source of truth.
The profile is:

- pinned to KaTeX `0.19.1`;
- sourced from public KaTeX docs and repository URLs recorded in provenance;
- generated deterministically from checked-in source data;
- validated against the pinned runtime with `throwOnError: true`,
  `trust: false`, and bounded size/expansion limits; and
- checked into the repository as a reproducible artifact with a checksum.

## Consequences

Positive:

- The completion engine can reason from a stable syntax catalog.
- KaTeX upgrades become explicit decisions with detectable drift.
- Safety-sensitive commands are documented as blocked, not forgotten.
- Tests can verify examples against the exact policy we intend to ship.

Tradeoffs:

- The profile requires deliberate curation work.
- We must regenerate and review the artifact when the source catalog changes.
- The profile covers only the supported subset, not every LaTeX feature people
  might expect.

## References

- KaTeX API: <https://katex.org/docs/api>
- KaTeX options: <https://katex.org/docs/options>
- KaTeX support table: <https://katex.org/docs/support_table.html>
- KaTeX repository: <https://github.com/KaTeX/KaTeX>
