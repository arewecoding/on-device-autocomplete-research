"""Measure word-level candidate recall for the exported hybrid model bundle.

This is evaluation-only. It recreates the balanced validation cut points used by
the Colab notebook, generates ranked whole-word candidates from the adapted
LSTM, global n-gram, and current-document cache, and writes compact CSV/JSON
reports under artifacts/test_2/local_experiments.
"""

from __future__ import annotations

import argparse
import gzip
import json
import math
import os
import pickle
import random
import re
import time
from collections import Counter, defaultdict
from pathlib import Path
from typing import Iterable, Sequence

import torch
import torch.nn as nn
import torch.nn.functional as F
import numpy as np
import pandas as pd
import sentencepiece as spm
from tqdm.auto import tqdm


ROOT = Path(__file__).resolve().parent
DEFAULT_BUNDLE = ROOT / "artifacts" / "test_2" / "local_eval_bundle"
DEFAULT_OUTPUT = ROOT / "artifacts" / "test_2" / "local_experiments"
LOCAL_VALIDATION = ROOT / "data" / "next_word_v1" / "generated" / "jsonl" / "local_validation.jsonl"
WORD_RE = re.compile(r"\w+(?:['’\-]\w+)*|[^\w\s]", re.UNICODE)


def word_tokens(text: str) -> list[str]:
    return [token.casefold() for token in WORD_RE.findall(text)]


def first_word(text: str) -> str:
    tokens = word_tokens(text)
    return tokens[0] if tokens else ""


def detokenize_words(tokens: Sequence[str]) -> str:
    text = " ".join(tokens)
    text = re.sub(r"\s+([.,!?;:%)\]\}])", r"\1", text)
    text = re.sub(r"([\(\[\{])\s+", r"\1", text)
    return text


class PrunedBackoffNGram:
    """Definition required both for inference and for loading the notebook pickle."""

    def __init__(self, max_order: int = 5, discount: float = 0.75):
        self.max_order = max_order
        self.discount = discount
        self.tables: list[dict[tuple[str, ...], Counter]] = [dict() for _ in range(max_order + 1)]
        self.vocabulary: set[str] = set()

    def fit(
        self,
        documents: Iterable[str],
        max_words: int | None = None,
        min_count: int = 2,
        verbose: bool = False,
    ):
        mutable = [defaultdict(Counter) for _ in range(self.max_order + 1)]
        seen = 0
        iterator = tqdm(documents, desc="training cache") if verbose else documents
        for document in iterator:
            tokens = ["<s>", *word_tokens(document), "</s>"]
            if max_words is not None and seen >= max_words:
                break
            if max_words is not None:
                tokens = tokens[: max(2, max_words - seen + 1)]
            seen += max(0, len(tokens) - 2)
            self.vocabulary.update(tokens[1:-1])
            for index in range(1, len(tokens)):
                target = tokens[index]
                for order in range(1, self.max_order + 1):
                    context_length = order - 1
                    if index - context_length < 0:
                        continue
                    context = tuple(tokens[index - context_length : index]) if context_length else ()
                    mutable[order][context][target] += 1
        for order in range(1, self.max_order + 1):
            threshold = 1 if order == 1 else min_count
            table = {}
            for context, counts in mutable[order].items():
                kept = Counter({word: count for word, count in counts.items() if count >= threshold})
                if kept:
                    table[context] = kept
            self.tables[order] = table
        return self

    def _probability(self, word: str, history: Sequence[str], order: int) -> float:
        if order <= 1:
            counts = self.tables[1].get((), Counter())
            total = sum(counts.values())
            return (counts.get(word, 0) + 0.1) / (total + 0.1 * max(1, len(self.vocabulary) + 1))
        context = tuple(history[-(order - 1) :])
        counts = self.tables[order].get(context)
        if not counts:
            return self._probability(word, history, order - 1)
        total = sum(counts.values())
        observed = counts.get(word, 0)
        backoff_weight = min(1.0, self.discount * len(counts) / max(1, total))
        lower = self._probability(word, history, order - 1)
        return max(0.0, observed - self.discount) / total + backoff_weight * lower

    def probability(self, word: str, history: Sequence[str]) -> float:
        return self._probability(word.casefold(), history, self.max_order)

    def top_next(self, history: Sequence[str], top_k: int = 30) -> list[tuple[str, float]]:
        candidates: set[str] = set()
        for order in range(self.max_order, 1, -1):
            context = tuple(history[-(order - 1) :])
            counts = self.tables[order].get(context)
            if counts:
                candidates.update(word for word, _ in counts.most_common(top_k * 3))
        candidates.update(word for word, _ in self.tables[1].get((), Counter()).most_common(top_k * 3))
        candidates.discard("</s>")
        scored = [(word, math.log(max(self.probability(word, history), 1e-12))) for word in candidates]
        return sorted(scored, key=lambda item: item[1], reverse=True)[:top_k]

    def generate(self, prompt: str, top_n: int = 30, max_words: int = 1, beam_width: int = 30):
        base_history = word_tokens(prompt)
        beams = [([], 0.0)]
        finished = []
        for _ in range(max_words):
            expanded = []
            for generated, score in beams:
                history = [*base_history, *generated]
                for word, log_probability in self.top_next(history, top_k=beam_width):
                    new_words = [*generated, word]
                    new_score = score + log_probability
                    expanded.append((new_words, new_score))
                    if word in {".", "!", "?", ";"}:
                        finished.append((new_words, new_score))
            beams = sorted(expanded, key=lambda item: item[1] / len(item[0]), reverse=True)[:beam_width]
            finished.extend(beams)
        unique = {}
        for words, score in finished:
            text = detokenize_words(words)
            unique[text] = max(unique.get(text, -math.inf), score / max(1, len(words)))
        return sorted(unique.items(), key=lambda item: item[1], reverse=True)[:top_n]


class LSTMLanguageModel(nn.Module):
    def __init__(self, config: dict, vocab_size: int, pad_id: int):
        super().__init__()
        embedding_dim = config["embedding_dim"]
        hidden_dim = config["hidden_dim"]
        num_layers = config["num_layers"]
        dropout = config["dropout"]
        self.embedding = nn.Embedding(vocab_size, embedding_dim, padding_idx=pad_id)
        self.input_dropout = nn.Dropout(dropout)
        self.lstm = nn.LSTM(
            input_size=embedding_dim,
            hidden_size=hidden_dim,
            num_layers=num_layers,
            dropout=dropout if num_layers > 1 else 0.0,
            batch_first=True,
        )
        self.output_dropout = nn.Dropout(dropout)
        self.hidden_to_embedding = nn.Linear(hidden_dim, embedding_dim, bias=False)
        self.output_bias = nn.Parameter(torch.zeros(vocab_size))

    def forward(self, token_ids: torch.Tensor, hidden=None):
        embedded = self.input_dropout(self.embedding(token_ids))
        output, hidden = self.lstm(embedded, hidden)
        projected = self.hidden_to_embedding(self.output_dropout(output))
        logits = F.linear(projected, self.embedding.weight, self.output_bias)
        return logits, hidden


def valid_completion_text(text: str) -> bool:
    text = text.strip()
    if not text or not re.match(r"^\w", text, flags=re.UNICODE):
        return False
    if "�" in text or any(ord(character) < 32 for character in text):
        return False
    if re.search(r"(?:[.!?]\s*[A-Za-z]){3,}", text):
        return False
    if re.search(r"(?:['’][A-Za-z]+){2,}", text):
        return False
    units = re.findall(r"\w+|[^\w\s]", text.casefold(), flags=re.UNICODE)
    if any(units[index] == units[index + 1] == units[index + 2] for index in range(len(units) - 2)):
        return False
    return True


def sample_next_word_examples(documents: Sequence[str], count: int, seed: int) -> list[dict]:
    rng = random.Random(seed)
    candidates_by_document: list[list[dict]] = []
    for document_index, document in enumerate(documents):
        document_candidates = []
        matches = list(WORD_RE.finditer(document))
        for word_index in range(8, len(matches)):
            target = matches[word_index].group(0)
            if not re.match(r"\w", target, re.UNICODE):
                continue
            cut = matches[word_index].start()
            document_candidates.append(
                {
                    "document_index": document_index,
                    "prompt": document[max(0, cut - 1_500) : cut],
                    "target": target.casefold(),
                    "document_context": document[max(0, cut - 4_000) : cut],
                }
            )
        rng.shuffle(document_candidates)
        if document_candidates:
            candidates_by_document.append(document_candidates)
    rng.shuffle(candidates_by_document)
    selected = []
    cursor = 0
    while len(selected) < count:
        added = False
        for document_candidates in candidates_by_document:
            if cursor < len(document_candidates):
                selected.append(document_candidates[cursor])
                added = True
                if len(selected) == count:
                    break
        if not added:
            break
        cursor += 1
    rng.shuffle(selected)
    return selected


def ranked_unique_words(candidates: Sequence[tuple[str, float]], limit: int = 10) -> list[str]:
    words = []
    seen = set()
    for text, _ in candidates:
        if not valid_completion_text(text):
            continue
        word = first_word(text)
        if word and word not in seen:
            seen.add(word)
            words.append(word)
        if len(words) == limit:
            break
    return words


def main() -> None:
    parser = argparse.ArgumentParser()
    parser.add_argument("--bundle", type=Path, default=DEFAULT_BUNDLE)
    parser.add_argument("--output", type=Path, default=DEFAULT_OUTPUT)
    parser.add_argument("--examples", type=int, default=100)
    parser.add_argument("--beam-width", type=int, default=20)
    parser.add_argument("--max-new-tokens", type=int, default=14)
    args = parser.parse_args()
    args.output.mkdir(parents=True, exist_ok=True)

    torch.set_num_threads(max(1, min(8, os.cpu_count() or 1)))
    checkpoint = torch.load(args.bundle / "adapt_model_only.pt", map_location="cpu", weights_only=False)
    tokenizer = spm.SentencePieceProcessor(model_file=str(args.bundle / "notes_bpe_12000.model"))
    model = LSTMLanguageModel(checkpoint["config"], tokenizer.vocab_size(), tokenizer.pad_id())
    model.load_state_dict(checkpoint["model"])
    model.eval()
    with gzip.open(args.bundle / "backoff_5gram.pkl.gz", "rb") as handle:
        ngram_model: PrunedBackoffNGram = pickle.load(handle)

    rows = [json.loads(line) for line in LOCAL_VALIDATION.read_text(encoding="utf-8").splitlines() if line]
    documents = [row["text"] for row in rows]
    examples = sample_next_word_examples(documents, args.examples, checkpoint["config"]["seed"] + 99)
    print(
        f"Loaded {sum(parameter.numel() for parameter in model.parameters()):,} parameters; "
        f"evaluating {len(examples)} balanced examples on CPU"
    )

    def is_word_start(token_id: int) -> bool:
        return tokenizer.id_to_piece(int(token_id)).startswith("▁")

    @torch.inference_mode()
    def lstm_candidates(prompt: str) -> list[tuple[str, float]]:
        prompt_ids = [tokenizer.bos_id(), *tokenizer.encode(prompt, out_type=int)]
        input_ids = torch.tensor([prompt_ids], dtype=torch.long)
        logits, hidden = model(input_ids)
        first_log_probs = F.log_softmax(logits[0, -1].float(), dim=-1)
        beams = [([], 0.0, 0, hidden, first_log_probs)]
        finished: dict[str, float] = {}

        for _ in range(args.max_new_tokens):
            expansion_specs = []
            for beam_index, (generated, score, starts, state, next_log_probs) in enumerate(beams):
                search_log_probs = next_log_probs.clone()
                for previous_id, repeat_count in Counter(generated[-12:]).items():
                    search_log_probs[previous_id] -= 0.8 * repeat_count
                values, ids = torch.topk(search_log_probs, args.beam_width)
                for value, token_id in zip(values.tolist(), ids.tolist()):
                    token_id = int(token_id)
                    if token_id in {tokenizer.pad_id(), tokenizer.unk_id(), tokenizer.bos_id()}:
                        continue
                    begins_word = is_word_start(token_id)
                    if not generated:
                        decoded_first = tokenizer.decode([token_id]).strip()
                        if not begins_word or not re.match(r"^\w", decoded_first, flags=re.UNICODE):
                            continue
                    if begins_word and starts >= 1 and generated:
                        text = tokenizer.decode(generated).strip()
                        if valid_completion_text(text):
                            finished[text] = max(finished.get(text, -math.inf), score + value)
                        continue
                    if token_id == tokenizer.eos_id():
                        text = tokenizer.decode(generated).strip()
                        if valid_completion_text(text):
                            finished[text] = max(finished.get(text, -math.inf), score + value)
                        continue
                    expansion_specs.append((score + value, beam_index, token_id, starts + int(begins_word)))

            expansion_specs.sort(key=lambda item: item[0], reverse=True)
            expansion_specs = expansion_specs[: args.beam_width]
            if not expansion_specs:
                break

            tokens = torch.tensor([[spec[2]] for spec in expansion_specs], dtype=torch.long)
            h = torch.cat([beams[spec[1]][3][0] for spec in expansion_specs], dim=1)
            c = torch.cat([beams[spec[1]][3][1] for spec in expansion_specs], dim=1)
            token_logits, new_state = model(tokens, (h, c))
            distributions = F.log_softmax(token_logits[:, -1].float(), dim=-1)

            new_beams = []
            for child_index, (score, parent_index, token_id, starts) in enumerate(expansion_specs):
                generated = [*beams[parent_index][0], token_id]
                state = (
                    new_state[0][:, child_index : child_index + 1].contiguous(),
                    new_state[1][:, child_index : child_index + 1].contiguous(),
                )
                new_beams.append((generated, score, starts, state, distributions[child_index]))
            beams = new_beams

        for generated, score, _, _, _ in beams:
            text = tokenizer.decode(generated).strip()
            if valid_completion_text(text):
                finished[text] = max(finished.get(text, -math.inf), score)
        return sorted(
            finished.items(),
            key=lambda item: item[1] / max(1, len(tokenizer.encode(item[0]))),
            reverse=True,
        )

    output_rows = []
    started = time.time()
    for example in tqdm(examples, desc="local candidate oracle"):
        cache_model = PrunedBackoffNGram(max_order=4, discount=0.5).fit(
            [example["document_context"]], min_count=1, verbose=False
        )
        lstm_words = ranked_unique_words(lstm_candidates(example["prompt"]), 10)
        ngram_words = ranked_unique_words(
            ngram_model.generate(example["prompt"], top_n=30, max_words=1, beam_width=30), 10
        )
        cache_words = ranked_unique_words(
            cache_model.generate(example["prompt"], top_n=30, max_words=1, beam_width=30), 10
        )
        output_rows.append(
            {
                "document_index": example["document_index"],
                "prompt_tail": example["prompt"][-160:].replace("\n", " "),
                "target": example["target"],
                "lstm_candidates": lstm_words,
                "ngram_candidates": ngram_words,
                "cache_candidates": cache_words,
            }
        )

    ks = (1, 3, 5, 10)
    summary_rows = []
    for source in ("lstm", "ngram", "cache"):
        for k in ks:
            hits = sum(row["target"] in row[f"{source}_candidates"][:k] for row in output_rows)
            summary_rows.append({"source": source, "k": k, "hits": hits, "recall": hits / len(output_rows)})
    for k in ks:
        hits = sum(
            row["target"]
            in set(row["lstm_candidates"][:k] + row["ngram_candidates"][:k] + row["cache_candidates"][:k])
            for row in output_rows
        )
        summary_rows.append({"source": "combined", "k": k, "hits": hits, "recall": hits / len(output_rows)})

    summary = pd.DataFrame(summary_rows)
    print("\n", summary.pivot(index="source", columns="k", values="recall").to_string(float_format=lambda x: f"{x:.1%}"))
    elapsed = time.time() - started
    print(f"\nCompleted in {elapsed:.1f}s ({elapsed / len(output_rows):.2f}s/example)")

    detailed_path = args.output / "candidate_oracle_details.jsonl"
    with detailed_path.open("w", encoding="utf-8", newline="\n") as handle:
        for row in output_rows:
            handle.write(json.dumps(row, ensure_ascii=False) + "\n")
    summary.to_csv(args.output / "candidate_oracle_summary.csv", index=False)

    per_document = []
    for document_index in sorted({row["document_index"] for row in output_rows}):
        subset = [row for row in output_rows if row["document_index"] == document_index]
        for k in ks:
            hits = sum(
                row["target"]
                in set(row["lstm_candidates"][:k] + row["ngram_candidates"][:k] + row["cache_candidates"][:k])
                for row in subset
            )
            per_document.append(
                {"document_index": document_index, "k": k, "examples": len(subset), "hits": hits, "recall": hits / len(subset)}
            )
    pd.DataFrame(per_document).to_csv(args.output / "candidate_oracle_by_document.csv", index=False)
    print("Saved reports to", args.output)


if __name__ == "__main__":
    main()
