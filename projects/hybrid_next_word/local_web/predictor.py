"""Local inference runtime for the hybrid next-word playground."""

from __future__ import annotations

import gzip
import math
import os
import pickle
import re
import time
from collections import Counter, defaultdict
from pathlib import Path
from typing import Iterable, Sequence

import torch
import torch.nn as nn
import torch.nn.functional as F
import sentencepiece as spm


WORD_RE = re.compile(r"\w+(?:['’\-]\w+)*|[^\w\s]", re.UNICODE)


def word_tokens(text: str) -> list[str]:
    return [token.casefold() for token in WORD_RE.findall(text)]


def detokenize_words(tokens: Sequence[str]) -> str:
    text = " ".join(tokens)
    text = re.sub(r"\s+([.,!?;:%)\]}])", r"\1", text)
    return re.sub(r"([(\[{])\s+", r"\1", text)


def valid_completion_text(text: str) -> bool:
    text = text.strip()
    if not text or not re.match(r"^\w", text, flags=re.UNICODE):
        return False
    if "�" in text or any(ord(character) < 32 for character in text):
        return False
    units = re.findall(r"\w+|[^\w\s]", text.casefold(), flags=re.UNICODE)
    return not any(
        units[index] == units[index + 1] == units[index + 2]
        for index in range(len(units) - 2)
    )


class PrunedBackoffNGram:
    """Small backoff model compatible with the notebook's saved pickle."""

    def __init__(self, max_order: int = 5, discount: float = 0.75):
        self.max_order = max_order
        self.discount = discount
        self.tables: list[dict[tuple[str, ...], Counter]] = [
            dict() for _ in range(max_order + 1)
        ]
        self.vocabulary: set[str] = set()

    def fit(self, documents: Iterable[str], min_count: int = 1):
        mutable = [defaultdict(Counter) for _ in range(self.max_order + 1)]
        for document in documents:
            tokens = ["<s>", *word_tokens(document), "</s>"]
            self.vocabulary.update(tokens[1:-1])
            for index in range(1, len(tokens)):
                target = tokens[index]
                for order in range(1, self.max_order + 1):
                    context_length = order - 1
                    if index - context_length < 0:
                        continue
                    context = (
                        tuple(tokens[index - context_length : index])
                        if context_length
                        else ()
                    )
                    mutable[order][context][target] += 1
        for order in range(1, self.max_order + 1):
            threshold = 1 if order == 1 else min_count
            self.tables[order] = {
                context: Counter(
                    {word: count for word, count in counts.items() if count >= threshold}
                )
                for context, counts in mutable[order].items()
                if any(count >= threshold for count in counts.values())
            }
        return self

    def _probability(self, word: str, history: Sequence[str], order: int) -> float:
        if order <= 1:
            counts = self.tables[1].get((), Counter())
            total = sum(counts.values())
            return (counts.get(word, 0) + 0.1) / (
                total + 0.1 * max(1, len(self.vocabulary) + 1)
            )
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

    def top_next(self, history: Sequence[str], top_k: int = 12):
        candidates: set[str] = set()
        for order in range(self.max_order, 1, -1):
            context = tuple(history[-(order - 1) :])
            counts = self.tables[order].get(context)
            if counts:
                candidates.update(word for word, _ in counts.most_common(top_k * 3))
        candidates.update(
            word for word, _ in self.tables[1].get((), Counter()).most_common(top_k * 3)
        )
        candidates.discard("</s>")
        scored = [
            (word, math.log(max(self.probability(word, history), 1e-12)))
            for word in candidates
        ]
        return sorted(scored, key=lambda item: item[1], reverse=True)[:top_k]

    def generate(
        self, prompt: str, *, top_n: int = 8, max_words: int = 1, beam_width: int = 12
    ) -> list[tuple[str, float]]:
        base_history = word_tokens(prompt)
        beams: list[tuple[list[str], float]] = [([], 0.0)]
        finished: list[tuple[list[str], float]] = []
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
            beams = sorted(
                expanded,
                key=lambda item: item[1] / max(1, len(item[0])),
                reverse=True,
            )[:beam_width]
            if not beams:
                break
        finished.extend(beams)
        unique: dict[str, float] = {}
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


class _CompatibleUnpickler(pickle.Unpickler):
    """Maps notebook-local n-gram classes to this runtime class."""

    def find_class(self, module: str, name: str):
        if name == "PrunedBackoffNGram":
            return PrunedBackoffNGram
        return super().find_class(module, name)


class LocalPredictor:
    def __init__(self, bundle: Path):
        self.bundle = bundle.resolve()
        required = {
            "checkpoint": self.bundle / "adapt_model_only.pt",
            "tokenizer": self.bundle / "notes_bpe_12000.model",
            "ngram": self.bundle / "backoff_5gram.pkl.gz",
        }
        missing = [str(path) for path in required.values() if not path.exists()]
        if missing:
            raise FileNotFoundError("Missing model bundle files:\n" + "\n".join(missing))

        torch.set_num_threads(max(1, min(8, os.cpu_count() or 1)))
        checkpoint = torch.load(
            required["checkpoint"], map_location="cpu", weights_only=False
        )
        self.config = checkpoint["config"]
        self.tokenizer = spm.SentencePieceProcessor(model_file=str(required["tokenizer"]))
        self.model = LSTMLanguageModel(
            self.config, self.tokenizer.vocab_size(), self.tokenizer.pad_id()
        )
        self.model.load_state_dict(checkpoint["model"])
        self.model.eval()
        with gzip.open(required["ngram"], "rb") as handle:
            self.ngram: PrunedBackoffNGram = _CompatibleUnpickler(handle).load()
        self.parameter_count = sum(parameter.numel() for parameter in self.model.parameters())

    @property
    def metadata(self) -> dict:
        return {
            "parameters": self.parameter_count,
            "vocabulary": self.tokenizer.vocab_size(),
            "embedding_dim": self.config["embedding_dim"],
            "hidden_dim": self.config["hidden_dim"],
            "layers": self.config["num_layers"],
            "device": "CPU",
        }

    def _is_word_start(self, token_id: int) -> bool:
        return self.tokenizer.id_to_piece(int(token_id)).startswith("▁")

    @torch.inference_mode()
    def lstm_candidates(
        self,
        prompt: str,
        *,
        top_n: int = 8,
        beam_width: int = 10,
        max_new_tokens: int = 18,
        max_words: int = 1,
    ) -> list[tuple[str, float]]:
        encoded = self.tokenizer.encode(prompt, out_type=int)
        prompt_ids = [self.tokenizer.bos_id(), *encoded[-384:]]
        input_ids = torch.tensor([prompt_ids], dtype=torch.long)
        logits, hidden = self.model(input_ids)
        first_log_probs = F.log_softmax(logits[0, -1].float(), dim=-1)
        beams = [([], 0.0, 0, hidden, first_log_probs)]
        finished: dict[str, float] = {}

        for _ in range(max_new_tokens):
            expansion_specs = []
            for beam_index, (generated, score, starts, state, next_probs) in enumerate(beams):
                search_probs = next_probs.clone()
                for previous_id, count in Counter(generated[-12:]).items():
                    search_probs[previous_id] -= 0.8 * count
                values, ids = torch.topk(search_probs, beam_width)
                for value, token_id in zip(values.tolist(), ids.tolist()):
                    token_id = int(token_id)
                    if token_id in {
                        self.tokenizer.pad_id(),
                        self.tokenizer.unk_id(),
                        self.tokenizer.bos_id(),
                    }:
                        continue
                    begins_word = self._is_word_start(token_id)
                    if not generated:
                        decoded = self.tokenizer.decode([token_id]).strip()
                        if not begins_word or not re.match(r"^\w", decoded, flags=re.UNICODE):
                            continue
                    next_score = score + float(value)
                    if begins_word and starts >= max_words and generated:
                        text = self.tokenizer.decode(generated).strip()
                        if valid_completion_text(text):
                            finished[text] = max(finished.get(text, -math.inf), next_score)
                        continue
                    if token_id == self.tokenizer.eos_id():
                        text = self.tokenizer.decode(generated).strip()
                        if valid_completion_text(text):
                            finished[text] = max(finished.get(text, -math.inf), next_score)
                        continue
                    expansion_specs.append(
                        (next_score, beam_index, token_id, starts + int(begins_word))
                    )

            expansion_specs.sort(key=lambda item: item[0], reverse=True)
            expansion_specs = expansion_specs[:beam_width]
            if not expansion_specs:
                break
            tokens = torch.tensor([[spec[2]] for spec in expansion_specs], dtype=torch.long)
            h = torch.cat([beams[spec[1]][3][0] for spec in expansion_specs], dim=1)
            c = torch.cat([beams[spec[1]][3][1] for spec in expansion_specs], dim=1)
            token_logits, new_state = self.model(tokens, (h, c))
            distributions = F.log_softmax(token_logits[:, -1].float(), dim=-1)
            new_beams = []
            for child_index, (score, parent_index, token_id, starts) in enumerate(
                expansion_specs
            ):
                generated = [*beams[parent_index][0], token_id]
                state = (
                    new_state[0][:, child_index : child_index + 1].contiguous(),
                    new_state[1][:, child_index : child_index + 1].contiguous(),
                )
                new_beams.append(
                    (generated, score, starts, state, distributions[child_index])
                )
            beams = new_beams

        for generated, score, _, _, _ in beams:
            text = self.tokenizer.decode(generated).strip()
            if valid_completion_text(text):
                finished[text] = max(finished.get(text, -math.inf), score)
        ranked = sorted(
            finished.items(),
            key=lambda item: item[1]
            / max(1, len(self.tokenizer.encode(item[0], out_type=int))),
            reverse=True,
        )
        return ranked[:top_n]

    def predict(
        self, text: str, *, mode: str = "lstm", max_words: int = 1, top_n: int = 5
    ) -> dict:
        started = time.perf_counter()
        mode = mode if mode in {"lstm", "hybrid"} else "lstm"
        max_words = max(1, min(3, int(max_words)))
        top_n = max(1, min(8, int(top_n)))
        context = text[-20_000:]
        prompt = text[-8_000:]

        lstm = self.lstm_candidates(
            prompt, top_n=max(10, top_n), max_words=max_words
        )
        if mode == "lstm":
            rows = [
                {"text": candidate, "sources": ["lstm"], "score": round(score, 4)}
                for candidate, score in lstm[:top_n]
            ]
        else:
            cache = PrunedBackoffNGram(max_order=4, discount=0.5).fit([context])
            source_candidates = {
                "lstm": lstm,
                "ngram": self.ngram.generate(
                    prompt, top_n=10, max_words=max_words, beam_width=12
                ),
                "cache": cache.generate(
                    prompt, top_n=10, max_words=max_words, beam_width=12
                ),
            }
            pool: dict[str, dict] = {}
            source_weights = {"lstm": 1.0, "ngram": 1.0, "cache": 1.0}
            for source, candidates in source_candidates.items():
                for rank, (candidate, _) in enumerate(candidates, start=1):
                    candidate = candidate.strip()
                    if not valid_completion_text(candidate):
                        continue
                    key = candidate.casefold()
                    row = pool.setdefault(
                        key, {"text": candidate, "sources": [], "score": 0.0}
                    )
                    row["sources"].append(source)
                    row["score"] += source_weights[source] / (rank + 1.0)
            for row in pool.values():
                row["score"] += 0.08 * (len(row["sources"]) - 1)
                row["score"] = round(row["score"], 4)
            rows = sorted(pool.values(), key=lambda row: row["score"], reverse=True)[:top_n]

        return {
            "suggestion": rows[0]["text"] if rows else None,
            "candidates": rows,
            "mode": mode,
            "max_words": max_words,
            "latency_ms": round((time.perf_counter() - started) * 1000, 1),
        }
