# ADR 0005: Keep authoritative formula records separate from derived indexes

Status: accepted

## Context

The engine needs to remember formulas and retrieve them quickly, but the source
of truth should remain simple and host-controlled. If ranking features,
tokenization, structural fingerprints, or full-text indexes become part of the
authoritative record format, the storage contract becomes hard to evolve and
harder for hosts to reason about.

## Decision

Keep authoritative formula records minimal and durable, then derive lexical and
structural indexes separately for retrieval.

The core package provides normalization and scoring helpers plus an in-memory
reference implementation. The SQLite package persists the authoritative records,
stores derived features in rebuildable tables, and can reconstruct those tables
from the records.

## Consequences

Positive:

- Hosts own simple records rather than database-shaped artifacts.
- Retrieval features can evolve without rewriting the public record contract.
- SQLite corruption or index drift can be repaired through rebuilds.

Tradeoffs:

- There is more bookkeeping than a single flat table.
- Rebuild logic becomes a first-class responsibility.
- Retrieval scores are only as good as the current derived features.

## References

- SQLite FTS5: <https://sqlite.org/fts5.html>
