# Research background

How the project got here: the TypeScript prototype, the data planning track for
the later transformer, the references and the earlier projects. The library
itself is described in the [README](../README.md).

## The TypeScript prototype

The project began as a TypeScript workspace with a CLI, an LSP package and a
memory store. Its documents describe that version:

- [Phase plan](implementation-plan.md) and
  [playground plan](phase-1-implementation-plan.md)
- [Phase 7 note](phases/phase-7-hardening-v1.md)
- [Playground handoff contract](standalone-playground-handoff.md)
- ADRs [0001](adr/0001-standalone-engine.md),
  [0002](adr/0002-versioned-katex-profile.md),
  [0003](adr/0003-bounded-structural-analyzer.md),
  [0004](adr/0004-strict-hypothetical-validation.md),
  [0005](adr/0005-authoritative-records-derived-indexes.md),
  [0006](adr/0006-frozen-evaluation-fixtures.md),
  [0007](adr/0007-thin-adapter-boundaries.md) and
  [0008](adr/0008-non-neural-v1.md)

## Data planning track

This track feeds the later transformer work. It is TypeScript and Node.

Execution policy: [Cloud execution plan](data/cloud-execution-plan.md).
Develop code and small tests locally; run corpus collection, processing, and
transformer training in Google Colab with durable cloud storage. This is the
default for future data and training work.

The data track starts with Phase 2A, which defines the formula taxonomy and
coverage matrix before any large corpus is collected or generated. Personal
notes remain out of scope for this stage. The checked-in artifacts are:

- [data/phase-2a-taxonomy.md](data/phase-2a-taxonomy.md)
- [data/phase-2a/coverage-matrix.json](../data/phase-2a/coverage-matrix.json)
- [data/phase-2a/seed-fixtures.json](../data/phase-2a/seed-fixtures.json)

Phase 2B defines the dataset contracts that future ingestion, synthetic
generation, validation, splitting, and replay tooling must follow:

- [data/phase-2b-dataset-contracts.md](data/phase-2b-dataset-contracts.md)
- [data/phase-2b/dataset-contracts.json](../data/phase-2b/dataset-contracts.json)
- [data/phase-2b/contract-fixtures.json](../data/phase-2b/contract-fixtures.json)
- [data/phase-2b/schemas](../data/phase-2b/schemas)

## Research trail

This project was informed by:

- KaTeX docs and source for the supported syntax boundary:
  <https://katex.org/docs/api> and <https://github.com/KaTeX/KaTeX>
- Language Server Protocol design references:
  <https://microsoft.github.io/language-server-protocol/> and
  <https://github.com/microsoft/vscode-languageserver-node>
- SQLite FTS5 for a future local retrieval layer:
  <https://sqlite.org/fts5.html>
- JetBrains work on local completion systems:
  <https://arxiv.org/abs/2405.08704> and <https://arxiv.org/abs/2402.09230>
- math-language-model and constrained-decoding references considered during the
  research phase:
  <https://arxiv.org/abs/2108.05002>,
  <https://arxiv.org/abs/2403.01632>,
  <https://github.com/ServiceNow/picard>

## Relationship to the earlier projects

The RNN, LSTM, and hybrid prose-autocomplete projects in this repository are not
dead ends. They are the reason this project is scoped the way it is. They showed
where a small local model helps, where it does not, and why retrieval,
validation, and narrow product boundaries matter.
