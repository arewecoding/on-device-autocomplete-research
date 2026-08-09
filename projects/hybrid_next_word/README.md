# Hybrid next-word predictor

An experiment in building a small, privacy-conscious autocomplete system for a
personal notes application.

## Project snapshot

| Question | Answer |
|---|---|
| What did I build? | A next-word candidate system combining an LSTM, a pruned backoff 5-gram model, a current-document cache, and a lightweight ranker/confidence gate. |
| Why did I build it? | I wanted useful writing suggestions without sending private notes to a large cloud model. |
| What data did I use? | WikiText-103 for a general language base plus four deliberately non-personal categories extracted from my own notes. |
| What happened? | The hybrid broadened candidate coverage, but the final suggestions were still far below the quality needed for an always-on writing tool. |
| Current status | Paused after evaluation. The next project narrows the problem to structured KaTeX completion. |

## Why this project exists

The original question was whether a relatively small recurrent language model
could provide useful autocomplete inside a local-first notes app. Large language
models would produce better prose, but they introduce latency, privacy, deployment,
and compute costs that are awkward for suggestions on every keystroke.

Google's Smart Compose work suggested an interesting direction: combine a sequence
model for the immediate prefix with cheap representations of broader context. I
adapted that idea to a personal notes setting and also added traditional n-grams
and a document-local cache.

## What I built

The experiment contains four candidate signals:

1. **LSTM language model** — a weight-tied recurrent model trained on SentencePiece
   tokens, first on the mixed base corpus and then with a short notes adaptation
   stage.
2. **Pruned backoff 5-gram** — a cheap word-level model that handles common local
   phrases well.
3. **Current-document cache** — boosts words and short patterns that already occur
   in the note being edited.
4. **Rank fusion and confidence gate** — merges candidate lists and can avoid
   displaying low-confidence predictions.

The Colab notebook includes checkpoint/resume logic, small-run validation, full
training, adaptation, evaluation exports, and inference utilities. A localhost-only
web UI was added so the model could be judged as an autocomplete product instead
of only through loss and perplexity.

## Dataset and privacy choices

The local corpus deliberately excludes journals, relationships, therapy, finances,
health trackers, family notes, assistant-generated conversations, copied papers,
attachments, and the `Stat-map` vault.

Only four user-authored categories were included:

- technical brainstorming;
- design decisions;
- short explanations; and
- project ideas.

The dataset builder removes Markdown control syntax, code, formulas, and obvious
identifiers; keeps provenance and licenses in JSONL; deduplicates normalized
documents; and splits at the source-file level so chunks from one note do not leak
between training and evaluation.

See [the dataset documentation](data/next_word_v1/README.md) for the exact policy
and generated outputs.

## Results

The most useful local diagnostic sampled 100 next-word positions from three held-
out local documents. These numbers are small-sample engineering results, not a
general benchmark.

| Candidate source | Top-1 recall | Top-5 oracle recall | Top-10 oracle recall |
|---|---:|---:|---:|
| LSTM | 13% | 25% | 29% |
| 5-gram | 14% | 28% | 37% |
| Document cache | 15% | 29% | 36% |
| Combined candidate pool | 26% | 40% | 48% |

The saved adapted validation export gave 20% top-1 exact accuracy for the active
hybrid ranker, compared with 13% for the LSTM, 14% for the n-gram, and 16% for the
cache on the same 100 positions.

The important result is not that the system failed completely. Each source found
different correct words, so the hybrid idea was justified. The problem was ranking
and ambiguity: even when the correct word appeared somewhere in the candidate
pool, the system often could not identify it confidently enough to show as the
first suggestion.

The evaluation source is `artifacts/test_2/local_experiments_bw10/` and
`artifacts/test_2/validation_predictions_adapt.csv`. These generated artifacts may
be excluded from Git because the model bundle is large; the reproducible evaluator
is `local_candidate_oracle.py`.

## Problems I faced

### The training distribution did not match the product

WikiText improved general language coverage but does not resemble unfinished
personal notes. The local corpus was much closer to the target style, but far too
small to teach every plausible continuation.

### “Next word” is intrinsically ambiguous

Many different words are sensible after a prose prefix. Exact-match accuracy
therefore understates some useful suggestions, while a suggestion that is merely
grammatical can still feel irrelevant to the author.

### Increasing model size was not the main bottleneck

The LSTM was only one weak signal among several. More parameters would increase
training and inference cost without fixing target ambiguity, limited personal
data, candidate calibration, or the mismatch between subword generation and
whole-word suggestions.

### Training and experimentation were slow

One Colab T4 run took roughly four hours. That made architectural iteration
expensive, so the notebook gained small-run modes, checkpoints, resume-by-batch,
and exportable evaluation bundles.

### Checkpoints needed portability fixes

A resumed Colab run failed because a deserialized RNG state was no longer a
`torch.ByteTensor`. The restore path had to normalize saved RNG state before
calling PyTorch. This was a useful reminder that a checkpoint is only complete if
it restores optimizer, scheduler, scaler, data position, history, and random state
across environments.

### Local Python environments were easy to mix up

The web app initially could not import SentencePiece even though `pip` reported it
as installed. `pip` was targeting the system interpreter while the app used the
repository virtual environment. The project now documents an explicit `uv pip
install --python ...` command.

### Product testing changed the conclusion

Loss curves and occasional good examples made the model look more promising than
it felt in the editor. The localhost UI showed that the suggestions were not yet
reliable enough for an always-on writing experience.

## What I learned

- A hybrid candidate system is stronger than any of its components, but candidate
  recall does not guarantee good ranking.
- Dataset/product alignment matters more than blindly increasing model size.
- Completion should be evaluated using precision, coverage, acceptance, and
  keystroke savings—not only perplexity or exact next-word accuracy.
- Personal context is valuable when used as a scoped cache or retrieval source.
- A narrower structured language can be a better product problem than unrestricted
  prose generation at this compute budget.

That last lesson led directly to the
[single-line KaTeX autocomplete project](../katex_autocomplete/README.md).

## Repository guide

- `hybrid_next_word_colab.ipynb` — canonical Colab notebook.
- `make_hybrid_notebook.py` — generates the canonical notebook.
- `build_next_word_dataset.py` — builds the privacy-filtered dataset.
- `local_candidate_oracle.py` — evaluates candidate recall locally.
- `smoke_test_hybrid_notebook.py` — small end-to-end notebook smoke test.
- `update_current_notebook.py` — refreshes the active experimental notebook.
- [`local_web/`](local_web/README.md) — localhost-only interface for trying the
  suggestions.
- [`data/next_word_v1/`](data/next_word_v1/README.md) — dataset design and build
  instructions.
- `artifacts/test_2/` — latest local model bundle and evaluation exports; large
  artifacts are intentionally not guaranteed to be committed.

Run project scripts from this directory so relative paths resolve correctly.

## References

- [Gmail Smart Compose: Real-Time Assisted Writing](https://research.google/pubs/gmail-smart-compose-real-time-assisted-writing/)
  — production completion design, evaluation, and serving constraints.
- [Smart Compose: Using Neural Networks to Help Write Emails](https://research.google/blog/smart-compose-using-neural-networks-to-help-write-emails/)
  — the hybrid bag-of-words plus recurrent-context idea that motivated this
  experiment.
- [SentencePiece](https://arxiv.org/abs/1808.06226) — subword tokenizer used by
  the adapted model bundle.
- [Pointer Sentinel Mixture Models / WikiText](https://arxiv.org/abs/1609.07843)
  — original WikiText corpus paper and motivation for evaluating longer-context
  language models.
- [WikiText dataset card](https://huggingface.co/datasets/Salesforce/wikitext) —
  dataset distribution and license information used by the builder.
- [Long Short-Term Memory](https://doi.org/10.1162/neco.1997.9.8.1735) — original
  LSTM architecture.
- [Using the Output Embedding to Improve Language Models](https://arxiv.org/abs/1608.05859)
  — weight tying between input embeddings and the output classifier.
- [Estimation of Probabilities from Sparse Data for the Language Model Component of a Speech Recognizer](https://doi.org/10.1109/TASSP.1987.1165125)
  — classic backoff language-model reference.

