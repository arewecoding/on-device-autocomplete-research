# KaTeX Autocomplete

Status: active research and implementation track

## What this project is

This project reframes the autocomplete work around a narrower and more useful
target: single-line KaTeX source completion. The goal is not a general writing
assistant. The goal is a local completion engine that can understand partial
math syntax, reuse prior formulas, and return a few short high-confidence
suggestions.

## Why this exists

The earlier prose-autocomplete experiments taught an important lesson: a small
local language model can look acceptable on paper and still feel poor in an
editor when the task itself is too ambiguous. KaTeX is a better fit because:

- the command language is finite;
- useful completions are short;
- syntax can be validated;
- and personal notation can be retrieved and ranked without sending data away.

## What we considered

- deterministic command and snippet completion;
- note-local and workspace-local formula retrieval;
- n-gram and rule-based ranking;
- a future constrained small Transformer;
- KaTeX version pinning and supported-syntax boundaries;
- standalone LSP and CLI adapters;
- host-neutral contracts so editors can integrate later.

## Current decision

Build the system as an independent TypeScript workspace first. Host integration,
including Sushi, becomes a later adapter problem once the core contracts,
language profile, retrieval system, and evaluation loop are stable.

## Where the implementation lives

- Workspace manifest: [package.json](package.json)
- Phase plan: [docs/implementation-plan.md](docs/implementation-plan.md)
- Standalone Svelte playground plan: [docs/phase-1-implementation-plan.md](docs/phase-1-implementation-plan.md)
- Phase 2A data taxonomy: [docs/data/phase-2a-taxonomy.md](docs/data/phase-2a-taxonomy.md)
- Phase 2A data planning artifacts: [data/phase-2a](data/phase-2a)
- Phase 2B dataset contracts: [docs/data/phase-2b-dataset-contracts.md](docs/data/phase-2b-dataset-contracts.md)
- Phase 2B contract artifacts: [data/phase-2b](data/phase-2b)
- Current phase note: [docs/phases/phase-7-hardening-v1.md](docs/phases/phase-7-hardening-v1.md)
- Standalone playground handoff contract: [docs/standalone-playground-handoff.md](docs/standalone-playground-handoff.md)
- ADRs: [docs/adr/0001-standalone-engine.md](docs/adr/0001-standalone-engine.md), [docs/adr/0002-versioned-katex-profile.md](docs/adr/0002-versioned-katex-profile.md), [docs/adr/0003-bounded-structural-analyzer.md](docs/adr/0003-bounded-structural-analyzer.md), [docs/adr/0004-strict-hypothetical-validation.md](docs/adr/0004-strict-hypothetical-validation.md), [docs/adr/0005-authoritative-records-derived-indexes.md](docs/adr/0005-authoritative-records-derived-indexes.md), [docs/adr/0006-frozen-evaluation-fixtures.md](docs/adr/0006-frozen-evaluation-fixtures.md), [docs/adr/0007-thin-adapter-boundaries.md](docs/adr/0007-thin-adapter-boundaries.md), and [docs/adr/0008-non-neural-v1.md](docs/adr/0008-non-neural-v1.md)

## Canonical demo surface

The canonical demo surface is now the standalone Svelte playground:

- App source: [apps/katex-playground](apps/katex-playground)
- Health and inspect routes:
  - [apps/katex-playground/src/routes/api/health/+server.ts](apps/katex-playground/src/routes/api/health/+server.ts)
  - [apps/katex-playground/src/routes/api/inspect/+server.ts](apps/katex-playground/src/routes/api/inspect/+server.ts)

Useful commands:

- `npm run playground:check`
- `npm run smoke:playground`
- `npm run playground:dev`

The older Python `local_web` playground should now be considered legacy reference material rather than the main proof surface.

## Current adapter surfaces

- CLI package: [packages/katex-completion-cli/src/index.ts](packages/katex-completion-cli/src/index.ts)
- LSP package: [packages/katex-lsp/src/index.ts](packages/katex-lsp/src/index.ts)

The CLI is meant for inspection and debugging. The LSP package currently offers
session/document management plus LSP-shaped completion and diagnostic surfaces,
without binding us to one transport runtime yet.

## V1 decision

The current project decision is to carry the standalone engine forward as a
non-neural v1. That means deterministic completion, validation, retrieval, and
thin adapters are considered sufficient to integrate into a host before we add a
learned reranker or small model layer. The standalone Svelte playground is the
current proof surface for that decision.

## Data planning track

Execution policy: [Cloud execution plan](docs/data/cloud-execution-plan.md).
Develop code and small tests locally; run corpus collection, processing, and
transformer training in Google Colab with durable cloud storage. This is the
default for future data and training work.

The data track starts with Phase 2A, which defines the formula taxonomy and
coverage matrix before any large corpus is collected or generated. Personal
notes remain out of scope for this stage. The checked-in artifacts are:

- [docs/data/phase-2a-taxonomy.md](docs/data/phase-2a-taxonomy.md)
- [data/phase-2a/coverage-matrix.json](data/phase-2a/coverage-matrix.json)
- [data/phase-2a/seed-fixtures.json](data/phase-2a/seed-fixtures.json)

Phase 2B defines the dataset contracts that future ingestion, synthetic
generation, validation, splitting, and replay tooling must follow:

- [docs/data/phase-2b-dataset-contracts.md](docs/data/phase-2b-dataset-contracts.md)
- [data/phase-2b/dataset-contracts.json](data/phase-2b/dataset-contracts.json)
- [data/phase-2b/contract-fixtures.json](data/phase-2b/contract-fixtures.json)
- [data/phase-2b/schemas](data/phase-2b/schemas)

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

## License

Licensed under the [Apache License, Version 2.0](LICENSE). See [NOTICE](NOTICE)
and [third-party notices](THIRD_PARTY_NOTICES.md) for attribution, including
KaTeX (MIT).
