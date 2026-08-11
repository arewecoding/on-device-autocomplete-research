# ADR 0006: Use frozen evaluation fixtures and checked-in reports

Status: accepted

## Context

The engine is now capable enough that small behavior changes can look like
improvements when they are really just changes in intuition or cherry-picked
examples. Without stable fixtures, later retrieval and ranking work would drift
toward subjective judgments.

## Decision

Use frozen evaluation fixtures for completion and retrieval, then generate
checked-in reports from those fixtures.

The evaluation layer reports:

- ranking quality such as MRR and recall@k;
- validity and abstention behavior;
- coverage and keystroke savings; and
- retrieval recall against relevant record IDs.

## Consequences

Positive:

- Later phases can compare against a stable baseline.
- Reports remain reproducible and reviewable in Git.
- The project can distinguish precision from coverage explicitly.

Tradeoffs:

- Fixture maintenance becomes a real responsibility.
- Small fixture sets can still miss important real-world cases.
- Human review remains necessary for product-level confidence.
