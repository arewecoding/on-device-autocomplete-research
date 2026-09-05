# Phase 2A: Formula taxonomy and coverage matrix

Status: active dataset-planning foundation

## Goal

Phase 2A defines what “good coverage” means before we collect, scrape, generate,
or train on formulas. The output is a map, not the dataset itself.

The immediate goal is to support a future KaTeX formula suggestion system where:

- deterministic completion remains responsible for exact commands, snippets, and
  validation;
- retrieval can later surface repeated formula patterns from a note or workspace;
- a neural model can later learn plausible formula continuations from a validated
  corpus; and
- all of those providers can be evaluated against the same taxonomy.

## Scope

Included:

- single-line KaTeX source only;
- non-personal data planning;
- math and note-taking formulas likely to matter for algebra, calculus, linear
  algebra, probability/statistics, ML notation, discrete math, and physics-style
  notes;
- completion situations such as command prefixes, ambiguous dropdowns,
  structure snippets, script continuations, formula continuations, retrieval
  repetition, and invalid/incomplete diagnostics.

Excluded for now:

- personal note ingestion;
- online learning;
- LLM-generated formulas;
- scraping or downloading external corpora;
- multi-line display math as a training target;
- fuzzy spelling correction and semantic reranking.

## Coverage buckets

The machine-readable source of truth is
[coverage-matrix.json](../../data/phase-2a/coverage-matrix.json).

It defines five main dimensions.

### 1. Domain buckets

These answer: “What kind of math does this formula belong to?”

- algebra
- calculus
- linear algebra
- probability/statistics
- machine learning and optimization
- discrete math and logic
- physics-style notation
- general note-taking fragments

The point is not to make perfect textbook categories. The point is to avoid
accidentally building a dataset that is 70% calculus because those examples were
easy to find.

### 2. Command families

These answer: “Which KaTeX command surface does this formula exercise?”

- lowercase Greek letters
- uppercase Greek letters
- relations and comparisons
- operators
- arrows and mappings
- structural commands such as fractions and roots
- script forms
- delimiters and grouping
- styling/text commands
- single-line environments

This keeps command completion honest. For example, `\e` must not only remember
`\epsilon`; it should also leave room for other valid candidates such as `\eta`
and any supported command family member with that prefix.

### 3. Structural patterns

These answer: “What shape does the formula have?”

- symbol-only expression
- binary relation
- fraction
- root
- scripted symbol
- large operator
- function-like expression
- vector or matrix expression
- set or logic expression
- styled identifier

This matters because a model that gets the exact variable wrong may still be
useful if it predicts the right formula skeleton. It also gives us the basis for
graded evaluation later:

- level 0: valid supported KaTeX;
- level 1: correct structure;
- level 2: correct structure plus important identifiers/operators;
- level 3: normalized exact match.

### 4. Completion task types

These answer: “What product behavior does this example train or evaluate?”

- command-prefix completion;
- ambiguous short-prefix dropdown;
- structural snippet completion;
- script continuation;
- formula continuation;
- retrieval-style repetition;
- invalid or incomplete diagnostic cases.

This separation is important. Deterministic completion and ML suggestion should
not be judged by the same yardstick. `\sq` should be a deterministic command
completion problem; “what formula usually comes after this loss definition?”
should eventually become a retrieval or model-ranking problem.

### 5. Complexity levels

These answer: “How hard is this formula?”

- level 1: atomic command, symbol, or placeholder;
- level 2: simple expression;
- level 3: composed expression;
- level 4: dense but still single-line expression.

The first real dataset should include all levels, but evaluation should report
them separately. If a model only works on level 1 and 2, we should see that
clearly instead of hiding it behind one average score.

## Initial source-mix hypothesis

The proposed starting mix is:

- 40% public real formulas;
- 20% documentation-derived examples;
- 25% synthetic task-generated examples;
- 15% curated hand fixtures.

This is a hypothesis, not a rule. Phase 2G should run ablations such as real-only,
real plus docs, real plus synthetic, and the full mix.

Documentation-derived examples are special: they are both data and coverage
evidence. Even if they are only 20% of the training mix, supported KaTeX command
families still need explicit coverage.

## Validation gates

Future dataset records should pass automated filters before they are eligible for
training or evaluation:

- schema-valid record format;
- single-line only;
- supported commands under the pinned local KaTeX profile;
- KaTeX-render-valid when the record is intended to be valid;
- explicit invalid labels for diagnostic records;
- exact deduplication;
- structural deduplication;
- coverage-bucket assignment;
- leakage grouping so related formula families do not split across train and
  evaluation sets.

Rejected records should keep machine-readable rejection reasons such as:

- `INVALID_KATEX`
- `UNSUPPORTED_COMMAND`
- `MULTILINE`
- `EXACT_DUPLICATE`
- `STRUCTURAL_DUPLICATE`
- `TOO_LONG`
- `TOO_TRIVIAL`
- `MISSING_REQUIRED_COMMAND`
- `LOW_VARIATION`
- `OUT_OF_SCOPE`

## Seed fixtures

[seed-fixtures.json](../../data/phase-2a/seed-fixtures.json) is intentionally
small. It exists to make sure the taxonomy has concrete examples from day one.
It includes examples such as:

- `\epsilon` and `\eta` for ambiguous `\e` behavior;
- `\sqrt{x}` and `\frac{a}{b}` for structural snippets;
- `x_{}` for script continuation;
- summation, integral, expectation, ML loss, matrix, set-logic, and physics-style
  formulas for early coverage anchors;
- `\frac{` as an explicit invalid/incomplete diagnostic case.

## What Phase 2A enables next

Phase 2B should define the dataset record schema and provenance model. That means
turning this taxonomy into concrete contracts for:

- raw source records;
- normalized formulas;
- generation task manifests;
- validator outputs;
- split assignments;
- metrics and rejection reasons.

The useful mental model is: Phase 2A draws the map; Phase 2B defines the passport
every formula needs to enter the country.

## References considered

- KaTeX supported-functions documentation:
  <https://katex.org/docs/supported>
- KaTeX API documentation:
  <https://katex.org/docs/api>
- The project’s accepted decision to use a versioned KaTeX profile:
  [ADR 0002](../adr/0002-versioned-katex-profile.md)
- The project’s accepted decision to use frozen evaluation fixtures:
  [ADR 0006](../adr/0006-frozen-evaluation-fixtures.md)
- The current non-neural v1 decision:
  [ADR 0008](../adr/0008-non-neural-v1.md)
