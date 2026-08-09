# Local language modelling and autocomplete experiments

This repository documents my progression from learning recurrent neural networks
to designing a practical, local autocomplete system for my notes app.

The work is intentionally presented as an experimental trail. Each project README
explains the question I started with, what I built, the evidence I collected, what
did not work, and why I moved to the next approach.

## Project path

```text
RNN fundamentals
      ↓
From-scratch BPE + WikiText LSTM
      ↓
Hybrid prose autocomplete with personal context
      ↓
Structured, single-line KaTeX autocomplete
```

## Projects

| Project | What it explores | Outcome | Status |
|---|---|---|---|
| [RNN and LSTM learning experiments](projects/rnn_learning/README.md) | Hidden state, backpropagation through time, vanishing gradients, and LSTM gates | Established the recurrent-network foundations used by the later projects | Complete learning stage |
| [WikiText BPE and LSTM baseline](projects/wiki_bpe_lstm/README.md) | A from-scratch BPE tokenizer, streaming corpus encoding, and checkpointed LSTM training | Produced a working end-to-end pipeline, but exposed the gap between benchmark language modelling and useful note completion | Historical baseline |
| [Hybrid next-word predictor](projects/hybrid_next_word/README.md) | LSTM + 5-gram + current-document cache + rank fusion on privacy-filtered note data | Combined candidates improved recall, but suggestion quality remained too low for an always-on prose feature | Paused after evaluation |
| [Single-line KaTeX autocomplete](projects/katex_autocomplete/README.md) | IDE-style completion, formula retrieval, grammar constraints, math datasets, and a small Transformer architecture | Produced a researched architecture and phased implementation plan for a narrower, more promising product problem | Current direction; research complete |

## The main lesson

The first goal was broad: predict the next few words in personal notes using a
small local model. The experiments showed that this was not mainly a model-size
problem. The target was ambiguous, the available personal corpus was small, and a
model could obtain reasonable validation behavior while still feeling unhelpful in
an editor.

The current direction narrows the task to KaTeX source completion. Mathematical
expressions have a finite command set, strong syntax, short useful completions, and
clear validity checks. That makes it possible to combine deterministic IDE
features, personal formula retrieval, n-grams, and a small constrained Transformer
instead of expecting one model to solve everything.

## Selected technical work

- Implemented BPE training using indexed pair updates and a lazy heap rather than
  repeatedly rescanning the full corpus.
- Built a two-pass, cached corpus encoder that writes fixed-width NumPy token
  arrays without creating a massive Python object list.
- Trained checkpointed LSTM language models using truncated BPTT, gradient
  clipping, validation perplexity, weight tying, and Colab resume logic.
- Constructed a provenance-aware, privacy-filtered dataset from selected
  non-personal notes and WikiText-103.
- Evaluated separate and combined LSTM, n-gram, and document-cache candidate
  sources at realistic cursor positions.
- Built a localhost-only editor to test how predictions actually feel during
  writing.
- Audited the Sushi notes app's KaTeX editor, persistence, context, and indexing
  paths before proposing integration.
- Compared math-completion systems, public formula datasets, constrained decoding,
  retrieval, licenses, latency targets, and several possible model architectures.

## Repository organization

```text
projects/
  rnn_learning/          Educational recurrent-network experiments
  wiki_bpe_lstm/         From-scratch tokenizer and LSTM baseline
  hybrid_next_word/      Data pipeline, Colab notebook, evaluator, and local UI
  katex_autocomplete/    Research and architecture brief for the next system
scratch/                 One-off files that are not part of a repeatable project
```

Generated datasets, full corpora, model checkpoints, virtual environments, and
large evaluation bundles are intentionally excluded from Git where appropriate.
The repository prioritizes reproducible scripts, notebooks, compact reports, and
clear documentation. Private notes used in local experiments are not redistributed.

## Reading order

For the shortest overview, read the project READMEs in the order shown above. For
the current technical proposal, go directly to
[Single-line KaTeX Autocomplete for Sushi](projects/katex_autocomplete/README.md).

The [scratch area](scratch/README.md) contains uncategorized starter files and is
not presented as a finished project.

