# Next-word dataset v1

This dataset pack combines a general language-model base with four explicitly
non-personal note categories:

1. `technical_brainstorming`
2. `design_decisions`
3. `short_explanations`
4. `project_ideas`

Personal journals, relationship notes, therapist conversations, finances,
family/assistance notes, health/lifestyle trackers, AI chat responses,
generated reports, copied research papers, code repositories, attachments,
and `Stat-map` are excluded. A mixed Gemini note contributes only its clearly
labelled user-authored prefix; the response section is discarded.

## Build

The builder reads the existing local Hugging Face cache for
`Salesforce/wikitext` (`wikitext-103-raw-v1`). It does not edit the Obsidian
vaults.

```powershell
python build_next_word_dataset.py
```

PyArrow is the only additional runtime dependency because the cached dataset
is stored as Arrow files:

```powershell
python -m pip install pyarrow
```

Generated artifacts are written to `data/next_word_v1/generated/` and ignored
by Git because they are reproducible and relatively large.

## Outputs

The canonical files are JSONL:

- `jsonl/train.jsonl`
- `jsonl/validation.jsonl`
- `jsonl/test.jsonl`
- `jsonl/local_train.jsonl`
- `jsonl/local_validation.jsonl`
- `jsonl/local_test.jsonl`

Each record preserves its source, category, source document, license, content
hash, and word count. Local train/validation/test assignment happens at the
source-file level, so chunks from one note cannot leak across splits.

Flat compatibility corpora are also produced:

- `flat/corpus_pretrain.txt`: approximately 5M WikiText words plus one copy of
  local training documents.
- `flat/corpus_adapt.txt`: a category-balanced local subset mixed with
  approximately the same number of WikiText anchor words. Long study notes are
  capped by a word budget so they do not drown out brainstorm/design/project
  language. This is intended for a short, low-learning-rate adaptation stage,
  not from-scratch training.
- `flat/corpus_experiment_small.txt`: approximately 750K WikiText words plus
  local training documents for quick end-to-end experiments.
- Separate local and base validation/test files.

The JSONL representation should be preferred by future training code because
the existing `encode_corpus.py` flattens document boundaries.

## Cleaning policy

The builder:

- reads UTF-8 explicitly;
- removes YAML frontmatter, code fences, block/inline math, HTML, image embeds,
  and Markdown control syntax;
- keeps readable text from links and inline code names;
- replaces URLs, emails, IP addresses, conservative phone patterns, and
  secret-like assignments with neutral placeholders;
- removes exact normalized duplicate documents;
- rejects any selected path containing a personal-path component;
- uses deterministic source-level splits and verifies content/source leakage.

The full composition and redaction counts are in `generated/manifest.json`.

## Source attribution

WikiText-103 is provided by `Salesforce/wikitext` under CC BY-SA 4.0:
https://huggingface.co/datasets/Salesforce/wikitext

Local notes remain private user-owned material and should not be redistributed.

## Colab experiment

`hybrid_next_word_colab.ipynb` at the repository root trains the document-safe,
weight-tied LSTM and evaluates it together with a pruned word n-gram, current-note
cache, bag-of-words context score, and confidence gate. Copy this generated data
directory into the same Google Drive project before running the notebook; the
large generated files are intentionally not committed to Git.
