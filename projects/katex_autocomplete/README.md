# Single-line KaTeX Autocomplete for Sushi

Research and architecture brief  
Status: design proposal; no application or model implementation has been made  
Last updated: 2026-08-10

## Project snapshot

| Question | Answer |
|---|---|
| What is this? | A design and research project for local, single-line KaTeX autocomplete inside the Sushi notes app. |
| Why build it? | General prose prediction was too open-ended for the available data and compute. Mathematical source is narrower, structured, and directly useful in the app. |
| What was considered? | IDE-style command completion, token n-grams, personal formula retrieval, small Transformers, grammar-constrained decoding, public math corpora, licensing, latency, and editor integration. |
| Main issue found | Sushi currently persists LaTeX under inconsistent `content` and `formula` fields, so saved formulas and indexed formulas can disagree. |
| Current decision | Fix the data contract, then build deterministic completion and retrieval before deciding whether an 8–25M parameter Transformer adds enough value. |
| Status | Research and architecture complete; implementation has not started. |

## Project tracking

Execution is organized in the
[Sushi KaTeX Autocomplete Linear project](https://linear.app/are-we-coding/project/sushi-katex-autocomplete-85f3698f2c30)
(workspace access may be required).

- [Project Charter and Evaluation Contract](https://linear.app/are-we-coding/document/project-charter-and-evaluation-contract-3db0bcd1ef4d)
- [Research and Decision Log](https://linear.app/are-we-coding/document/research-and-decision-log-07c13e83c35a)

The Linear project divides execution into seven evidence-gated phases. Every phase
has concrete exit criteria and ends with a written findings and go/no-go decision.

## Why I chose this problem

The previous prose autocomplete experiment showed that unrestricted next-word
prediction was too ambiguous for the available personal data and compute. KaTeX
completion is narrower: the command set is finite, syntax can be checked, useful
suggestions are short, and the feature maps naturally to IDE-style completion.

## Problems already identified

- The app saves visible formula content under a different field from the one used
  by backend creation and knowledge indexing.
- The current formula editor accepts multiple lines even though the first product
  scope is explicitly single-line.
- Public “LaTeX” datasets contain unsupported packages, duplicate renderings,
  unresolved macros, and licensing restrictions.
- A neural model can generate valid-looking but unsupported or irrelevant commands,
  so parsing, exact-version KaTeX validation, and confidence gating are required.
- Passing an entire note or vault to every request would hurt privacy and latency;
  context needs to be retrieved and weighted by scope.

## Executive decision

This is a substantially better-scoped problem than general prose autocomplete.
KaTeX has a finite command language, formulas have strong local structure, and the
useful completion is usually short. Those properties let us combine deterministic
editor intelligence with a much smaller learned model.

The recommended product is **not one model that tries to do everything**. It is a
local completion engine with four cooperating sources:

1. A deterministic KaTeX command and snippet engine.
2. A parser-aware personal cache and token n-gram model.
3. Retrieval of similar formulas from the current note and vault.
4. Later, a small decoder-only Transformer for expression continuation.

All candidates should pass structural checks, exact-version KaTeX validation,
deduplication, and a confidence gate before they are shown. This last gate matters:
"90% of shown suggestions are useful" is a plausible precision target if the
system is allowed to stay quiet on uncertain prefixes. It is not a plausible
target if the UI must always show a generated continuation.

For the first useful version, I would build deterministic completion, scoped
formula retrieval, and a compact ranker before training a neural model. That
baseline should establish both the product behavior and the evaluation dataset.
The Transformer is then added only where measured failures show it can contribute.

## 1. What Sushi currently implements

The code inspection was read-only and reflects the current working-tree snapshot
of the Sushi repository at:

`C:\Users\ADMIN\Development\PyTauri\test project\test_1\sushi`

### 1.1 There are two separate math surfaces

**Dedicated display-math blocks** use
`src/lib/features/editor/components/LaTeXBlock.svelte`. The component:

- edits raw source in a plain `textarea`;
- renders it with `katex.renderToString` in display mode;
- updates the preview as the source changes;
- sends every edit through the normal block `onchange` path; and
- exposes an `insertSnippet(text)` method that already handles replacing a
  selection, updating content, placing the caret inside the first brace pair, and
  restoring focus.

This is the right first integration point. It already has the source, caret, and
insertion semantics needed by autocomplete.

**Inline math in prose blocks** is a different path. View-mode `$...$` rendering
is handled by `src/lib/utils/markdownRenderer.ts`. While editing prose,
`src/lib/features/editor/components/latexPopup.ts` detects a completed math span
around the caret and renders a preview. That popup is intentionally preview-only
and currently recognizes closed delimiters. Supporting an incomplete expression
such as `$\fra|` would need new source-range and insertion behavior.

Consequently, inline prose math should be a later project phase. The initial
product should target only the dedicated `latex` block.

### 1.2 Existing static completions

`src/lib/features/editor/core/editorConstants.ts` already contains toolbar
snippets for common constructs such as square roots, fractions, integrals, sums,
limits, scripts, a matrix, and Greek symbols. `MainArea.svelte` keeps references to
the block components and invokes `insertSnippet` on the focused math block.

These are a valuable seed set. They also reveal that completion needs more than a
text suffix: `\frac` should insert `\frac{}{} ` with two navigable placeholders,
not merely finish the command name.

### 1.3 Context already available to the editor

`src/lib/app/components/layout/MainArea.svelte` owns the current note title, block
list, and block-content map. It therefore has enough information to construct a
small completion context without letting the editor component query the vault
directly:

- note ID and title;
- current block ID and index;
- formula prefix, selected range, and suffix;
- nearby prose or formulas in the current note; and
- IDs for requesting optional vault-level retrieval through a service boundary.

That is a good architectural seam. `LaTeXBlock.svelte` should remain an editor and
interaction component. Context composition, retrieval, and inference belong in a
typed frontend service or local IPC service.

### 1.4 Persistence behavior

A math edit currently goes through the ordinary note-saving path. The frontend
debounces saves, and the Python backend subsequently performs its own delayed,
atomic `.jnote` write. Completion requests must be read-only. Generating,
highlighting, or dismissing a candidate must not call `onchange`; only accepting
one should create an editor transaction and trigger persistence.

### 1.5 Blocking schema inconsistency

There is a serious mismatch that should be corrected before collecting training
examples or building vault retrieval:

| Layer | Field used for LaTeX source |
|---|---|
| Python block factory | `data.formula` |
| Frontend load, edit, and save | `data.content` |
| Knowledge/index extractor | `data.formula` |

The backend creates a LaTeX block with `formula`, while the active UI path reads
and writes `content`. The knowledge extractor then indexes only `formula`. This can
produce blank or stale formulas after round trips and causes retrieval to miss the
text the user actually edited.

Before autocomplete work, select one canonical persisted field and provide a
backward-compatible read/migration path. A sensible choice is:

- canonical field: `data.content`, matching the generic frontend block contract;
- compatibility read: `content ?? formula ?? ""`;
- one-time or save-time migration that writes the canonical field;
- knowledge extraction using the same compatibility accessor; and
- a round-trip regression test covering create, edit, save, reload, and index.

This recommendation should be checked against the newer block-plugin contract,
because LaTeX is currently still handled as a legacy block type rather than a
registered plugin.

### 1.6 The existing editor is not single-line

The current `textarea` accepts literal newlines and grows its row count. For the
new product, “single-line” should be defined precisely:

- one formula per block;
- no literal newline in the source;
- completion around one caret or selection;
- a bounded source length, initially 128 model tokens or roughly 256–384 source
  characters; and
- no multi-row environments in the first model dataset, even when their source
  could technically be encoded on one physical line.

Existing multiline formulas should remain readable for compatibility. The new
editor rule should stop new line insertion rather than corrupting older data.

### 1.7 Implementation map

| Sushi file | Current responsibility | Relevance to autocomplete |
|---|---|---|
| `src/lib/features/editor/components/LaTeXBlock.svelte` | Dedicated source editor and KaTeX preview | First UI integration point; existing snippet insertion can be generalized |
| `src/lib/features/editor/core/editorConstants.ts` | Static math toolbar snippets | Seed command signatures and expected insertion behavior |
| `src/lib/app/components/layout/MainArea.svelte` | Block refs, current note/block context, change and save routing | Compose bounded context and pass it to the math editor/service |
| `src/lib/features/editor/components/RichTextBlock.svelte` | Converts `$$` or `/math` text into a math block | Entry path into dedicated blocks; not the first completion surface |
| `src/lib/features/editor/components/latexPopup.ts` | Caret-adjacent inline-math preview | Later inline-math phase; currently preview-only and closed-span oriented |
| `src/lib/utils/markdownRenderer.ts` | View-mode inline KaTeX rendering | Renderer path, not an editing/completion API |
| `src/lib/features/editor/components/CodeBlock.svelte` | Existing CodeMirror 6 integration | Production reference for editor state, transactions, keymaps, and completion |
| `src-tauri/src-python/sushi/domains/notes/block_factory.py` | Creates LaTeX block data using `formula` | One side of the blocking schema mismatch |
| `src-tauri/src-python/sushi/domains/knowledge/extractor.py` | Extracts math for knowledge indexing using `formula` | Must use the canonical compatibility accessor before retrieval |
| `src/lib/features/notes/notesStore.ts` and backend vault service | Debounced note persistence | Completion is read-only until a candidate is accepted |

## 2. Product problem statement

### 2.1 Initial scope

Given a dedicated KaTeX block with source before and after the caret, return zero
to five short candidates that can be inserted or used to replace the current
token/selection.

The engine should support four increasingly difficult behaviors:

1. **Command completion**: `\sq|` becomes `\sqrt{}`.
2. **Structural snippets**: `\frac|` becomes `\frac{}{} ` with tab stops.
3. **Local expression continuation**: `\sum_{i=1}^{n}|` might suggest ` i` or a
   formula fragment learned from similar examples.
4. **Personal notation completion**: after the note repeatedly defines `\theta_t`
   or `\mathcal{L}`, rank those symbols above generic alternatives.

A fifth behavior—retrieving an entire previously used formula—can be offered as a
separate candidate type. It should not be mixed invisibly with character-by-
character generation because its interaction and confidence are different.

### 2.2 Explicit non-goals for version 1

- General prose completion.
- Full document or multiline TeX generation.
- LaTeX packages beyond the commands supported by Sushi's exact KaTeX version.
- Preamble, macro-definition, label, bibliography, file, network, or HTML commands.
- Autocomplete inside prose `$...$` spans.
- Natural-language-to-formula generation.
- A suggestion after every keystroke.

### 2.3 What “good” should mean

Offline next-token accuracy is not enough. A completion can have likely tokens and
still be annoying, invalid, too long, or wrong for the user's notation. The key
quality objective should be:

> Among suggestions that the system chooses to show, at least 90% should be
> syntactically valid and judged sensible in context, while retaining useful
> coverage and low latency.

That objective is a **precision–coverage** contract. We should plot precision at
different coverage thresholds rather than hide uncertainty in a single accuracy
number. The engine may be 90% precise at 35% of eligible cursor positions and only
65% precise if forced to cover all of them. The first behavior can already feel
excellent.

## 3. What can be borrowed from production code completion

JetBrains-style full-line completion transfers well at the systems level:

- a narrowly trained local model;
- a tokenization aligned with the programming language;
- generation constrained by the editor and language grammar;
- aggressive latency budgets;
- short, ranked candidates rather than conversational generation; and
- offline acceptance and keystroke-savings evaluation.

The exact JetBrains model size should not be copied blindly. KaTeX is a much
smaller language than a programming language, and the target is a short formula,
not a full source line with thousands of APIs. JetBrains' published work is most
useful as a systems reference for [local full-line completion](https://arxiv.org/abs/2405.08704)
and for [using broader project context selectively](https://arxiv.org/abs/2402.09230).

The important adaptation is that math has two kinds of context:

- **syntactic context**: brace stack, active command, required arguments, scripts,
  delimiters, and caret location;
- **semantic/notation context**: variables, operators, definitions, and formulas
  already used in this note or vault.

These should not be flattened into a huge prompt. Syntactic state is best handled
deterministically; note and vault context are best used for retrieval, symbol
frequency, and ranking.

## 4. Existing systems and research

### 4.1 Deterministic editor intelligence

[KaTeX's supported-function reference](https://katex.org/docs/supported) is the
authoritative command boundary for this app. Its source and tests can seed a
version-pinned command catalog, but application code should not depend on private
KaTeX internals.

[LaTeX Workshop IntelliSense](https://github.com/james-yu/latex-workshop/wiki/Intellisense)
combines built-in commands, package descriptions, snippets, commands already used
in the project, and user-defined commands. That multi-scope design directly
supports our proposed generic → current note → current vault hierarchy.

[TexLab](https://github.com/latex-lsp/texlab) and TeXstudio's completion-word-list
approach are useful language-server design references. Their licenses and broader
LaTeX scope mean we should study behavior and data formats rather than copy source
into the app without a deliberate license decision.

[MathQuill's configuration model](https://docs.mathquill.com/en/latest/Config/)
shows the value of structure-aware editing: auto commands, operator names,
restricted mismatched brackets, controlled subscript behavior, and cursor movement
through expression structure. Sushi does not need to replace its renderer with
MathQuill, but it should reproduce the useful principles through CodeMirror
completion and placeholder transactions.

### 4.2 Formula query completion is related, but not the same task

Research on mathematical formula query auto-completion reports strong results
from finite-state and frequency-based methods. One study evaluated five methods
on NTCIR formula-search data and reported an MRR of 0.642 for its finite-state
transducer method ([paper](https://arxiv.org/abs/1912.04115)). This supports trying
a trie or weighted finite-state baseline before a neural generator.

However, search-query completion predicts formula queries that people previously
searched. Authoring completion must understand the caret, replace ranges,
placeholders, and partially balanced syntax. The dataset and headline score do not
transfer directly.

### 4.3 Learned math language models

The [TMLM paper](https://arxiv.org/abs/2108.05002) trained a Transformer language
model on roughly 70,000 LaTeX sequences, reported perplexity 4.42, and outperformed
the n-gram and recurrent baselines in its recognition setting. It also found value
in grammar-based reranking. The exact task is not our editor task, but the result
is useful evidence that a modest math-specific Transformer can learn substantial
structure without billion-token scale.

[MathNet](https://arxiv.org/abs/2404.13667) argues that normalization and dataset
quality materially improve formula recognition, and reports gains from removing
redundant LaTeX representations. That lesson transfers strongly: multiple source
strings can render the same expression, so raw exact-match training and evaluation
will exaggerate both corpus size and model errors.

Grammar-constrained decoding systems such as
[SynCode](https://arxiv.org/abs/2403.01632) and
[PICARD](https://github.com/ServiceNow/picard) show how invalid continuations can
be masked or rejected during generation. We do not need their full machinery in
the first prototype, but a small partial-expression state machine can provide much
of the benefit for braces, command arguments, scripts, and delimiters.

### 4.4 Retrieval and formula memory

[MathSeer](https://pmc.ncbi.nlm.nih.gov/articles/PMC7148076/) demonstrates the
usefulness of formula retrieval, history, and structured formula search. In Sushi,
retrieval has an even more personal signal: the user's own note and vault reveal
their preferred variable names and recurring templates.

Retrieval should therefore be a first-class source, not merely context pasted into
a generator. A previously used valid formula can be returned with a source label,
high confidence, and predictable latency.

## 5. Candidate datasets

No public dataset exactly matches “a Sushi user pauses at this caret in a single-
line KaTeX block and accepts one of five completions.” Public data can pretrain the
syntax prior, but the target evaluation set must eventually come from the product
interaction or deliberately simulated cursor tasks.

| Source | Approximate scale | License/provenance | Fit for this task | Recommendation |
|---|---:|---|---|---|
| Sushi user's accepted formulas | Initially small | Private user data | Highest domain and notation match | Keep local; use for cache, retrieval, evaluation, and opt-in adaptation |
| KaTeX command catalog and tests | Small | KaTeX is MIT; preserve notices | Exact supported syntax and edge cases | Use for catalog, validation fixtures, and synthetic seeds |
| Wikipedia formulas from a current dump | Hundreds of thousands or more after filtering | Wikipedia content is CC BY-SA/GFDL | Broad, real formulas; noisy MediaWiki macros | Good bootstrap after attribution, license review, deduplication, and KaTeX filtering |
| NTCIR-12 MathIR Wikipedia collection | About 580k formulae in the cited task | Research test-collection terms | Reproducible research baseline, but stale/restricted for product training | Use only if its current permission terms fit; direct Wikipedia extraction is safer operationally |
| MathBridge | 23.2M equations with surrounding context | Dataset card labels MIT; upstream provenance still needs audit | Very large and context-rich; likely noisy and macro-heavy | Sample only after source and license audit |
| im2latex-100k | Roughly 103k formula strings across published splits | Tool repository is GPL; underlying formula-image provenance/license is unclear | Common formula benchmark, physics-heavy, renderer-oriented | Research comparison only until provenance is resolved |
| MathWriting | 230k human-written plus 400k synthetic samples | CC BY-NC-SA 4.0 | Useful handwritten-expression diversity, but not a clean authoring corpus | Noncommercial research only; not the default product corpus |
| CROHME | Small competition datasets | Competition/research terms vary | Handwriting recognition, not completion | Evaluation research only, not core training |
| DeepMind Mathematics Dataset | Two million generated question/answer pairs per module | Apache 2.0 | Safe synthetic mathematical structures, though not natively a LaTeX completion corpus | Convert selected modules to canonical KaTeX and use as augmentation |
| OpenWebMath | 6.3M documents, about 14.7B tokens | ODC-By dataset; underlying source terms still apply | Huge and diverse, but expensive and noisy for this narrow task | Not needed initially; audit and sample later |
| MathPile | About 9.5B tokens | Standard release is noncommercial or inherits stricter source licenses | Broad math pretraining, much more than the MVP needs | Avoid for a potentially commercial app unless using an audited commercial release |
| Raw arXiv sources | Enormous | Per-paper licenses vary; default arXiv license does not grant general redistribution rights | Rich formulas but macros, packages, and severe provenance burden | Do not scrape indiscriminately; include only explicitly compatible items |

Primary dataset references:

- [NTCIR-12 MathIR permission and collection information](https://research.nii.ac.jp/ntcir/permission/ntcir-12/perm-en-MathIR.html)
- [MathBridge dataset card](https://huggingface.co/datasets/Kyudan/MathBridge)
  and [paper](https://arxiv.org/abs/2408.07081)
- [im2latex dataset tooling and split description](https://github.com/Miffyli/im2latex-dataset)
- [MathWriting official README](https://raw.githubusercontent.com/google-research/google-research/master/mathwriting/README.md)
- [DeepMind Mathematics Dataset](https://github.com/google-deepmind/mathematics_dataset)
- [OpenWebMath dataset card](https://huggingface.co/datasets/open-web-math/open-web-math/blob/main/README.md)
  and [paper](https://arxiv.org/abs/2310.06786)
- [MathPile repository and license explanation](https://github.com/GAIR-NLP/MathPile)
- [arXiv bulk-data and licensing guidance](https://github.com/arXiv/arxiv-docs/blob/develop/source/help/bulk_data.md)

### 5.1 Recommended first corpus

Do not begin with billions of web tokens. A clean initial target is roughly
500,000–2,000,000 canonical single-line formulas assembled from:

1. KaTeX-supported command signatures, tests, and generated valid combinations.
2. Selected DeepMind synthetic mathematics converted to the approved KaTeX subset.
3. A current Wikipedia dump, with source metadata, licensing metadata, and strict
   KaTeX filtering.
4. Optional, provenance-audited samples from MathBridge.
5. The user's local formulas, kept out of the public training split and used as a
   private personalization/retrieval layer.

The exact count is less important than coverage of common structures, realistic
prefixes, and a clean held-out split.

## 6. Data construction pipeline

### 6.1 Preserve provenance from the first byte

Each raw example should carry:

```json
{
  "source_text": "\\sum_{i=1}^{n} i",
  "source_family": "wikipedia",
  "source_document_id": "...",
  "source_url": "...",
  "source_license": "CC-BY-SA-4.0",
  "surrounding_text": "...",
  "extraction_version": "..."
}
```

Do not reduce the corpus immediately to anonymous text lines. We need document IDs
for leakage-safe splits and source/license fields for later removal or auditing.

### 6.2 Filter to the actual product language

Reject or quarantine examples containing:

- literal newlines or multi-row environments for the first experiment;
- document preambles, labels, references, bibliography, or package declarations;
- unresolved custom macros;
- commands outside the pinned KaTeX command catalog;
- HTML, URL, file, include, or trust-requiring commands;
- excessive nesting, expansion, length, or rendered size; and
- obvious extraction fragments or empty expressions.

The production validator should follow the options documented by the
[KaTeX API](https://katex.org/docs/api) and
[KaTeX options reference](https://katex.org/docs/options): strict parse handling,
bounded expansion and size, and no trusted commands. Training-time validation
should run against the same pinned KaTeX release as Sushi, currently declared as
`^0.16.35`.

Because a caret prefix is often incomplete, validate two things separately:

- the **accepted final candidate** must parse under strict KaTeX settings;
- the **prefix state** may be incomplete, but it must be representable by the
  partial parser used by the completion engine.

### 6.3 Keep raw and canonical forms

Store both the original source and a canonical representation. Canonicalization
should be conservative and versioned. Candidate operations include:

- normalize insignificant whitespace;
- normalize safe Unicode/command aliases;
- remove redundant outer braces only where semantics are unchanged;
- normalize delimiter forms and known no-op variants;
- expand only a controlled list of known macros;
- normalize equivalent command aliases; and
- preserve meaningful `\text{...}` content.

The renderer or MathML tree can help detect equivalence, but rendered equality
should not silently replace source-level identity. Users may prefer one readable
form over another.

### 6.4 Tokenization

A generic prose BPE tokenizer is a poor default. Start with a deterministic lexical
tokenizer that treats these as meaningful units:

- complete control sequences such as `\frac` and `\alpha`;
- `{`, `}`, `[`, `]`, `(`, `)`, `^`, `_`, `&`, and operators;
- digits, with an experiment comparing individual digits against numeric spans;
- identifiers and text spans;
- whitespace when semantically or visually meaningful;
- special cursor, selection, end, scope, and retrieved-example separators.

This vocabulary will likely remain small. It also lets the same representation
drive n-grams, the partial parser, and the Transformer.

### 6.5 Generate editor completion examples

Full formulas are not yet completion data. For each clean formula, select realistic
cursor positions and construct:

```text
input:  prefix + <CURSOR> + suffix + optional scoped context
target: the shortest useful insertion or replacement
```

Cursor sampling should emphasize:

- inside and immediately after a partially typed command;
- before required command arguments;
- inside empty or partially filled braces;
- after `_` and `^`;
- after binary operators and relations;
- inside delimiters;
- after common function and summation patterns; and
- a smaller number of genuinely arbitrary mid-expression positions.

Targets need not always be the entire remaining formula. Generate different task
labels for command completion, snippet insertion, short continuation, and whole-
formula retrieval. This prevents a model from learning to emit disruptive long
suffixes everywhere.

### 6.6 Prevent leakage

Canonicalize and cluster exact and near duplicates before splitting. Split by
source document, note, or formula family **before** generating many cursor examples
from each formula. Otherwise, nearly identical prefixes from one equation will
appear in training and validation and produce misleadingly high scores.

Maintain at least three test sets:

- public formulas from held-out documents;
- hand-authored challenge cases covering KaTeX structures; and
- private Sushi formulas or sessions that were never used for global training.

## 7. Architecture options

### Option A — Deterministic IDE baseline

Components:

- version-pinned command trie;
- command signatures and placeholder snippets;
- partial structural parser for braces, scripts, delimiters, and arguments;
- note-local and vault-local symbol tables;
- recent/frequent formula cache; and
- a feature-based ranker.

Strengths:

- immediate, interpretable, tiny, and reliably valid;
- excellent for command names and required arguments;
- easy to integrate with CodeMirror placeholders;
- generates the data needed to learn future ranking.

Weaknesses:

- weak at novel expression continuation;
- requires curation of signatures and replacement ranges.

This is mandatory even if a Transformer is later trained.

### Option B — Parser-aware token n-gram

Train 3–7-gram token models at multiple scopes:

- generic corpus prior;
- current vault;
- current note; and
- current editing session.

Interpolate probabilities rather than concatenating all text. A starting form is:

```text
score_ngram = w_global P_global
            + w_vault  P_vault
            + w_note   P_note
            + w_block  P_session
```

The weights should be tuned by context type and data availability, not permanently
hard-coded. When the note has only one formula, back off to the generic prior; when
a symbol recurs five times nearby, the local model should dominate its ranking.

Strengths:

- fast CPU inference and incremental updates;
- excellent baseline for conventional local patterns;
- easy to personalize without retraining a neural network.

Weaknesses:

- short context and sparse exact token histories;
- cannot model deeply nested long-range dependencies well.

### Option C — Small decoder-only Transformer

A reasonable first learned architecture is:

- 6–8 decoder layers;
- model width 256–384;
- 4–8 attention heads;
- context length 128–256 math tokens;
- custom KaTeX lexical vocabulary;
- approximately 8–25 million parameters; and
- quantized CPU inference after quality is established.

Train it from scratch on the cleaned math-token corpus before assuming LoRA is
needed. LoRA is most valuable when adapting a useful pretrained base model; it
does not compensate for a mismatched tokenizer, dirty formula corpus, or undefined
completion target.

Conditioning inputs can include the prefix, suffix, structural-state tokens, a
small notation summary, and one or two retrieved formulas. Avoid serializing the
entire note or vault into every request.

Strengths:

- learns longer structural and semantic patterns;
- can propose novel short continuations;
- still small enough for local inference.

Weaknesses:

- needs carefully constructed targets and calibration;
- can confidently emit invalid or irrelevant source without constraints;
- more latency and engineering cost than the baseline.

### Option D — Retrieval plus generation

Build three formula indexes:

1. formulas in the current note;
2. formulas and templates in the local vault; and
3. optional generic public templates.

Retrieve using a combination of:

- lexical prefix match;
- command-token n-grams;
- operator and structure fingerprints;
- normalized variables, for example mapping identifiers to `VAR_1`, `VAR_2`;
- nearby note terms or title; and
- recency and accepted-use frequency.

Return a strong retrieval hit directly or give the top one or two examples to the
Transformer. This is the correct place to use global-note context: retrieve a few
relevant expressions instead of treating the vault as a giant prompt.

Strengths:

- captures personal notation and exact repeated formulas;
- updates immediately and remains private;
- makes the source of a suggestion explainable.

Weaknesses:

- requires the schema/indexing mismatch to be fixed;
- weak when the requested expression has no close precedent.

### Option E — Structural generation with copying

An advanced model can predict an abstract expression template while copying user
symbols from the current block or note:

```text
raw:       \frac{\partial \mathcal{L}}{\partial \theta}
template:  \frac{\partial VAR_1}{\partial VAR_2}
```

A pointer/copy mechanism then restores `\mathcal{L}` and `\theta`. This can reduce
the vocabulary burden and improve notation consistency. It is promising, but the
canonicalization and alignment complexity make it a later experiment rather than
the first model.

### Comparison

| Approach | Command quality | Novel continuation | Personalization | Validity | Local cost | Recommended stage |
|---|---:|---:|---:|---:|---:|---|
| Deterministic IDE | Excellent | Low | Medium | Excellent | Tiny | First |
| Token n-gram | Good | Medium-short | Excellent | Medium, high with parser | Tiny | First |
| Small Transformer | Good | Best | Medium | Needs constraints | Moderate | Third |
| Retrieval | Medium | Low, but exact reuse | Excellent | Excellent after validation | Small | First/second |
| Structural copy model | Good | High | High | Needs constraints | Moderate | Later research |

## 8. Recommended hybrid completion engine

```mermaid
flowchart LR
    A[CodeMirror caret request] --> B[Partial KaTeX parser]
    B --> C[Command and snippet trie]
    B --> D[Scoped n-gram and symbol cache]
    B --> E[Note and vault retrieval]
    B --> F[Small Transformer, later]
    C --> G[Candidate ranker]
    D --> G
    E --> G
    F --> G
    G --> H[Structure and KaTeX validator]
    H --> I[Confidence and diversity gate]
    I --> J[0–5 editor suggestions]
```

### 8.1 Candidate generation

Run cheap sources first:

1. command trie and syntax-aware snippets;
2. exact personal-history matches;
3. note/vault retrieval;
4. scoped n-grams;
5. neural generation only after a short debounce and only where it adds coverage.

This naturally supports a latency ladder. The UI can display an immediate command
completion and replace/rerank only if a later result is still relevant to the same
revision and caret.

### 8.2 Ranking features

Begin with a transparent linear or gradient-boosted ranker using features such as:

- source type: deterministic, note, vault, public, n-gram, or Transformer;
- exact prefix and replace-range match;
- model log probability normalized by insertion length;
- command and structural compatibility;
- KaTeX validity;
- current-note, current-vault, and session frequency;
- recency;
- similarity to nearby formulas;
- variables shared with the current note;
- candidate length;
- previous acceptance or dismissal; and
- whether the result opens more placeholders than the context supports.

Once acceptance logs exist, this ranker can learn how much weight the current
block, note, vault, and generic prior deserve. Until then, use conservative manually
tuned weights and keep their contributions inspectable.

### 8.3 Validation and constrained decoding

Use two layers:

**Incremental structural constraints** track open braces, expected arguments,
delimiter pairing, legal script placement, and maximum depth/length. They prevent
obviously impossible tokens during generation.

**Final strict rendering** inserts the candidate into a copy of the full formula
and validates it with the exact application KaTeX version, `throwOnError: true`,
`trust: false`, and bounded expansion/size. Invalid candidates are never shown.

Validation alone does not prove semantic quality, so the ranker and confidence
gate remain necessary.

### 8.4 Context hierarchy

The proposed importance order is:

1. current prefix, suffix, selection, and parser state;
2. symbols and patterns already present in the current formula;
3. formulas and definitions in nearby blocks of the current note;
4. other formulas in the current note;
5. retrieved formulas and symbol frequency from the local vault;
6. generic learned corpus prior.

This is an ordering, not a set of permanent numeric weights. The engine should
back off gracefully when a scope is empty and learn ranking weights from validation
and acceptance data.

## 9. Integration design for Sushi

### 9.1 Editor choice

For a disposable prototype, the current `textarea` can support a popup by tracking
`selectionStart`, `selectionEnd`, input revisions, and key events. Existing
`insertSnippet` logic can be generalized to accept a replace range and placeholder
positions.

For the production path, use **CodeMirror 6**. Sushi already depends on
`@codemirror/autocomplete`, and `CodeBlock.svelte` demonstrates the editor state,
view, keymap, history, bracket, and update-listener patterns. CodeMirror provides:

- asynchronous `CompletionSource` support;
- explicit `from`/`to` replacement ranges;
- undo-safe transactions;
- snippets with multiple tab stops;
- keyboard selection and acceptance;
- a clean transaction filter for rejecting literal newlines; and
- better caret semantics for mid-formula edits.

KaTeX remains the renderer. CodeMirror edits the source; it does not need to become
a WYSIWYG math editor.

### 9.2 Suggested request contract

```ts
type MathCompletionRequest = {
  noteId: string;
  blockId: string;
  blockRevision: number;
  cursorFrom: number;
  cursorTo: number;
  prefix: string;
  suffix: string;
  noteTitle?: string;
  nearbyBlockSummaries: Array<{
    blockId: string;
    type: string;
    text: string;
  }>;
};

type MathCompletionCandidate = {
  id: string;
  replaceFrom: number;
  replaceTo: number;
  insertText: string;
  displayLabel: string;
  detail?: string;
  tabStops?: number[];
  source: "syntax" | "history" | "note" | "vault" | "ngram" | "model";
  confidence: number;
};
```

The nearby context should be bounded and sanitized. Global retrieval should happen
behind a local service interface and return only a few formula records or compact
features.

### 9.3 Interaction rules

- Debounce expensive completion by roughly 50–120 ms; deterministic command
  completion can be immediate.
- Cancel or discard results unless block ID, revision, selection, and caret still
  match the request.
- Suppress requests and acceptance during IME composition.
- Use Arrow keys to navigate, Tab to accept, and Escape to dismiss.
- Do not steal Enter if the editor uses it for an explicit product action; literal
  newlines should be rejected in single-line mode.
- Never save a highlighted candidate. Save only after acceptance.
- Preserve selection replacement and mid-line editing; do not assume completion
  always appends to the end.
- Show at most a few distinct candidates, not five trivial spellings of the same
  formula.
- Consider a subtle source label for “from this note” or “used before.”

### 9.4 Security issues found during inspection

The current `LaTeXBlock.svelte` error fallback interpolates raw source into a string
rendered through Svelte's HTML path. Generated output must be treated as untrusted
text. Before integrating suggestions, escape any raw fallback and avoid inserting
candidate display text through raw HTML.

Persistent macros also need care. KaTeX's API documentation warns that globally
shared macro state can let one expression affect another; if persistent macros are
ever enabled, isolate them by trusted note/vault and keep `trust: false`.

## 10. Evaluation plan

### 10.1 Offline metrics by task

**Command completion**

- mean reciprocal rank;
- recall@1, @3, and @5;
- correct replacement range; and
- correct snippet signature/tab stops.

**Expression continuation**

- exact match at 1 and oracle exact match at 5;
- canonical/normalized exact match;
- token edit distance;
- KaTeX parse-valid rate;
- rendered or MathML-equivalent match where reliable; and
- accepted-character or keystroke savings.

**Ranking and product behavior**

- precision versus coverage;
- candidate acceptance rate;
- acceptance after one navigation action;
- dismissal/undo rate;
- median and p95 latency;
- invalid-candidate escape rate, targeted at zero; and
- frequency with which users disable or ignore the feature.

Report metrics separately for command prefixes, arguments, scripts, delimiters,
operators, functions, mid-expression selections, formula length, and whether a
relevant personal formula exists. A single aggregate score will hide the cases
that make the editor feel bad.

### 10.2 Human evaluation

Create a blinded set of realistic cursor snapshots and ask whether each shown
candidate is:

- exactly intended;
- sensible/helpful but not uniquely correct;
- syntactically valid but irrelevant;
- invalid; or
- intrusive because it is too long or appeared at the wrong time.

The 90% goal should count the first two categories among **shown** suggestions.
Coverage must be reported next to it.

### 10.3 Latency budget

Proposed local targets, to be measured on the intended minimum device:

- deterministic/snippet results: p95 below 10 ms;
- retrieval and n-gram reranking: p95 below 30 ms;
- full completion including small Transformer: p50 below 50 ms and p95 below
  100 ms after debounce;
- no visible UI hitch and no work on the render thread that scales with vault size.

These are product targets, not claims about the current code.

## 11. Experiment sequence

### Phase 0 — Make the data trustworthy

1. Unify `content` versus `formula` with compatibility migration.
2. Add create → edit → save → reload → index tests.
3. Pin the exact KaTeX version used for validation and catalog generation.
4. Define the v1 command allowlist, source-length limit, and environment exclusions.

Exit criterion: every formula visible in the editor is the same formula seen by
the persistence and knowledge-index layers.

### Phase 1 — Build the non-neural quality floor

1. Replace or wrap the dedicated block editor with CodeMirror 6 single-line mode.
2. Generate a command/signature catalog from the pinned KaTeX version.
3. Implement structural state, replacement ranges, and placeholder snippets.
4. Add current-note/vault formula and symbol caches.
5. Add a token n-gram model and transparent feature-based ranker.
6. Instrument local acceptance/dismissal metrics without storing private content
   outside the user's device.

Exit criterion: command completion and repeated-formula behavior feel reliable,
and precision/coverage can be measured on a fixed evaluation set.

### Phase 2 — Construct the neural corpus

1. Build provenance-preserving extraction adapters.
2. Validate and canonicalize the approved KaTeX subset.
3. Deduplicate and split by source document/family.
4. Generate typed cursor/target tasks.
5. Establish n-gram and retrieval baselines before training the Transformer.

Exit criterion: dataset report includes source counts, rejection reasons, duplicate
rates, token distribution, license inventory, and clean held-out tests.

### Phase 3 — Train the small Transformer

1. Begin near the lower end of the proposed 8–25M parameter range.
2. Compare prefix-only against prefix-plus-suffix conditioning.
3. Compare raw versus canonicalized formulas.
4. Add partial-parser masking or post-generation filtering.
5. Quantize and benchmark locally.
6. Measure incremental lift over the Phase 1 system, not merely standalone model
   perplexity.

Exit criterion: the model materially improves useful coverage or keystroke savings
at the same 90% precision target and stays within the latency budget.

### Phase 4 — Add richer personal context

1. Retrieve nearby definitions and formulas from the current note.
2. Add variable-normalized structural retrieval.
3. Learn ranker weights from local acceptance history.
4. Explore a structural copy model only if notation errors remain a major failure
   mode.

Inline `$...$` prose editing should begin only after the dedicated-block pipeline
is stable, because its caret/range model is a separate editor feature.

## 12. What not to do

- Do not train another general-language LSTM on raw LaTeX characters.
- Do not judge the project from perplexity alone.
- Do not upload a huge mixed math corpus before preserving license and source IDs.
- Do not feed entire notes or the whole vault into every completion request.
- Do not let a model invent commands outside the pinned KaTeX subset.
- Do not use LoRA as a substitute for selecting a suitable base model and tokenizer.
- Do not collect examples until the `content`/`formula` inconsistency is fixed.
- Do not force a suggestion at every caret position to chase a misleading coverage
  number.

## 13. Bottom line

There is good reason to pursue this. The likely winning design is closer to an IDE
language service than a miniature chat model:

> CodeMirror editor + KaTeX command grammar + scoped personal retrieval + token
> n-grams + a small constrained Transformer + calibrated ranking.

The deterministic, retrieval, and n-gram layers are not temporary scaffolding.
They handle exactly the cases where a model is least necessary and give the model
a safe, measurable role: proposing short novel continuations when simpler sources
do not have a strong answer.

The immediate next design artifact should be a v1 completion contract and dataset
schema, followed by the Phase 0 schema correction. Only after those are stable is
it worth building the corpus or selecting the precise Transformer size.

## 14. References and research trail

The sources below are grouped by how they influenced the project. They were used
for architectural comparison, dataset evaluation, licensing checks, or API/editor
behavior. Listing a project here does not mean its source code or dataset was
copied into Sushi.

### 14.1 Project records

- [Sushi KaTeX Autocomplete Linear project](https://linear.app/are-we-coding/project/sushi-katex-autocomplete-85f3698f2c30)
  — milestones, tasks, ownership, state, and execution tracking.
- [Project Charter and Evaluation Contract](https://linear.app/are-we-coding/document/project-charter-and-evaluation-contract-3db0bcd1ef4d)
  — quality target, phase rules, evidence requirements, and product boundaries.
- [Research and Decision Log](https://linear.app/are-we-coding/document/research-and-decision-log-07c13e83c35a)
  — permanent index of findings, rejected alternatives, decisions, consequences,
  and revisit triggers.

### 14.2 Local Sushi implementation inspected

These paths refer to the Sushi repository snapshot inspected during this research:

- `src/lib/features/editor/components/LaTeXBlock.svelte` — dedicated formula
  editing, KaTeX rendering, and snippet insertion.
- `src/lib/features/editor/core/editorConstants.ts` — existing formula snippets.
- `src/lib/app/components/layout/MainArea.svelte` — current-note context, block
  component references, edit routing, and persistence calls.
- `src/lib/features/editor/components/RichTextBlock.svelte` — `$$` and `/math`
  conversion into a dedicated LaTeX block.
- `src/lib/features/editor/components/latexPopup.ts` — preview-only inline math
  detection around the caret.
- `src/lib/utils/markdownRenderer.ts` — view-mode inline KaTeX rendering.
- `src/lib/features/editor/components/CodeBlock.svelte` — Sushi's existing
  CodeMirror 6 integration pattern.
- `src/lib/features/notes/notesStore.ts` and
  `src/lib/ipc/clients/apiClient.ts` — frontend save and IPC paths.
- `src-tauri/src-python/sushi/domains/notes/block_factory.py` — backend LaTeX
  block creation using `data.formula`.
- `src-tauri/src-python/sushi/domains/knowledge/extractor.py` — math indexing
  using `data.formula`.
- `src-tauri/src-python/sushi/domains/vault/service.py` and
  `src-tauri/src-python/sushi/infrastructure/filesystem.py` — normalization,
  delayed saving, and atomic `.jnote` persistence.
- `package.json` — installed KaTeX and CodeMirror packages and versions.

### 14.3 KaTeX and editor APIs

- [KaTeX supported functions](https://katex.org/docs/supported) — defined the
  command subset the product should complete.
- [KaTeX API and error handling](https://katex.org/docs/api) — informed strict
  candidate validation and `ParseError` handling.
- [KaTeX option reference](https://katex.org/docs/options) — informed
  `throwOnError`, `trust`, `strict`, `maxSize`, and `maxExpand` recommendations.
- [KaTeX repository](https://github.com/KaTeX/KaTeX) — source/tests as a possible
  version-pinned command-catalog seed and confirmation of the MIT license.
- [CodeMirror 6 reference manual](https://codemirror.net/docs/ref/) — completion
  sources, snippets, transactions, replacement ranges, and editor extensions.
- [LaTeX Workshop IntelliSense](https://github.com/james-yu/latex-workshop/wiki/Intellisense)
  — command, package, project, and user completion scopes.
- [LaTeX Workshop repository](https://github.com/James-Yu/LaTeX-Workshop) —
  implementation and license context for the design comparison.
- [TexLab](https://github.com/latex-lsp/texlab) — language-server architecture
  reference.
- [TeXstudio](https://github.com/texstudio-org/texstudio) — completion-word-list
  and editor behavior reference.
- [MathQuill configuration](https://docs.mathquill.com/en/latest/Config/) —
  structure-aware editing, auto commands, operator names, brackets, scripts, and
  cursor behavior.

### 14.4 Production completion systems and research papers

- [Full Line Code Completion: Bringing AI to Desktop](https://arxiv.org/abs/2405.08704)
  — local JetBrains completion architecture, deployment constraints, and product
  evaluation reference.
- [Context Composing for Full Line Code Completion](https://arxiv.org/abs/2402.09230)
  — evidence for retrieving selected project context instead of passing everything
  to a model.
- [Query Auto Completion for Math Formula Search](https://arxiv.org/abs/1912.04115)
  — finite-state and frequency-based mathematical query-completion baselines.
- [NTCIR-12 MathIR task and collection permissions](https://research.nii.ac.jp/ntcir/permission/ntcir-12/perm-en-MathIR.html)
  — formula-search collection scale, intended use, and permission constraints.
- [A Transformer-based Math Language Model for Handwritten Math Expression Recognition](https://arxiv.org/abs/2108.05002)
  — evidence that a modest math-specific Transformer can outperform recurrent and
  n-gram baselines in a related setting.
- [MathNet: A Data-Centric Approach for Printed Mathematical Expression Recognition](https://arxiv.org/abs/2404.13667)
  — normalization and removal of redundant source representations.
- [SynCode](https://arxiv.org/abs/2403.01632) — grammar-constrained decoding with
  precomputed masks.
- [PICARD](https://github.com/ServiceNow/picard) — incremental constrained
  decoding as a design analogy.
- [MathSeer](https://pmc.ncbi.nlm.nih.gov/articles/PMC7148076/) — mathematical
  formula retrieval, history, and structured search.

### 14.5 Dataset and licensing sources

- [Wikimedia public dumps](https://dumps.wikimedia.org/) — proposed source for a
  fresh, directly extracted Wikipedia formula corpus.
- [Wikimedia Foundation Terms of Use](https://foundation.wikimedia.org/wiki/Policy:Terms_of_Use/en)
  — CC BY-SA/GFDL licensing and reuse obligations for Wikimedia text.
- [MathBridge dataset card](https://huggingface.co/datasets/Kyudan/MathBridge) and
  [MathBridge paper](https://arxiv.org/abs/2408.07081) — equation/context fields,
  scale, and stated dataset license; upstream provenance still requires auditing.
- [im2latex dataset tooling](https://github.com/Miffyli/im2latex-dataset) —
  commonly used formula splits and extraction format; underlying data provenance
  remains unsuitable for an unquestioned product corpus.
- [MathWriting official dataset README](https://raw.githubusercontent.com/google-research/google-research/master/mathwriting/README.md)
  — dataset composition and CC BY-NC-SA 4.0 restriction.
- [CROHME data and terms](https://www.isical.ac.in/~crohme/CROHME_data.html) —
  handwritten math-recognition data restricted to noncommercial research.
- [DeepMind Mathematics Dataset](https://github.com/google-deepmind/mathematics_dataset)
  — Apache-2.0 synthetic mathematical question/answer generator considered for
  controlled augmentation.
- [OpenWebMath dataset card](https://huggingface.co/datasets/open-web-math/open-web-math/blob/main/README.md)
  and [paper](https://arxiv.org/abs/2310.06786) — scale, fields, ODC-By release,
  and underlying-source caveats.
- [MathPile repository](https://github.com/GAIR-NLP/MathPile) — corpus scale and
  standard versus commercial licensing distinctions.
- [arXiv bulk-data and licensing guidance](https://github.com/arXiv/arxiv-docs/blob/develop/source/help/bulk_data.md)
  — reason raw arXiv sources cannot be treated as uniformly redistributable.

### 14.6 Citation policy for future work

Any dataset added later should retain, per example or source document, its source
ID, URL, license, extraction version, and transformation history. Future benchmark
numbers should cite the exact local artifact or reproducible script that produced
them. This keeps the project portfolio honest and makes it possible to remove a
source if its terms or provenance prove unsuitable.
