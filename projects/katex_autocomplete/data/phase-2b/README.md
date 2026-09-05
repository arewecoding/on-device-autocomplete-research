# Phase 2B dataset contracts

Phase 2B defines the contract layer for future KaTeX autocomplete datasets.
It does not collect a corpus yet. It gives every later ingestion, generation,
validation, split, and evaluation script one shared vocabulary.

## Files

- `dataset-contracts.json` lists the schema pack, split policy, provenance
  policy, rejection taxonomy, and phase acceptance criteria.
- `contract-fixtures.json` contains one small representative fixture for each
  schema family.
- `schemas/*.schema.json` are closed JSON Schema contracts for:
  - raw formula records;
  - normalized formula records;
  - validation results;
  - synthetic generation tasks;
  - future local-only interaction events.

## Scope

- Single-line KaTeX only.
- Personal notes are excluded.
- LLM-generated examples, public formulas, and documentation-derived examples
  must pass automated validation before becoming dataset records.
- Future personal/local memory uses a separate local-only path and should not
  be mixed into the public-safe corpus by accident.

## Why this exists

Phase 2A tells us what coverage we want. Phase 2B tells us how examples must be
represented so future tooling can safely answer:

- Where did this formula come from?
- Is it valid KaTeX?
- Which taxonomy buckets does it cover?
- Why was it accepted or rejected?
- Can it enter train/validation/test without leakage?
- Can this interaction event be replayed later without exposing private text?
