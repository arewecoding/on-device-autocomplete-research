# On-Device Autocomplete Research

This repository tracks a real research path rather than a polished single-shot
project. It starts with recurrent-network learning exercises, moves through
general next-word autocomplete experiments, and now focuses on a better-scoped
problem: a standalone KaTeX completion engine that can later plug into notes
apps such as Lattice.

## Repository map

| Area | Purpose | Status |
|---|---|---|
| [projects/rnn_learning/README.md](projects/rnn_learning/README.md) | Educational RNN and LSTM experiments | Historical foundation |
| [projects/wiki_bpe_lstm/README.md](projects/wiki_bpe_lstm/README.md) | From-scratch tokenizer and LSTM baseline | Historical baseline |
| [projects/hybrid_next_word/README.md](projects/hybrid_next_word/README.md) | Hybrid prose autocomplete on note data | Paused after evaluation |
| [projects/katex_autocomplete/README.md](projects/katex_autocomplete/README.md) | Research log and implementation home for the standalone KaTeX engine | Active direction |

## Current direction

The active work is the standalone KaTeX completion engine. Instead of trying to
solve general prose prediction with a tiny local model, we are building a
host-neutral completion library in Rust for KaTeX source. It checks formulas
the way KaTeX does, suggests only what KaTeX would accept, and ships as:

- a Rust library and a command-line tool;
- an optional memory crate, which offers formulas written before;
- a language server, with setups for VS Code, Neovim and Helix;
- a Tauri v2 plugin, for desktop notes apps;
- a WebAssembly npm package, with a browser playground built on it.

Nothing is published to crates.io or npm yet.

A TypeScript prototype came first and stays in the repo for reference. A small
grammar-constrained transformer is the planned next track. The work lives in
[projects/katex_autocomplete/](projects/katex_autocomplete/README.md).

## Why this pivot happened

The general next-word experiments were useful, but they exposed a mismatch
between the problem and the available data. A small local model can produce
reasonable validation metrics and still feel unhelpful in a live editor because
the target is too open-ended. KaTeX is narrower, more structured, and easier to
validate, which makes it a better place to pursue useful on-device completion.

## Reading order

1. Start with [projects/katex_autocomplete/README.md](projects/katex_autocomplete/README.md) for the current problem statement.
2. Continue to [projects/katex_autocomplete/docs/rust-engine-plan.md](projects/katex_autocomplete/docs/rust-engine-plan.md) for the Rust plan and its milestones, and [ADR 0009](projects/katex_autocomplete/docs/adr/0009-rust-library.md) for why it is a Rust library. The older [implementation plan](projects/katex_autocomplete/docs/implementation-plan.md) describes the TypeScript prototype.
3. See [projects/katex_autocomplete/docs/phases/phase-7-hardening-v1.md](projects/katex_autocomplete/docs/phases/phase-7-hardening-v1.md), [projects/katex_autocomplete/docs/adr/0001-standalone-engine.md](projects/katex_autocomplete/docs/adr/0001-standalone-engine.md), [projects/katex_autocomplete/docs/adr/0002-versioned-katex-profile.md](projects/katex_autocomplete/docs/adr/0002-versioned-katex-profile.md), [projects/katex_autocomplete/docs/adr/0003-bounded-structural-analyzer.md](projects/katex_autocomplete/docs/adr/0003-bounded-structural-analyzer.md), [projects/katex_autocomplete/docs/adr/0004-strict-hypothetical-validation.md](projects/katex_autocomplete/docs/adr/0004-strict-hypothetical-validation.md), [projects/katex_autocomplete/docs/adr/0005-authoritative-records-derived-indexes.md](projects/katex_autocomplete/docs/adr/0005-authoritative-records-derived-indexes.md), [projects/katex_autocomplete/docs/adr/0006-frozen-evaluation-fixtures.md](projects/katex_autocomplete/docs/adr/0006-frozen-evaluation-fixtures.md), [projects/katex_autocomplete/docs/adr/0007-thin-adapter-boundaries.md](projects/katex_autocomplete/docs/adr/0007-thin-adapter-boundaries.md), and [projects/katex_autocomplete/docs/adr/0008-non-neural-v1.md](projects/katex_autocomplete/docs/adr/0008-non-neural-v1.md) for the prototype's design decisions.
4. Read the earlier project READMEs if you want the full research trail that led here.

## Key references

- KaTeX docs and source: <https://katex.org/> and <https://github.com/KaTeX/KaTeX>
- Language Server Protocol: <https://microsoft.github.io/language-server-protocol/>
- SQLite FTS5: <https://sqlite.org/fts5.html>
- JetBrains full-line completion paper: <https://arxiv.org/abs/2405.08704>

## Notes

- The KaTeX project in `projects/katex_autocomplete/` is licensed under
  Apache-2.0; see its `LICENSE` and `NOTICE`. The other projects have no
  license yet. The package names are chosen (the `katex-complete` family) but
  not reserved.
- Large datasets, checkpoints, and generated artifacts are excluded where
  appropriate.
- Private note content used during local experiments is not redistributed.
