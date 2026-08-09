# WikiText BPE and LSTM baseline

My first end-to-end language-model pipeline: train a tokenizer from scratch,
encode WikiText, train an LSTM, save checkpoints, and inspect next-token output.

## Project snapshot

| Question | Answer |
|---|---|
| What did I build? | A from-scratch BPE tokenizer, a streaming corpus encoder, and a two-layer PyTorch LSTM language model. |
| Why did I build it? | I wanted to understand the complete language-model pipeline instead of treating tokenization and recurrent training as black boxes. |
| What data did I use? | WikiText-103, with small subsets for pipeline checks and a full local corpus for larger runs. |
| Main outcome | The pipeline worked and produced reusable token files and epoch checkpoints, but the general corpus and unconstrained next-token objective were a poor match for personal note autocomplete. |
| Current status | Completed learning baseline; retained as the foundation for the later hybrid project. |

## What I explored

### Byte Pair Encoding from scratch

`train_bpe.py` implements BPE without relying on a tokenizer library. It counts
word types, represents them as character symbols plus an end-of-word marker, and
learns frequent merges.

The first obvious implementation—rescanning the full corpus for every merge—would
be too slow. The final version maintains a pair-to-word index and a max-heap with
lazy invalidation, so a merge updates only affected word types.

Both smaller and larger merge/vocabulary files are preserved:

- `merges.json` and `vocab.json`;
- `merges5000.json` and `vocab5000.json`.

### Memory-conscious corpus encoding

`encode_corpus.py` makes two streaming passes over the corpus:

1. Count distinct word types and encode each distinct type once.
2. Re-read the corpus and write cached token IDs into a preallocated NumPy array.

This avoids holding a huge Python list of token objects in memory and avoids
re-running BPE for every occurrence of common words. The full local WikiText file
is about 540 MB and the saved 5,000-token encoded array is about 282 MB, so those
choices mattered even at this experimental scale.

### LSTM language modelling

`train_lstm.py` uses:

- learned token embeddings;
- a two-layer LSTM;
- truncated backpropagation through time;
- hidden-state carry with gradient detachment between chunks;
- dropout and gradient clipping;
- a held-out validation slice and perplexity; and
- per-epoch checkpoints.

The current directory contains three historical checkpoints of roughly 184 MB
each. Large corpora, token arrays, and checkpoints may be ignored when this project
is published; the scripts and notebooks are the reproducible part of the work.

## Problems I faced

### A correct toy tokenizer does not automatically scale

Repeated whole-corpus pair counting made early BPE approaches prohibitively slow.
The pair index and heap changed the task from a classroom implementation into a
usable corpus tool.

### Encoding could multiply work unnecessarily

Applying every learned merge to every word occurrence repeated identical work
millions of times. Caching the encoding once per distinct word type was the main
optimization.

### Python objects were too expensive for the token stream

A list containing more than one hundred million Python integers would require far
more memory than the raw IDs. A fixed-width NumPy array and streaming passes kept
the representation manageable.

### Training cost grew much faster than experimentation speed

Even an honestly small LSTM becomes slow when trained over a 100M-token corpus.
The scripts therefore default to a subset so the pipeline, loss, validation, and
checkpoints can be verified before committing to a large run.

### Perplexity did not answer the product question

The model could learn WikiText statistics while still producing unimpressive note
suggestions. It lacked personal/domain data, whole-word candidate ranking, a
document cache, and an interactive evaluation surface.

## What I learned

- Tokenization is part of the model design, not a neutral preprocessing step.
- Streaming and caching often matter more than clever neural architecture when
  preparing a large corpus.
- Truncated BPTT controls gradient cost while recurrent state can still continue
  across chunks.
- Validation loss is necessary, but autocomplete must also be tested at realistic
  cursor positions in an editor.
- A general benchmark corpus cannot substitute for data that resembles the target
  writing environment.

These lessons led to the
[hybrid next-word predictor](../hybrid_next_word/README.md), which added a
privacy-filtered notes corpus, SentencePiece, n-grams, document caching, candidate
evaluation, and a local web interface.

## Repository guide

- `train_bpe.py` — efficient from-scratch BPE trainer.
- `train_bpe.ipynb` — notebook version of tokenizer training.
- `encode_corpus.py` — streaming, cached BPE corpus encoder.
- `encoder.ipynb` and `toy_encoder.ipynb` — earlier tokenizer experiments.
- `train_lstm.py` — standalone LSTM training script.
- `train_lstm.ipynb` and `train_lstm (1).ipynb` — training and generation
  experiments.
- `corpus.txt` — small checked-in corpus sample.
- `checkpoints/` — historical local checkpoints.

Run scripts and notebooks from this directory because the original experiments
use project-relative paths.

## References

- [Neural Machine Translation of Rare Words with Subword Units](https://arxiv.org/abs/1508.07909)
  — introduced the BPE-based subword approach used as the tokenizer foundation.
- [Pointer Sentinel Mixture Models](https://arxiv.org/abs/1609.07843) — introduced
  WikiText and motivated a corpus with longer context and a larger vocabulary than
  earlier language-model benchmarks.
- [WikiText dataset card](https://huggingface.co/datasets/Salesforce/wikitext) —
  dataset distribution and licensing reference.
- [Long Short-Term Memory](https://doi.org/10.1162/neco.1997.9.8.1735) — original
  LSTM paper and motivation for gated recurrent memory.
- [PyTorch LSTM documentation](https://docs.pytorch.org/docs/stable/generated/torch.nn.LSTM.html)
  — implementation contract used by the training scripts.

