"""Generate the Colab notebook used by this experiment.

Keeping the notebook source here makes the large JSON artifact reproducible and
lets us syntax-check every code cell before handing it off.
"""

from __future__ import annotations

import json
from pathlib import Path


ROOT = Path(__file__).resolve().parent
OUTPUT = ROOT / "hybrid_next_word_colab.ipynb"


def markdown(source: str) -> dict:
    return {"cell_type": "markdown", "metadata": {}, "source": source.strip() + "\n"}


def code(source: str) -> dict:
    return {
        "cell_type": "code",
        "execution_count": None,
        "metadata": {},
        "outputs": [],
        "source": source.strip() + "\n",
    }


cells = [
    markdown(
        r"""
# Hybrid next-word predictor — Colab training notebook

This notebook builds the first serious experiment for the notes application:

1. one SentencePiece tokenizer shared by training and inference;
2. a document-safe, weight-tied LSTM language model;
3. atomic Google Drive checkpoints that resume model, optimizer, scheduler,
   mixed-precision scaler, epoch/batch position, and random-number state;
4. a small pruned word n-gram model and a per-document recency cache;
5. candidate ranking using LSTM, n-gram, cache, and document-context scores;
6. selective evaluation: exact next-word precision versus suggestion coverage.

The target is **not** “suggest after every keystroke.” The target is high quality
among the occasions where the confidence gate chooses to show a suggestion.

## Before running

- In Colab choose **Runtime → Change runtime type → T4 GPU**.
- Put this project (including `data/next_word_v1/generated`) in Google Drive.
- Set `DRIVE_PROJECT_DIR` in the configuration cell.
- Run the notebook top to bottom once with `RUN_STAGE = "small"`.
- A later full run uses `RUN_STAGE = "pretrain"`; adaptation uses
  `RUN_STAGE = "adapt"` and initializes from the pretraining checkpoint.

WikiText is CC BY-SA 4.0. Local-note records are private and must not be shared.
"""
    ),
    code(
        r"""
# Colab already includes PyTorch, NumPy, pandas, and tqdm.
%pip -q install "sentencepiece>=0.2.0"
"""
    ),
    code(
        r"""
from __future__ import annotations

import dataclasses
import gc
import gzip
import hashlib
import json
import math
import os
import pickle
import random
import re
import shutil
import time
from collections import Counter, defaultdict
from dataclasses import asdict, dataclass
from pathlib import Path
from typing import Iterable, Iterator, Sequence

import torch
import torch.nn as nn
import torch.nn.functional as F
import numpy as np
import pandas as pd
import sentencepiece as spm
from torch.utils.data import DataLoader, Dataset
from tqdm.auto import tqdm

try:
    from google.colab import drive
    IN_COLAB = True
except ImportError:
    IN_COLAB = False

print("PyTorch:", torch.__version__)
print("CUDA available:", torch.cuda.is_available())
if torch.cuda.is_available():
    print("GPU:", torch.cuda.get_device_name(0))
"""
    ),
    markdown(
        r"""
## 1. Configuration and Drive layout

Large source text and durable artifacts live in Drive. Checkpoint writes are
atomic (`temporary file → replace`) so an interrupted write cannot corrupt the
last good checkpoint. Saving every few hundred updates is intentional: saving
every batch to Drive would be slow and would shorten Drive's patience.
"""
    ),
    code(
        r"""
if IN_COLAB:
    drive.mount("/content/drive")

# EDIT THIS if the project is somewhere else in Drive.
DRIVE_PROJECT_DIR = Path("/content/drive/MyDrive/next_word_predictor") if IN_COLAB else Path.cwd()

@dataclass(frozen=True)
class Config:
    run_stage: str = "small"       # "small", "pretrain", or "adapt"
    run_name: str = "hybrid_lstm_v1"
    seed: int = 3407

    vocab_size: int = 12_000
    embedding_dim: int = 256
    hidden_dim: int = 512
    num_layers: int = 2
    dropout: float = 0.20
    sequence_length: int = 128

    batch_size: int = 64
    grad_accum_steps: int = 1
    epochs_small: int = 3
    epochs_pretrain: int = 6
    epochs_adapt: int = 8
    learning_rate_small: float = 2e-3
    learning_rate_pretrain: float = 2e-3
    learning_rate_adapt: float = 2e-4
    weight_decay: float = 0.01
    grad_clip: float = 1.0
    warmup_fraction: float = 0.05
    checkpoint_every_steps: int = 500
    # These arrays are already memory-resident. Zero workers avoids Colab's
    # occasional multiprocessing cleanup errors without materially slowing this run.
    num_workers: int = 0
    use_amp: bool = True

    # Set true for a quick wiring test. It intentionally trains very little.
    smoke_test: bool = False
    smoke_train_documents: int = 12
    smoke_validation_documents: int = 4
    smoke_max_steps: int = 25

    # The Python n-gram is deliberately bounded. The LSTM sees the full stage.
    ngram_order: int = 5
    ngram_max_base_words: int = 250_000
    ngram_discount: float = 0.75

    # Until pretraining proves that the neural source is stronger, keep the
    # ranker conservative and let the two better small-run baselines lead.
    rank_lstm_weight: float = 0.25
    rank_ngram_weight: float = 0.35
    rank_cache_weight: float = 0.30
    rank_bow_weight: float = 0.10

CFG = Config()
assert CFG.run_stage in {"small", "pretrain", "adapt"}

PROJECT_DIR = DRIVE_PROJECT_DIR
DATA_DIR = PROJECT_DIR / "data" / "next_word_v1" / "generated"
ARTIFACT_DIR = PROJECT_DIR / "artifacts" / CFG.run_name
TOKENIZER_DIR = ARTIFACT_DIR / "tokenizer"
TOKEN_CACHE_DIR = ARTIFACT_DIR / "token_cache"
CHECKPOINT_STAGE = f"{CFG.run_stage}_smoke" if CFG.smoke_test else CFG.run_stage
CHECKPOINT_DIR = ARTIFACT_DIR / "checkpoints" / CHECKPOINT_STAGE
NGRAM_DIR = ARTIFACT_DIR / "ngram"
for directory in (TOKENIZER_DIR, TOKEN_CACHE_DIR, CHECKPOINT_DIR, NGRAM_DIR):
    directory.mkdir(parents=True, exist_ok=True)

required = [
    DATA_DIR / "manifest.json",
    DATA_DIR / "jsonl" / "train.jsonl",
    DATA_DIR / "jsonl" / "local_train.jsonl",
    DATA_DIR / "jsonl" / "local_validation.jsonl",
    DATA_DIR / "jsonl" / "validation.jsonl",
    DATA_DIR / "flat" / "corpus_experiment_small.txt",
    DATA_DIR / "flat" / "corpus_adapt.txt",
    DATA_DIR / "flat" / "validation_local.txt",
    DATA_DIR / "flat" / "validation_base.txt",
]
missing = [str(path) for path in required if not path.exists()]
if missing:
    raise FileNotFoundError(
        "Dataset files are missing. Copy data/next_word_v1/generated into the Drive project.\n"
        + "\n".join(missing)
    )

DEVICE = torch.device("cuda" if torch.cuda.is_available() else "cpu")
AMP_ENABLED = bool(CFG.use_amp and DEVICE.type == "cuda")
print("Project:", PROJECT_DIR)
print("Stage:", CFG.run_stage, "| Device:", DEVICE, "| AMP:", AMP_ENABLED)
"""
    ),
    code(
        r"""
def seed_everything(seed: int) -> None:
    random.seed(seed)
    np.random.seed(seed)
    torch.manual_seed(seed)
    if torch.cuda.is_available():
        torch.cuda.manual_seed_all(seed)

seed_everything(CFG.seed)
torch.backends.cudnn.benchmark = True

def read_jsonl(path: Path) -> list[dict]:
    with path.open("r", encoding="utf-8") as handle:
        return [json.loads(line) for line in handle if line.strip()]

def read_flat_documents(path: Path) -> list[str]:
    # The dataset builder separates source documents with one blank line.
    text = path.read_text(encoding="utf-8")
    return [part.strip() for part in re.split(r"\n\s*\n", text) if part.strip()]

def stage_documents(stage: str) -> tuple[list[str], list[str], list[str]]:
    if stage == "small":
        train = read_flat_documents(DATA_DIR / "flat" / "corpus_experiment_small.txt")
    elif stage == "pretrain":
        train = [row["text"] for row in read_jsonl(DATA_DIR / "jsonl" / "train.jsonl")]
    else:
        train = read_flat_documents(DATA_DIR / "flat" / "corpus_adapt.txt")

    # JSONL preserves true source-document boundaries. The flat files cannot do
    # this unambiguously because note text itself can contain blank lines.
    local_val = [
        row["text"] for row in read_jsonl(DATA_DIR / "jsonl" / "local_validation.jsonl")
    ]
    base_val = [
        row["text"]
        for row in read_jsonl(DATA_DIR / "jsonl" / "validation.jsonl")
        if row.get("category") == "general_base"
    ]
    if CFG.smoke_test:
        train = train[: CFG.smoke_train_documents]
        local_val = local_val[: CFG.smoke_validation_documents]
        base_val = base_val[: CFG.smoke_validation_documents]
    return train, local_val, base_val

train_documents, local_validation_documents, base_validation_documents = stage_documents(CFG.run_stage)
print(f"train documents: {len(train_documents):,}")
print(f"local validation documents: {len(local_validation_documents):,}")
print(f"base validation documents: {len(base_validation_documents):,}")
print("sample:", train_documents[0][:300].replace("\n", " "))
"""
    ),
    markdown(
        r"""
## 2. One tokenizer for both training and inference

SentencePiece marks word starts explicitly and provides byte fallback for new
symbols. The tokenizer is trained once, saved in Drive, and reused by every
stage. This removes the train/inference tokenization mismatch from the first
experiment.
"""
    ),
    code(
        r"""
TOKENIZER_PREFIX = TOKENIZER_DIR / f"notes_bpe_{CFG.vocab_size}"
TOKENIZER_MODEL = TOKENIZER_PREFIX.with_suffix(".model")

def tokenizer_sentences(path: Path, max_chars: int = 2_000) -> Iterator[str]:
    # SentencePiece expects sentence-sized samples, not giant article lines.
    for document in read_flat_documents(path):
        for paragraph in document.splitlines():
            paragraph = paragraph.strip()
            while paragraph:
                yield paragraph[:max_chars]
                paragraph = paragraph[max_chars:]

if not TOKENIZER_MODEL.exists():
    tokenizer_source = DATA_DIR / "flat" / "corpus_pretrain.txt"
    print("Training tokenizer from", tokenizer_source)
    spm.SentencePieceTrainer.train(
        sentence_iterator=tokenizer_sentences(tokenizer_source),
        model_prefix=str(TOKENIZER_PREFIX),
        model_type="bpe",
        vocab_size=CFG.vocab_size,
        character_coverage=1.0,
        byte_fallback=True,
        normalization_rule_name="nmt_nfkc",
        pad_id=0,
        unk_id=1,
        bos_id=2,
        eos_id=3,
        pad_piece="<pad>",
        unk_piece="<unk>",
        bos_piece="<bos>",
        eos_piece="<eos>",
        input_sentence_size=2_000_000,
        shuffle_input_sentence=True,
        train_extremely_large_corpus=False,
    )
else:
    print("Reusing", TOKENIZER_MODEL)

SP = spm.SentencePieceProcessor(model_file=str(TOKENIZER_MODEL))
assert SP.pad_id() == 0 and SP.unk_id() == 1 and SP.bos_id() == 2 and SP.eos_id() == 3
assert SP.vocab_size() == CFG.vocab_size, (SP.vocab_size(), CFG.vocab_size)

probe = "The tokenizer must behave identically during training and inference."
probe_ids = SP.encode(probe, out_type=int)
print(SP.encode(probe, out_type=str))
print(SP.decode(probe_ids))
"""
    ),
    markdown(
        r"""
## 3. Document-safe token caches and batches

Each document receives `<bos>` and `<eos>`. Training chunks never cross from
one source document into another. Encoded arrays are cached by a fingerprint of
the tokenizer, stage, and document content, so restarting Colab does not repeat
tokenization unnecessarily.
"""
    ),
    code(
        r"""
def content_fingerprint(name: str, documents: Sequence[str]) -> str:
    digest = hashlib.sha256()
    digest.update(TOKENIZER_MODEL.read_bytes())
    digest.update(name.encode())
    for text in documents:
        digest.update(hashlib.sha256(text.encode("utf-8")).digest())
    return digest.hexdigest()[:16]

def atomic_json(path: Path, value: dict) -> None:
    temporary = path.with_suffix(path.suffix + ".tmp")
    temporary.write_text(json.dumps(value, indent=2), encoding="utf-8")
    os.replace(temporary, path)

def encode_document_cache(name: str, documents: Sequence[str]) -> tuple[np.ndarray, np.ndarray]:
    fingerprint = content_fingerprint(name, documents)
    prefix = TOKEN_CACHE_DIR / f"{name}_{fingerprint}"
    token_path = prefix.with_suffix(".tokens.npy")
    offset_path = prefix.with_suffix(".offsets.npy")
    metadata_path = prefix.with_suffix(".json")

    if token_path.exists() and offset_path.exists() and metadata_path.exists():
        print("Reusing token cache", prefix.name)
        return np.load(token_path), np.load(offset_path)

    encoded: list[list[int]] = []
    total = 0
    offsets = [0]
    for text in tqdm(documents, desc=f"encoding {name}"):
        ids = [SP.bos_id(), *SP.encode(text, out_type=int), SP.eos_id()]
        encoded.append(ids)
        total += len(ids)
        offsets.append(total)

    dtype = np.uint16 if SP.vocab_size() <= np.iinfo(np.uint16).max else np.uint32
    tokens = np.empty(total, dtype=dtype)
    cursor = 0
    for ids in encoded:
        tokens[cursor : cursor + len(ids)] = ids
        cursor += len(ids)

    for destination, array in ((token_path, tokens), (offset_path, np.asarray(offsets, dtype=np.int64))):
        temporary = destination.with_suffix(destination.suffix + ".tmp")
        with temporary.open("wb") as handle:
            np.save(handle, array, allow_pickle=False)
        os.replace(temporary, destination)
    atomic_json(metadata_path, {"name": name, "documents": len(documents), "tokens": int(total)})
    return tokens, np.asarray(offsets, dtype=np.int64)

train_tokens, train_offsets = encode_document_cache(f"{CFG.run_stage}_train", train_documents)
local_val_tokens, local_val_offsets = encode_document_cache("local_validation", local_validation_documents)
base_val_tokens, base_val_offsets = encode_document_cache("base_validation", base_validation_documents)
print(f"train subword tokens: {len(train_tokens):,}")
"""
    ),
    code(
        r"""
class DocumentChunkDataset(Dataset):
    def __init__(self, tokens: np.ndarray, offsets: np.ndarray, sequence_length: int):
        self.tokens = tokens
        self.sequence_length = sequence_length
        chunks: list[tuple[int, int]] = []
        for doc_start, doc_end in zip(offsets[:-1], offsets[1:]):
            for start in range(int(doc_start), int(doc_end) - 1, sequence_length):
                usable = min(sequence_length + 1, int(doc_end) - start)
                if usable >= 2:
                    chunks.append((start, usable))
        self.chunks = chunks

    def __len__(self) -> int:
        return len(self.chunks)

    def __getitem__(self, index: int) -> tuple[torch.Tensor, torch.Tensor]:
        start, usable = self.chunks[index]
        window = np.asarray(self.tokens[start : start + usable], dtype=np.int64)
        inputs = np.full(self.sequence_length, SP.pad_id(), dtype=np.int64)
        targets = np.full(self.sequence_length, -100, dtype=np.int64)
        length = usable - 1
        inputs[:length] = window[:-1]
        targets[:length] = window[1:]
        return torch.from_numpy(inputs), torch.from_numpy(targets)

train_dataset = DocumentChunkDataset(train_tokens, train_offsets, CFG.sequence_length)
local_val_dataset = DocumentChunkDataset(local_val_tokens, local_val_offsets, CFG.sequence_length)
base_val_dataset = DocumentChunkDataset(base_val_tokens, base_val_offsets, CFG.sequence_length)
print("chunks:", {"train": len(train_dataset), "local_val": len(local_val_dataset), "base_val": len(base_val_dataset)})

def make_loader(dataset: Dataset, *, shuffle: bool, epoch: int = 0) -> DataLoader:
    generator = torch.Generator()
    generator.manual_seed(CFG.seed + epoch)
    return DataLoader(
        dataset,
        batch_size=CFG.batch_size,
        shuffle=shuffle,
        generator=generator,
        num_workers=CFG.num_workers,
        pin_memory=(DEVICE.type == "cuda"),
        persistent_workers=(CFG.num_workers > 0),
        drop_last=False,
    )
"""
    ),
    markdown(
        r"""
## 4. Weight-tied LSTM

The decoder projects the 512-dimensional hidden state back to the 256-dimensional
embedding space and reuses the input embedding matrix for output logits. This
reduces parameters and generally helps a compact language model. Padding is
ignored by the loss.
"""
    ),
    code(
        r"""
class LSTMLanguageModel(nn.Module):
    def __init__(self, config: Config, vocab_size: int, pad_id: int):
        super().__init__()
        self.config = config
        self.embedding = nn.Embedding(vocab_size, config.embedding_dim, padding_idx=pad_id)
        self.input_dropout = nn.Dropout(config.dropout)
        self.lstm = nn.LSTM(
            input_size=config.embedding_dim,
            hidden_size=config.hidden_dim,
            num_layers=config.num_layers,
            dropout=config.dropout if config.num_layers > 1 else 0.0,
            batch_first=True,
        )
        self.output_dropout = nn.Dropout(config.dropout)
        self.hidden_to_embedding = nn.Linear(config.hidden_dim, config.embedding_dim, bias=False)
        self.output_bias = nn.Parameter(torch.zeros(vocab_size))
        self.reset_parameters()

    def reset_parameters(self) -> None:
        nn.init.uniform_(self.embedding.weight, -0.1, 0.1)
        with torch.no_grad():
            self.embedding.weight[SP.pad_id()].zero_()
        nn.init.xavier_uniform_(self.hidden_to_embedding.weight)

    def forward(self, token_ids: torch.Tensor, hidden=None):
        embedded = self.input_dropout(self.embedding(token_ids))
        output, hidden = self.lstm(embedded, hidden)
        projected = self.hidden_to_embedding(self.output_dropout(output))
        logits = F.linear(projected, self.embedding.weight, self.output_bias)
        return logits, hidden

model = LSTMLanguageModel(CFG, SP.vocab_size(), SP.pad_id()).to(DEVICE)
parameter_count = sum(parameter.numel() for parameter in model.parameters())
print(f"parameters: {parameter_count:,} ({parameter_count * 4 / 1e6:.1f} MB in fp32)")
"""
    ),
    markdown(
        r"""
## 5. Resumable training

`latest.pt` resumes an interrupted stage. `best.pt` is selected by a mixture of
local validation loss (70%) and general validation loss (30%). Adaptation starts
from the best pretraining checkpoint only when no adaptation checkpoint exists.

Checkpoint compatibility is checked against architecture and tokenizer size.
Changing those values requires a new `run_name`.
"""
    ),
    code(
        r"""
def stage_hyperparameters(stage: str) -> tuple[int, float]:
    if stage == "small":
        return CFG.epochs_small, CFG.learning_rate_small
    if stage == "pretrain":
        return CFG.epochs_pretrain, CFG.learning_rate_pretrain
    return CFG.epochs_adapt, CFG.learning_rate_adapt

epochs, learning_rate = stage_hyperparameters(CFG.run_stage)
updates_per_epoch = math.ceil(len(train_dataset) / CFG.batch_size / CFG.grad_accum_steps)
total_updates = max(1, updates_per_epoch * epochs)
warmup_updates = max(1, int(total_updates * CFG.warmup_fraction))

optimizer = torch.optim.AdamW(model.parameters(), lr=learning_rate, weight_decay=CFG.weight_decay)

def lr_multiplier(step: int) -> float:
    if step < warmup_updates:
        return max(1e-3, step / warmup_updates)
    progress = min(1.0, (step - warmup_updates) / max(1, total_updates - warmup_updates))
    return 0.1 + 0.9 * 0.5 * (1.0 + math.cos(math.pi * progress))

scheduler = torch.optim.lr_scheduler.LambdaLR(optimizer, lr_lambda=lr_multiplier)
scaler = torch.amp.GradScaler("cuda", enabled=AMP_ENABLED)

def capture_rng_state() -> dict:
    return {
        "python": random.getstate(),
        "numpy": np.random.get_state(),
        "torch": torch.get_rng_state(),
        "cuda": torch.cuda.get_rng_state_all() if torch.cuda.is_available() else None,
    }

def restore_rng_state(state: dict) -> None:
    random.setstate(state["python"])
    np.random.set_state(state["numpy"])
    # torch.load(..., map_location=DEVICE) also relocates the saved CPU RNG
    # tensor. PyTorch 2.11's legacy API requires an actual CPU ByteTensor,
    # not merely a generic Tensor whose dtype happens to be uint8.
    cpu_rng_state = torch.ByteTensor(state["torch"].detach().cpu().tolist())
    torch.set_rng_state(cpu_rng_state)
    if torch.cuda.is_available() and state.get("cuda") is not None:
        cuda_rng_states = [
            torch.ByteTensor(item.detach().cpu().tolist())
            for item in state["cuda"]
        ]
        torch.cuda.set_rng_state_all(cuda_rng_states)

def architecture_signature() -> dict:
    return {
        "vocab_size": SP.vocab_size(),
        "embedding_dim": CFG.embedding_dim,
        "hidden_dim": CFG.hidden_dim,
        "num_layers": CFG.num_layers,
        "sequence_length": CFG.sequence_length,
    }

def training_signature() -> dict:
    return {
        "stage": CFG.run_stage,
        "batch_size": CFG.batch_size,
        "grad_accum_steps": CFG.grad_accum_steps,
        "epochs": epochs,
        "learning_rate": learning_rate,
        "total_updates": total_updates,
    }

def atomic_torch_save(value: dict, destination: Path) -> None:
    temporary = destination.with_suffix(destination.suffix + ".tmp")
    torch.save(value, temporary)
    os.replace(temporary, destination)

def save_checkpoint(
    destination: Path,
    *,
    epoch: int,
    next_batch: int,
    global_step: int,
    best_score: float,
    history: list[dict],
) -> None:
    atomic_torch_save(
        {
            "model": model.state_dict(),
            "optimizer": optimizer.state_dict(),
            "scheduler": scheduler.state_dict(),
            "scaler": scaler.state_dict(),
            "epoch": epoch,
            "next_batch": next_batch,
            "global_step": global_step,
            "best_score": best_score,
            "history": history,
            "rng_state": capture_rng_state(),
            "architecture": architecture_signature(),
            "training": training_signature(),
            "config": asdict(CFG),
        },
        destination,
    )

latest_checkpoint = CHECKPOINT_DIR / "latest.pt"
best_checkpoint = CHECKPOINT_DIR / "best.pt"
start_epoch = 0
resume_batch = 0
global_step = 0
best_score = float("inf")
history: list[dict] = []

if latest_checkpoint.exists():
    checkpoint = torch.load(latest_checkpoint, map_location=DEVICE, weights_only=False)
    if checkpoint["architecture"] != architecture_signature():
        raise ValueError("Existing checkpoint architecture differs from this notebook configuration. Use a new run_name.")
    if checkpoint.get("training") != training_signature():
        raise ValueError("Existing checkpoint training settings differ from this run. Restore them or use a new run_name.")
    model.load_state_dict(checkpoint["model"])
    optimizer.load_state_dict(checkpoint["optimizer"])
    scheduler.load_state_dict(checkpoint["scheduler"])
    scaler.load_state_dict(checkpoint["scaler"])
    start_epoch = checkpoint["epoch"]
    resume_batch = checkpoint["next_batch"]
    global_step = checkpoint["global_step"]
    best_score = checkpoint["best_score"]
    history = checkpoint.get("history", [])
    try:
        restore_rng_state(checkpoint["rng_state"])
    except (TypeError, RuntimeError, ValueError) as error:
        # RNG restoration affects exact bit-for-bit continuation, not checkpoint
        # correctness. Deterministic reseeding is a safe compatibility fallback.
        seed_everything(CFG.seed + global_step)
        print(f"RNG state was incompatible with this PyTorch build; deterministically reseeded ({error}).")
    print(f"Resuming epoch {start_epoch + 1}, batch {resume_batch}, update {global_step}")
elif CFG.run_stage == "adapt":
    initial_checkpoint = ARTIFACT_DIR / "checkpoints" / "pretrain" / "best.pt"
    if not initial_checkpoint.exists():
        raise FileNotFoundError(f"Adaptation needs the pretraining checkpoint: {initial_checkpoint}")
    checkpoint = torch.load(initial_checkpoint, map_location=DEVICE, weights_only=False)
    if checkpoint["architecture"] != architecture_signature():
        raise ValueError("Pretraining checkpoint architecture is incompatible with adaptation.")
    model.load_state_dict(checkpoint["model"])
    print("Initialized adaptation from", initial_checkpoint)
else:
    print("Starting a new stage")
"""
    ),
    code(
        r"""
@torch.inference_mode()
def evaluate_loss(dataset: Dataset, description: str) -> tuple[float, float]:
    model.eval()
    total_loss = 0.0
    total_tokens = 0
    loader = make_loader(dataset, shuffle=False)
    for inputs, targets in tqdm(loader, desc=description, leave=False):
        inputs = inputs.to(DEVICE, non_blocking=True)
        targets = targets.to(DEVICE, non_blocking=True)
        with torch.autocast(device_type=DEVICE.type, dtype=torch.float16, enabled=AMP_ENABLED):
            logits, _ = model(inputs)
            loss_sum = F.cross_entropy(
                logits.reshape(-1, SP.vocab_size()),
                targets.reshape(-1),
                ignore_index=-100,
                reduction="sum",
            )
        count = int((targets != -100).sum().item())
        total_loss += float(loss_sum.item())
        total_tokens += count
    average = total_loss / max(1, total_tokens)
    return average, math.exp(min(average, 20.0))

def train() -> list[dict]:
    global start_epoch, resume_batch, global_step, best_score, history

    optimizer.zero_grad(set_to_none=True)
    stop_early = False
    for epoch in range(start_epoch, epochs):
        model.train()
        loader = make_loader(train_dataset, shuffle=True, epoch=epoch)
        progress = tqdm(enumerate(loader), total=len(loader), desc=f"epoch {epoch + 1}/{epochs}")
        running_loss = 0.0
        running_batches = 0
        epoch_started = time.time()

        for batch_index, (inputs, targets) in progress:
            if epoch == start_epoch and batch_index < resume_batch:
                continue

            inputs = inputs.to(DEVICE, non_blocking=True)
            targets = targets.to(DEVICE, non_blocking=True)
            with torch.autocast(device_type=DEVICE.type, dtype=torch.float16, enabled=AMP_ENABLED):
                logits, _ = model(inputs)
                loss = F.cross_entropy(
                    logits.reshape(-1, SP.vocab_size()),
                    targets.reshape(-1),
                    ignore_index=-100,
                )
                scaled_loss = loss / CFG.grad_accum_steps

            scaler.scale(scaled_loss).backward()
            should_update = ((batch_index + 1) % CFG.grad_accum_steps == 0) or (batch_index + 1 == len(loader))
            if should_update:
                scaler.unscale_(optimizer)
                torch.nn.utils.clip_grad_norm_(model.parameters(), CFG.grad_clip)
                scaler.step(optimizer)
                scaler.update()
                optimizer.zero_grad(set_to_none=True)
                scheduler.step()
                global_step += 1

            running_loss += float(loss.item())
            running_batches += 1
            progress.set_postfix(loss=f"{running_loss / running_batches:.3f}", lr=f"{scheduler.get_last_lr()[0]:.2e}")

            if should_update and global_step % CFG.checkpoint_every_steps == 0:
                save_checkpoint(
                    latest_checkpoint,
                    epoch=epoch,
                    next_batch=batch_index + 1,
                    global_step=global_step,
                    best_score=best_score,
                    history=history,
                )

            if CFG.smoke_test and global_step >= CFG.smoke_max_steps:
                stop_early = True
                break

        local_loss, local_ppl = evaluate_loss(local_val_dataset, "local validation")
        base_loss, base_ppl = evaluate_loss(base_val_dataset, "base validation")
        selection_score = 0.7 * local_loss + 0.3 * base_loss
        record = {
            "stage": CFG.run_stage,
            "epoch": epoch + 1,
            "global_step": global_step,
            "train_loss_recent": running_loss / max(1, running_batches),
            "local_val_loss": local_loss,
            "local_val_ppl": local_ppl,
            "base_val_loss": base_loss,
            "base_val_ppl": base_ppl,
            "selection_score": selection_score,
            "minutes": (time.time() - epoch_started) / 60,
        }
        history.append(record)
        print(json.dumps(record, indent=2))

        next_epoch = epoch + 1
        save_checkpoint(
            latest_checkpoint,
            epoch=next_epoch,
            next_batch=0,
            global_step=global_step,
            best_score=min(best_score, selection_score),
            history=history,
        )
        if selection_score < best_score:
            best_score = selection_score
            shutil.copy2(latest_checkpoint, best_checkpoint)
            print("New best checkpoint:", best_checkpoint)

        resume_batch = 0
        if stop_early:
            print("Smoke-test step limit reached.")
            break

    return history

history = train()
REPORT_DIR = ARTIFACT_DIR / "reports"
REPORT_DIR.mkdir(parents=True, exist_ok=True)
history_frame = pd.DataFrame(history)
history_path = REPORT_DIR / f"training_history_{CFG.run_stage}.csv"
history_frame.to_csv(history_path, index=False)
print("Saved", history_path)
history_frame
"""
    ),
    markdown(
        r"""
## 6. Load the best neural checkpoint and generate whole-word candidates

Beam search stops candidates at SentencePiece word boundaries. This avoids
presenting raw BPE fragments as words—the most visible inference bug in the
earlier experiment.
"""
    ),
    code(
        r"""
checkpoint_to_use = best_checkpoint if best_checkpoint.exists() else latest_checkpoint
best_state = torch.load(checkpoint_to_use, map_location=DEVICE, weights_only=False)
model.load_state_dict(best_state["model"])
model.eval()
print("Loaded", checkpoint_to_use)

def is_word_start(token_id: int) -> bool:
    return SP.id_to_piece(int(token_id)).startswith("▁")

def valid_completion_text(text: str) -> bool:
    '''Keep lexical completions and reject common undertrained-beam artifacts.'''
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

@torch.inference_mode()
def lstm_candidates(
    prompt: str,
    *,
    top_n: int = 8,
    beam_width: int = 10,
    max_new_tokens: int = 18,
    max_words: int = 3,
) -> list[tuple[str, float]]:
    prompt_ids = [SP.bos_id(), *SP.encode(prompt, out_type=int)]
    input_ids = torch.tensor([prompt_ids], dtype=torch.long, device=DEVICE)
    logits, hidden = model(input_ids)
    first_log_probs = F.log_softmax(logits[0, -1].float(), dim=-1)

    # generated ids, cumulative log p, completed word starts, hidden, next distribution
    beams = [([], 0.0, 0, hidden, first_log_probs)]
    finished: dict[str, float] = {}

    for _ in range(max_new_tokens):
        expanded = []
        for generated, score, starts, state, next_log_probs in beams:
            search_log_probs = next_log_probs.clone()
            # Discourage the short token loops seen in the small checkpoint.
            for previous_id, count in Counter(generated[-12:]).items():
                search_log_probs[previous_id] -= 0.8 * count
            values, ids = torch.topk(search_log_probs, beam_width)
            for value, token_tensor in zip(values.tolist(), ids.tolist()):
                token_id = int(token_tensor)
                if token_id in {SP.pad_id(), SP.unk_id(), SP.bos_id()}:
                    continue
                begins_word = is_word_start(token_id)
                if not generated:
                    decoded_first = SP.decode([token_id]).strip()
                    if not begins_word or not re.match(r"^\w", decoded_first, flags=re.UNICODE):
                        continue

                # Seeing the next word boundary proves the previous word is complete.
                if begins_word and starts >= max_words and generated:
                    text = SP.decode(generated).strip()
                    if valid_completion_text(text):
                        finished[text] = max(finished.get(text, -math.inf), score + value)
                    continue
                if token_id == SP.eos_id():
                    text = SP.decode(generated).strip()
                    if valid_completion_text(text):
                        finished[text] = max(finished.get(text, -math.inf), score + value)
                    continue

                new_generated = [*generated, token_id]
                new_starts = starts + int(begins_word)
                token_input = torch.tensor([[token_id]], dtype=torch.long, device=DEVICE)
                token_logits, new_state = model(token_input, state)
                distribution = F.log_softmax(token_logits[0, -1].float(), dim=-1)
                expanded.append((new_generated, score + value, new_starts, new_state, distribution))

                piece = SP.id_to_piece(token_id)
                if piece in {".", "!", "?", ",", ";", ":"} and new_starts > 0:
                    text = SP.decode(new_generated).strip()
                    if valid_completion_text(text):
                        finished[text] = max(finished.get(text, -math.inf), score + value)

        beams = sorted(expanded, key=lambda row: row[1], reverse=True)[:beam_width]
        if not beams:
            break

    for generated, score, _, _, _ in beams:
        text = SP.decode(generated).strip()
        if valid_completion_text(text):
            finished[text] = max(finished.get(text, -math.inf), score)

    ranked = sorted(finished.items(), key=lambda item: item[1] / max(1, len(SP.encode(item[0]))), reverse=True)
    return ranked[:top_n]

for prompt in ["The main problem is ", "We need to ", "The model should "]:
    print("\n", repr(prompt), "→", lstm_candidates(prompt, max_words=3)[:5])
"""
    ),
    markdown(
        r"""
## 7. Pruned word n-gram and per-document cache

This is a bounded absolute-discount backoff model, implemented in Python so the
notebook remains portable. It is intentionally trained on all cleaned local
training notes plus only a bounded general sample. It is a useful baseline and
candidate source, but a production build should replace it with a compact
KenLM-style modified Kneser–Ney model.
"""
    ),
    code(
        r"""
WORD_RE = re.compile(r"\w+(?:['’\-]\w+)*|[^\w\s]", re.UNICODE)

def word_tokens(text: str) -> list[str]:
    return [token.casefold() for token in WORD_RE.findall(text)]

def detokenize_words(tokens: Sequence[str]) -> str:
    text = " ".join(tokens)
    text = re.sub(r"\s+([.,!?;:%)\]\}])", r"\1", text)
    text = re.sub(r"([\(\[\{])\s+", r"\1", text)
    return text

class PrunedBackoffNGram:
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
        verbose: bool = True,
    ):
        mutable = [defaultdict(Counter) for _ in range(self.max_order + 1)]
        seen = 0
        iterator = tqdm(documents, desc="training n-gram") if verbose else documents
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
        if verbose:
            print(f"n-gram words seen: {seen:,}; vocabulary: {len(self.vocabulary):,}")
            print("contexts by order:", {order: len(self.tables[order]) for order in range(1, self.max_order + 1)})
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

    def top_next(self, history: Sequence[str], top_k: int = 12) -> list[tuple[str, float]]:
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

    def completion_score(self, prompt: str, completion: str) -> float:
        history = word_tokens(prompt)
        generated = word_tokens(completion)
        if not generated:
            return -30.0
        score = 0.0
        for word in generated:
            score += math.log(max(self.probability(word, history), 1e-12))
            history.append(word)
        return score / len(generated)

    def generate(self, prompt: str, top_n: int = 8, max_words: int = 3, beam_width: int = 12):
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

    def save(self, path: Path) -> None:
        temporary = path.with_suffix(path.suffix + ".tmp")
        with gzip.open(temporary, "wb") as handle:
            pickle.dump(self, handle, protocol=pickle.HIGHEST_PROTOCOL)
        os.replace(temporary, path)

    @staticmethod
    def load(path: Path):
        with gzip.open(path, "rb") as handle:
            return pickle.load(handle)
"""
    ),
    code(
        r"""
ngram_path = NGRAM_DIR / f"backoff_{CFG.ngram_order}gram.pkl.gz"
if ngram_path.exists():
    ngram_model = PrunedBackoffNGram.load(ngram_path)
    print("Reusing", ngram_path)
else:
    local_ngram_documents = [row["text"] for row in read_jsonl(DATA_DIR / "jsonl" / "local_train.jsonl")]
    base_ngram_documents = read_flat_documents(DATA_DIR / "flat" / "corpus_experiment_small.txt")
    # Local documents appear first and therefore are always included in the word budget.
    ngram_model = PrunedBackoffNGram(CFG.ngram_order, CFG.ngram_discount).fit(
        [*local_ngram_documents, *base_ngram_documents],
        max_words=CFG.ngram_max_base_words + sum(len(word_tokens(text)) for text in local_ngram_documents),
        min_count=2,
    )
    ngram_model.save(ngram_path)
    print("Saved", ngram_path)

for prompt in ["the main problem is", "we need to", "the model should"]:
    print(prompt, "→", ngram_model.generate(prompt, max_words=3)[:5])
"""
    ),
    markdown(
        r"""
## 8. Hybrid candidate ranking and confidence gating

The cache is rebuilt from the current note and never needs global retraining.
The bag-of-words score uses the LSTM's learned embeddings as a cheap topical
signal. Scores are standardized within each candidate set before interpolation.

The returned confidence is only a ranking heuristic until calibrated on held-out
usage. Do not interpret `0.9` as “90% likely correct.”
"""
    ),
    code(
        r"""
@torch.inference_mode()
def lstm_completion_score(prompt: str, completion: str) -> float:
    prompt_ids = [SP.bos_id(), *SP.encode(prompt, out_type=int)]
    completion_ids = SP.encode(completion, out_type=int)
    if not completion_ids:
        return -30.0
    input_ids = torch.tensor([prompt_ids], dtype=torch.long, device=DEVICE)
    logits, hidden = model(input_ids)
    score = 0.0
    next_distribution = F.log_softmax(logits[0, -1].float(), dim=-1)
    for token_id in completion_ids:
        score += float(next_distribution[token_id].item())
        token = torch.tensor([[token_id]], dtype=torch.long, device=DEVICE)
        logits, hidden = model(token, hidden)
        next_distribution = F.log_softmax(logits[0, -1].float(), dim=-1)
    return score / len(completion_ids)

@torch.inference_mode()
def embedding_context_score(document_context: str, completion: str) -> float:
    context_ids = SP.encode(document_context, out_type=int)[-512:]
    completion_ids = SP.encode(completion, out_type=int)
    if not context_ids or not completion_ids:
        return 0.0
    context = model.embedding(torch.tensor(context_ids, device=DEVICE)).mean(dim=0)
    candidate = model.embedding(torch.tensor(completion_ids, device=DEVICE)).mean(dim=0)
    return float(F.cosine_similarity(context, candidate, dim=0).item())

def zscores(values: Sequence[float]) -> list[float]:
    array = np.asarray(values, dtype=np.float64)
    standard_deviation = float(array.std())
    if standard_deviation < 1e-8:
        return [0.0] * len(values)
    return ((array - array.mean()) / standard_deviation).tolist()

def sigmoid(value: float) -> float:
    return 1.0 / (1.0 + math.exp(-max(-30.0, min(30.0, value))))

def predict_hybrid(
    prompt: str,
    *,
    document_context: str | None = None,
    top_n: int = 5,
    max_words: int = 3,
    confidence_threshold: float = 0.0,
) -> dict:
    context = document_context or prompt
    local_cache = PrunedBackoffNGram(max_order=4, discount=0.5).fit(
        [context], min_count=1, verbose=False
    )

    source_candidates = {
        "lstm": lstm_candidates(prompt, top_n=10, max_words=max_words),
        "ngram": ngram_model.generate(prompt, top_n=10, max_words=max_words),
        "cache": local_cache.generate(prompt, top_n=6, max_words=max_words),
    }
    pool: dict[str, set[str]] = defaultdict(set)
    for source, candidates in source_candidates.items():
        for candidate, _ in candidates:
            candidate = candidate.strip()
            if valid_completion_text(candidate) and candidate not in {"<s>", "</s>"}:
                pool[candidate].add(source)
    if not pool:
        return {"suggestion": None, "confidence": 0.0, "candidates": [], "source_top": {}}

    rows = []
    for candidate, sources in pool.items():
        rows.append({
            "candidate": candidate,
            "sources": ",".join(sorted(sources)),
            "agreement": len(sources),
            "lstm": lstm_completion_score(prompt, candidate),
            "ngram": ngram_model.completion_score(prompt, candidate),
            "cache": local_cache.completion_score(prompt, candidate),
            "bow": embedding_context_score(context, candidate),
        })

    for feature in ("lstm", "ngram", "cache", "bow"):
        normalized = zscores([row[feature] for row in rows])
        for row, value in zip(rows, normalized):
            row[f"{feature}_z"] = value

    for row in rows:
        row["hybrid_score"] = (
            CFG.rank_lstm_weight * row["lstm_z"]
            + CFG.rank_ngram_weight * row["ngram_z"]
            + CFG.rank_cache_weight * row["cache_z"]
            + CFG.rank_bow_weight * row["bow_z"]
            + 0.15 * (row["agreement"] - 1)
        )
    rows.sort(key=lambda row: row["hybrid_score"], reverse=True)
    margin = rows[0]["hybrid_score"] - (rows[1]["hybrid_score"] if len(rows) > 1 else 0.0)
    confidence = sigmoid(1.8 * margin + 0.35 * (rows[0]["agreement"] - 1) - 1.0)
    suggestion = rows[0]["candidate"] if confidence >= confidence_threshold else None
    source_top = {}
    for source, candidates in source_candidates.items():
        source_top[source] = next(
            (candidate for candidate, _ in candidates if valid_completion_text(candidate)),
            None,
        )
    return {
        "suggestion": suggestion,
        "confidence": confidence,
        "margin": margin,
        "candidates": rows[:top_n],
        "source_top": source_top,
    }

demo_context = (
    "We are building a notes application. The predictor must respond quickly and "
    "should stay silent when it is uncertain. The model uses a cache for terminology "
    "repeated in the current document."
)
for prompt in ["The predictor should ", "The main problem is ", "The model uses a "]:
    result = predict_hybrid(prompt, document_context=demo_context, top_n=5, max_words=3)
    print("\n", repr(prompt), "→", result["suggestion"], "confidence", round(result["confidence"], 3))
    display(pd.DataFrame(result["candidates"]))
"""
    ),
    markdown(
        r"""
## 9. Selective evaluation: precision versus coverage

We hide a real next word in held-out local notes and ask the system to predict
it. Exact match is a harsh proxy: a different suggestion can still be sensible.
Nevertheless, it is objective and useful for comparing experiments.

Sort examples by confidence, then inspect precision at different coverage
levels. The product threshold should be selected on validation data and frozen
before the test set is opened.
"""
    ),
    code(
        r"""
def first_word(text: str) -> str:
    tokens = word_tokens(text)
    return tokens[0] if tokens else ""

def sample_next_word_examples(documents: Sequence[str], count: int = 100, seed: int = 123) -> list[dict]:
    rng = random.Random(seed)
    candidates_by_document: list[list[dict]] = []
    for document_index, document in enumerate(documents):
        document_candidates = []
        matches = list(WORD_RE.finditer(document))
        # Avoid beginnings and leave enough preceding text to form context.
        for word_index in range(8, len(matches)):
            target = matches[word_index].group(0)
            if not re.match(r"\w", target, re.UNICODE):
                continue
            cut = matches[word_index].start()
            prompt = document[max(0, cut - 1_500) : cut]
            document_candidates.append({
                "document_index": document_index,
                "prompt": prompt,
                "target": target.casefold(),
                "document_context": document[max(0, cut - 4_000) : cut],
            })
        rng.shuffle(document_candidates)
        if document_candidates:
            candidates_by_document.append(document_candidates)

    # Round-robin sampling prevents one long study note from dominating the
    # evaluation merely because it contains more possible cursor positions.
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

def evaluate_selective(examples: Sequence[dict]) -> tuple[pd.DataFrame, pd.DataFrame]:
    rows = []
    for example in tqdm(examples, desc="hybrid next-word evaluation"):
        prediction = predict_hybrid(
            example["prompt"],
            document_context=example["document_context"],
            top_n=3,
            max_words=1,
        )
        predicted_word = first_word(prediction["suggestion"] or "")
        lstm_word = first_word(prediction["source_top"].get("lstm") or "")
        ngram_word = first_word(prediction["source_top"].get("ngram") or "")
        cache_word = first_word(prediction["source_top"].get("cache") or "")
        rows.append({
            "document_index": example["document_index"],
            "prompt_tail": example["prompt"][-160:].replace("\n", " "),
            "target": example["target"],
            "prediction": predicted_word,
            "exact": int(predicted_word == example["target"]),
            "lstm_prediction": lstm_word,
            "lstm_exact": int(lstm_word == example["target"]),
            "ngram_prediction": ngram_word,
            "ngram_exact": int(ngram_word == example["target"]),
            "cache_prediction": cache_word,
            "cache_exact": int(cache_word == example["target"]),
            "confidence": prediction["confidence"],
            "margin": prediction.get("margin", 0.0),
        })
    predictions = pd.DataFrame(rows).sort_values("confidence", ascending=False).reset_index(drop=True)
    coverage_rows = []
    for coverage in (0.05, 0.10, 0.20, 0.30, 0.50, 0.75, 1.0):
        shown = max(1, math.ceil(len(predictions) * coverage))
        subset = predictions.iloc[:shown]
        coverage_rows.append({
            "coverage": shown / len(predictions),
            "shown": shown,
            "exact_precision": subset["exact"].mean(),
            "minimum_confidence": subset["confidence"].min(),
        })
    return predictions, pd.DataFrame(coverage_rows)

evaluation_examples = sample_next_word_examples(
    local_validation_documents,
    count=20 if CFG.smoke_test else 100,
    seed=CFG.seed + 99,
)
validation_predictions, coverage_table = evaluate_selective(evaluation_examples)
ablation_table = pd.DataFrame([
    {"system": "LSTM", "top1_exact_accuracy": validation_predictions["lstm_exact"].mean()},
    {"system": "word n-gram", "top1_exact_accuracy": validation_predictions["ngram_exact"].mean()},
    {"system": "current-note cache", "top1_exact_accuracy": validation_predictions["cache_exact"].mean()},
    {"system": "hybrid", "top1_exact_accuracy": validation_predictions["exact"].mean()},
])
display(ablation_table)
display(coverage_table)
display(validation_predictions.head(30))

evaluation_path = ARTIFACT_DIR / f"validation_predictions_{CFG.run_stage}.csv"
validation_predictions.to_csv(evaluation_path, index=False)
REPORT_DIR.mkdir(parents=True, exist_ok=True)
ablation_path = REPORT_DIR / f"ablation_{CFG.run_stage}.csv"
coverage_path = REPORT_DIR / f"coverage_{CFG.run_stage}.csv"
ablation_table.to_csv(ablation_path, index=False)
coverage_table.to_csv(coverage_path, index=False)
print("Saved", evaluation_path)
print("Saved", ablation_path)
print("Saved", coverage_path)
"""
    ),
    markdown(
        r"""
## Reading the result

- Compare local and base validation perplexity, but do not choose the product
  solely by perplexity.
- In the coverage table, find the highest coverage whose exact precision is
  acceptable. Human review will normally rate more suggestions as sensible
  than exact-match evaluation does.
- Read the top-confidence mistakes. They reveal dataset mismatch, tokenization
  errors, and ranking-weight problems faster than a single aggregate number.
- Run `small` first. If it is structurally healthy, run `pretrain`, then create
  a separate `adapt` stage. Do not adapt repeatedly on the validation notes.

### What this notebook intentionally postpones

- supervised learning of the ranker weights;
- statistically calibrated confidence;
- partial-word completion while the cursor is inside a word;
- quantization and mobile export;
- production modified Kneser–Ney/KenLM storage;
- live acceptance feedback.

Those belong after this experiment proves that the LSTM adds measurable value
over the n-gram and recency sources.
"""
    ),
]

notebook = {
    "cells": cells,
    "metadata": {
        "accelerator": "GPU",
        "colab": {"name": OUTPUT.name, "provenance": []},
        "kernelspec": {"display_name": "Python 3", "language": "python", "name": "python3"},
        "language_info": {"name": "python", "version": "3.x"},
    },
    "nbformat": 4,
    "nbformat_minor": 5,
}

OUTPUT.write_text(json.dumps(notebook, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
print(f"Wrote {OUTPUT} with {len(cells)} cells")
