# Phase 2B: dataset contracts and provenance

Phase 2B turns the Phase 2A taxonomy into concrete data contracts. This phase
still does not collect a real corpus. It defines the records that later phases
will produce and validate.

The important idea is boring in the best way: every formula candidate should be
traceable from raw source, through normalization, through validation, into a
split assignment or a clear rejection reason. No mystery meat dataset. Tiny
schema goblin defeated early.

## Goal

Create a public-safe, single-line KaTeX dataset contract layer that supports:

- documentation-derived examples;
- curated fixtures;
- public real formulas;
- synthetic task-generated examples;
- future local-only interaction replay.

Personal notes remain excluded from this phase.

## Contract stages

The data lifecycle is:

1. `raw` — untrusted candidate formula plus source/provenance metadata.
2. `normalized` — cleaned single-line expression with taxonomy labels.
3. `validated` — render/profile/diagnostic/deduplication results attached.
4. `split-assigned` — train/validation/test/evaluation-only assignment.
5. `evaluation-ready` — examples stable enough for fixtures or benchmarks.

## Schema pack

Machine-readable schemas live under
[`data/phase-2b/schemas`](../../data/phase-2b/schemas).

| Schema | Purpose |
| --- | --- |
| `raw-formula-record` | Preserve raw formula text and provenance before cleanup. |
| `normalized-formula-record` | Store the cleaned KaTeX expression plus Phase 2A labels. |
| `validation-result` | Store automated validation, diagnostics, rejection, and dedup signals. |
| `synthetic-generation-task` | Describe provider-neutral LLM/data-generation jobs. |
| `interaction-event` | Reserve a local-only replay format for future evaluation/personalization. |

The TypeScript mirror lives in
[`packages/katex-completion-core/src/dataset-contracts.ts`](../../packages/katex-completion-core/src/dataset-contracts.ts).

## Provenance policy

Every raw formula record must carry:

- source kind;
- source name;
- source URL when available;
- source license;
- extraction method;
- collection date.

Unknown-license or incomplete-provenance records are rejected. Personal/private
content is rejected in the public-safe dataset track.

## Split policy

Allowed splits are:

- `train`;
- `validation`;
- `test`;
- `evaluation-only`.

The leakage key is `structuralFamilyId`. Records that share a structural family
must not be scattered across train/validation/test, because that would let a
model memorize a formula skeleton during training and appear better during
evaluation. `evaluation-only` is reserved for smoke tests, demos, and stable
quality checks. The source kinds reserved for this path must still be declared
source kinds; Phase 2B does not create ad-hoc labels outside the schema
vocabulary.

## Rejection taxonomy

The current rejection reasons are intentionally concrete:

- personal/private content;
- not single-line;
- empty expression;
- unsupported KaTeX command;
- invalid KaTeX;
- exact duplicate;
- structural duplicate;
- unknown source license;
- incomplete provenance;
- too trivial;
- too dense;
- outside taxonomy scope.

This gives future scripts something useful to count. If synthetic generation is
producing too many `unsupported-katex-command` rejections, that tells us the
prompt or command constraints are wrong. If public scraping produces too many
license failures, that source is not usable.

## Future use

All following data phases follow the [cloud execution plan](cloud-execution-plan.md).
Validators and adapters are developed locally using small fixtures; full corpus
jobs run in Colab and persist results to cloud storage. Phase 2C also establishes
the thin Colab bootstrap and resumable fixture-run path needed by ingestion.

Phase 2C should build validators around these contracts:

- schema validation;
- single-line checks;
- supported-command/profile checks;
- KaTeX render checks;
- exact and structural deduplication;
- split-leakage checks using `structuralFamilyId`.

Phase 2D and 2E should then plug real source ingestion and task-driven
synthetic generation into this contract layer.
