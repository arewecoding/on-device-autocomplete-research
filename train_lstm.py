"""
train_lstm.py

Train a real LSTM language model on your real, BPE-tokenized corpus
(the tokens.npy produced by encode_corpus.py).

Architecture and training choices, and why:

  - Truncated BPTT via a "batchify" layout: the token stream is reshaped
    into (batch_size) parallel streams, and hidden/cell states are carried
    FORWARD across chunks within an epoch, but DETACHED between chunks —
    this is the practical, production version of the "gradient reaching
    back through time" idea from our vanishing-gradient experiments. We
    deliberately cut the gradient's path at a fixed window (bptt_len) so
    training stays fast and memory-bounded, while the hidden STATE (not the
    gradient) still carries real information forward indefinitely.

  - Gradient clipping: LSTMs can still occasionally produce exploding
    gradients (the flip side of the vanishing-gradient problem), clipping
    the global gradient norm is the standard, cheap insurance against it.

  - A held-out validation slice, so you can see honestly whether the model
    is generalizing or just memorizing, via perplexity (exp of the loss —
    "the model was, on average, this confused between this many equally
    likely next-tokens").

IMPORTANT — set your expectations on scope:
This is a from-scratch, honestly-sized run, not a shortcut. On a CPU-only
laptop, training over the FULL ~100M+ token corpus for multiple epochs
could take a very long time. Start with SUBSET_TOKENS below to confirm the
whole pipeline works and loss is actually decreasing, THEN decide how much
further to push it. This mirrors exactly how we scaled the BPE merges
earlier: verify small, then scale with open eyes about the cost.
"""

import json
import time

import numpy as np
import torch
import torch.nn as nn

torch.manual_seed(0)

# ---------------------------------------------------------------------------
# Config — tune these based on your machine and how long you're willing to wait
# ---------------------------------------------------------------------------

TOKENS_PATH = "tokens.npy"
VOCAB_PATH = "vocab.json"
MERGES_PATH = "merges.json"

# Start small to validate the pipeline. Set to None to use the WHOLE corpus.
SUBSET_TOKENS = 5_000_000

EMBED_DIM = 256
HIDDEN_DIM = 512
NUM_LAYERS = 2
DROPOUT = 0.2

BATCH_SIZE = 32          # number of parallel token streams
BPTT_LEN = 64            # how many timesteps of gradient we actually backprop through
LEARNING_RATE = 0.002
GRAD_CLIP_NORM = 0.5
NUM_EPOCHS = 3
VALIDATION_FRACTION = 0.02   # hold out the last 2% of tokens for honest perplexity

DEVICE = torch.device("cuda" if torch.cuda.is_available() else "cpu")


# ---------------------------------------------------------------------------
# Load the real vocab and real token stream
# ---------------------------------------------------------------------------

with open(VOCAB_PATH) as f:
    vocab = json.load(f)
vocab_size = len(vocab)
print(f"vocab size: {vocab_size:,}")

all_tokens = np.load(TOKENS_PATH)
if SUBSET_TOKENS is not None:
    all_tokens = all_tokens[:SUBSET_TOKENS]
print(f"using {len(all_tokens):,} tokens "
      f"({'full corpus' if SUBSET_TOKENS is None else 'subset'})")

split_point = int(len(all_tokens) * (1 - VALIDATION_FRACTION))
train_tokens = all_tokens[:split_point]
val_tokens = all_tokens[split_point:]
print(f"train tokens: {len(train_tokens):,}   validation tokens: {len(val_tokens):,}")


# ---------------------------------------------------------------------------
# Batchify: reshape a 1D token stream into (batch_size, tokens_per_stream),
# so BATCH_SIZE independent "reading positions" move through the corpus in
# parallel. This is the standard layout used for training word/subword-level
# language models efficiently with truncated BPTT.
# ---------------------------------------------------------------------------

def batchify(tokens: np.ndarray, batch_size: int) -> torch.Tensor:
    tokens_per_stream = len(tokens) // batch_size
    tokens = tokens[: tokens_per_stream * batch_size]          # trim the remainder
    tokens = tokens.reshape(batch_size, tokens_per_stream)
    return torch.from_numpy(tokens.astype(np.int64))            # (batch_size, tokens_per_stream)


train_data = batchify(train_tokens, BATCH_SIZE).to(DEVICE)
val_data = batchify(val_tokens, max(1, BATCH_SIZE // 4)).to(DEVICE)


def get_chunk(data: torch.Tensor, start: int, length: int):
    """Slice out one BPTT window: inputs are tokens[start:start+length],
    targets are the same window shifted one position to the right."""
    seq_len = min(length, data.size(1) - 1 - start)
    inputs = data[:, start: start + seq_len]
    targets = data[:, start + 1: start + 1 + seq_len]
    return inputs, targets


# ---------------------------------------------------------------------------
# The model itself
# ---------------------------------------------------------------------------

class LSTMLanguageModel(nn.Module):
    def __init__(self, vocab_size, embed_dim, hidden_dim, num_layers, dropout):
        super().__init__()
        self.embedding = nn.Embedding(vocab_size, embed_dim)
        self.dropout = nn.Dropout(dropout)
        self.lstm = nn.LSTM(
            input_size=embed_dim,
            hidden_size=hidden_dim,
            num_layers=num_layers,
            batch_first=True,
            dropout=dropout if num_layers > 1 else 0.0,
        )
        self.output_projection = nn.Linear(hidden_dim, vocab_size)
        self.num_layers = num_layers
        self.hidden_dim = hidden_dim

    def forward(self, token_ids, hidden=None):
        embedded = self.dropout(self.embedding(token_ids))
        output, hidden = self.lstm(embedded, hidden)
        output = self.dropout(output)
        logits = self.output_projection(output)
        return logits, hidden

    def init_hidden(self, batch_size, device):
        h0 = torch.zeros(self.num_layers, batch_size, self.hidden_dim, device=device)
        c0 = torch.zeros(self.num_layers, batch_size, self.hidden_dim, device=device)
        return (h0, c0)


model = LSTMLanguageModel(vocab_size, EMBED_DIM, HIDDEN_DIM, NUM_LAYERS, DROPOUT).to(DEVICE)
num_params = sum(p.numel() for p in model.parameters())
print(f"model parameters: {num_params:,}  (~{num_params * 4 / 1e6:.1f} MB at float32)")

loss_fn = nn.CrossEntropyLoss()
optimizer = torch.optim.Adam(model.parameters(), lr=LEARNING_RATE)


# ---------------------------------------------------------------------------
# Evaluation: run through validation data with NO gradient tracking, report
# average loss and perplexity (exp of loss — lower is better; a perplexity
# of, say, 80 means the model is, on average, as uncertain as if it were
# guessing uniformly among 80 tokens).
# ---------------------------------------------------------------------------

@torch.no_grad()
def evaluate(data):
    model.eval()
    hidden = model.init_hidden(data.size(0), DEVICE)
    total_loss = 0.0
    total_tokens = 0
    for start in range(0, data.size(1) - 1, BPTT_LEN):
        inputs, targets = get_chunk(data, start, BPTT_LEN)
        hidden = tuple(h.detach() for h in hidden)
        logits, hidden = model(inputs, hidden)
        loss = loss_fn(logits.reshape(-1, vocab_size), targets.reshape(-1))
        total_loss += loss.item() * targets.numel()
        total_tokens += targets.numel()
    model.train()
    avg_loss = total_loss / total_tokens
    return avg_loss, float(np.exp(avg_loss))


# ---------------------------------------------------------------------------
# Training loop
# ---------------------------------------------------------------------------

print("\nstarting training...")
for epoch in range(1, NUM_EPOCHS + 1):
    epoch_start_time = time.time()
    hidden = model.init_hidden(train_data.size(0), DEVICE)
    running_loss = 0.0
    num_chunks = 0

    for start in range(0, train_data.size(1) - 1, BPTT_LEN):
        inputs, targets = get_chunk(train_data, start, BPTT_LEN)

        # Detach hidden/cell state from the previous chunk's computation
        # graph — this is truncated BPTT: the STATE (the actual numbers)
        # carries forward across the whole epoch, but the GRADIENT only
        # ever flows back through one BPTT_LEN-sized window at a time.
        hidden = tuple(h.detach() for h in hidden)

        logits, hidden = model(inputs, hidden)
        loss = loss_fn(logits.reshape(-1, vocab_size), targets.reshape(-1))

        optimizer.zero_grad()
        loss.backward()
        torch.nn.utils.clip_grad_norm_(model.parameters(), GRAD_CLIP_NORM)
        optimizer.step()

        running_loss += loss.item()
        num_chunks += 1

        if num_chunks % 200 == 0:
            avg = running_loss / 200
            print(f"  epoch {epoch}  chunk {num_chunks:6d}  "
                  f"train loss {avg:.3f}  perplexity {np.exp(avg):.1f}")
            running_loss = 0.0

    val_loss, val_ppl = evaluate(val_data)
    elapsed = time.time() - epoch_start_time
    print(f"epoch {epoch} done in {elapsed/60:.1f} min   "
          f"validation loss {val_loss:.3f}   validation perplexity {val_ppl:.1f}")

    torch.save({
        "model_state_dict": model.state_dict(),
        "vocab": vocab,
        "config": {
            "embed_dim": EMBED_DIM, "hidden_dim": HIDDEN_DIM,
            "num_layers": NUM_LAYERS, "dropout": DROPOUT,
        },
    }, f"lstm_checkpoint_epoch{epoch}.pt")
    print(f"saved lstm_checkpoint_epoch{epoch}.pt")


# ---------------------------------------------------------------------------
# Inference: the actual next-word-suggestion behavior your notes app needs
# ---------------------------------------------------------------------------

with open(MERGES_PATH) as f:
    _merges = [tuple(pair) for pair in json.load(f)]
_merge_rank = {pair: i for i, pair in enumerate(_merges)}
_symbol_to_id = {sym: i for i, sym in enumerate(vocab)}
_id_to_symbol = {i: sym for sym, i in _symbol_to_id.items()}


def _apply_bpe(word: str) -> list:
    symbols = list(word) + ["</w>"]
    while len(symbols) > 1:
        pairs_here = [(symbols[i], symbols[i + 1]) for i in range(len(symbols) - 1)]
        candidates = [(_merge_rank[p], p) for p in pairs_here if p in _merge_rank]
        if not candidates:
            break
        _, best_pair = min(candidates)
        merged = []
        i = 0
        while i < len(symbols):
            if i < len(symbols) - 1 and (symbols[i], symbols[i + 1]) == best_pair:
                merged.append(best_pair[0] + best_pair[1])
                i += 2
            else:
                merged.append(symbols[i])
                i += 1
        symbols = merged
    return symbols


@torch.no_grad()
def suggest_next(prompt: str, top_k: int = 5):
    """Given plain text, return the model's top-k guesses for the next
    SUBWORD token (not necessarily a whole next word — see note below)."""
    model.eval()
    words = prompt.lower().split()
    token_ids = []
    for w in words:
        for sym in _apply_bpe(w):
            token_ids.append(_symbol_to_id.get(sym, 0))

    input_tensor = torch.tensor([token_ids], dtype=torch.long, device=DEVICE)
    hidden = model.init_hidden(1, DEVICE)
    logits, _ = model(input_tensor, hidden)
    final_logits = logits[0, -1]
    probs = torch.softmax(final_logits, dim=-1)
    top_probs, top_ids = torch.topk(probs, top_k)
    model.train()
    return [(_id_to_symbol[i.item()], p.item()) for i, p in zip(top_ids, top_probs)]


if __name__ == "__main__":
    print("\n--- example suggestions ---")
    for prompt in ["the united states of", "she was born in the", "according to the"]:
        print(f"{prompt!r} -> {suggest_next(prompt, top_k=5)}")
