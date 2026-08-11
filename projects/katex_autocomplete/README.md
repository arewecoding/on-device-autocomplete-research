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
- Current phase note: [docs/phases/phase-7-hardening-v1.md](docs/phases/phase-7-hardening-v1.md)
- ADRs: [docs/adr/0001-standalone-engine.md](docs/adr/0001-standalone-engine.md), [docs/adr/0002-versioned-katex-profile.md](docs/adr/0002-versioned-katex-profile.md), [docs/adr/0003-bounded-structural-analyzer.md](docs/adr/0003-bounded-structural-analyzer.md), [docs/adr/0004-strict-hypothetical-validation.md](docs/adr/0004-strict-hypothetical-validation.md), [docs/adr/0005-authoritative-records-derived-indexes.md](docs/adr/0005-authoritative-records-derived-indexes.md), [docs/adr/0006-frozen-evaluation-fixtures.md](docs/adr/0006-frozen-evaluation-fixtures.md), [docs/adr/0007-thin-adapter-boundaries.md](docs/adr/0007-thin-adapter-boundaries.md), and [docs/adr/0008-non-neural-v1.md](docs/adr/0008-non-neural-v1.md)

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
learned reranker or small model layer.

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
