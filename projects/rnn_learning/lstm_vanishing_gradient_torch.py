"""
lstm_vanishing_gradient_torch.py

LSTM version of the vanishing-gradient experiment (same corpus/tests as
rnn_vanishing_gradient_torch_short_variety.py, swapping nn.RNN for nn.LSTM).

What this script does:
  1. Builds the same small synthetic corpus. Every sentence mentions a COLOR
     and a NOUN right at the start, then has ~20+ words of unrelated filler,
     then:
       - a SHORT-RANGE cue near the end   ("...opened the hidden ___" -> "hatch")
       - a LONG-RANGE cue further along   ("...said it was still ___" -> COLOR)
     The short-range cue can be answered from the previous word. The
     long-range cue can only be answered correctly by remembering the color
     mentioned way back at the start of the sentence.

  2. Trains an LSTM language model on next-word prediction.

  3. Tests the trained LSTM on both cues, to compare nearby context vs.
     distant context — and against the vanilla RNN's numbers.

  4. Directly measures how much gradient signal from the FINAL prediction
     reaches back to each earlier timestep's hidden state. For an LSTM this
     gradient travels mainly along the CELL STATE, which is only ever scaled
     and added to (never squashed through tanh + a matrix multiply the way
     the RNN's hidden state was), so it should decay far more slowly.
"""

import itertools
import random
import re

import torch
import torch.nn as nn
import torch.optim as optim

torch.manual_seed(42)

# ---------------------------------------------------------------------------
# 1. Build the synthetic corpus
# ---------------------------------------------------------------------------

COLORS = ["red", "blue", "green", "yellow", "purple", "orange"]
NOUNS = ["ball", "car", "kite", "box", "bike", "cup"]

# Each pair gives a local one-token cue and the next word it should predict.
# The short-range test cuts the sentence right after the adjective, so the
# model must use the immediately previous word to choose the next token.
SHORT_RANGE_CUES = [
    ("hidden", "hatch"),
    ("narrow", "drawer"),
    ("metal", "cabinet"),
    ("velvet", "curtain"),
    ("linen", "closet"),
    ("frosted", "window"),
]

# Three different filler clauses so the model can't just memorize one exact
# filler string and has to actually rely on the color/noun to vary things.
FILLERS = [
    "rolled quickly down the hill past the old oak tree through a quiet meadow "
    "near the river and stopped beside a wooden fence and a curious dog sniffed it twice before",
    "bounced slowly across the yard past the tall garden wall through a narrow path "
    "near the pond and landed beside a broken gate and a sleepy cat watched it calmly before",
    "spun gently around the porch past the small brick shed through a dusty trail "
    "near the barn and rested beside an old wheel and a young child laughed loudly before",
]

# The sentence template: color/noun appear once at the start, a short-range
# adjective/object pair appears near the end, and the color is repeated once
# more at the very end as the thing the model must recall.
SENTENCE_TEMPLATE = (
    "the {color} {noun} {filler} grandma opened the {short_adjective} "
    "{short_object} and said it was still {color}"
)


def build_sentence(
    color: str,
    noun: str,
    filler: str,
    short_adjective: str,
    short_object: str,
) -> str:
    return SENTENCE_TEMPLATE.format(
        color=color,
        noun=noun,
        filler=filler,
        short_adjective=short_adjective,
        short_object=short_object,
    )


NUM_SENTENCES = 24

rng = random.Random(21)

base_combinations = list(itertools.product(COLORS, NOUNS, FILLERS))
rng.shuffle(base_combinations)

chosen_combinations = []
for i, (color, noun, filler) in enumerate(base_combinations[:NUM_SENTENCES]):
    short_adjective, short_object = SHORT_RANGE_CUES[i % len(SHORT_RANGE_CUES)]
    chosen_combinations.append((color, noun, filler, short_adjective, short_object))

raw_sentences = [
    build_sentence(color, noun, filler, short_adjective, short_object)
    for color, noun, filler, short_adjective, short_object in chosen_combinations
]

assert len(set(raw_sentences)) == len(raw_sentences), "sentences should all be distinct"

# ---------------------------------------------------------------------------
# 2. Tokenizer + vocabulary
# ---------------------------------------------------------------------------

WORD_PATTERN = re.compile(r"[a-z']+")


def tokenize(sentence: str) -> list[str]:
    return WORD_PATTERN.findall(sentence.lower())


tokenized_sentences = [tokenize(s) for s in raw_sentences]
all_tokens_flat = [token for sentence in tokenized_sentences for token in sentence]

vocabulary = sorted(set(all_tokens_flat))
word_to_index = {word: idx for idx, word in enumerate(vocabulary)}
index_to_word = {idx: word for word, idx in word_to_index.items()}
vocab_size = len(vocabulary)

print(
    f"sentences: {len(raw_sentences)}   vocab size: {vocab_size}   "
    f"tokens per sentence: {len(tokenized_sentences[0])}"
)

# Each sentence becomes a list of token indices, e.g. [3, 17, 42, ...]
encoded_sentences = [
    torch.tensor([word_to_index[tok] for tok in sentence], dtype=torch.long)
    for sentence in tokenized_sentences
]


# ---------------------------------------------------------------------------
# 3. Model: embedding -> LSTM -> linear projection back to vocab
# ---------------------------------------------------------------------------

EMBED_DIM = 16
HIDDEN_DIM = 32


class LSTMLanguageModel(nn.Module):
    """A minimal next-word predictor: Embedding -> LSTM -> Linear.

    Unlike the vanilla RNN, the LSTM carries TWO states through time: the
    hidden state h_t (what gets exposed/read each step) and the cell state
    c_t (the "conveyor belt" that information can ride along mostly
    untouched, only ever scaled and added to via the forget/input gates).
    """

    def __init__(self, vocab_size: int, embed_dim: int, hidden_dim: int):
        super().__init__()
        self.embedding = nn.Embedding(vocab_size, embed_dim)
        self.lstm = nn.LSTM(input_size=embed_dim, hidden_size=hidden_dim, batch_first=True)
        self.output_projection = nn.Linear(hidden_dim, vocab_size)

    def forward(self, token_indices: torch.Tensor):
        """
        token_indices: shape (batch=1, seq_len)
        Returns:
          logits: shape (batch=1, seq_len, vocab_size) - raw scores at every timestep
          hidden_states: shape (batch=1, seq_len, hidden_dim) - the LSTM's
                         EXPOSED hidden state h_t at every timestep (used
                         later for the gradient probe). Note this is not the
                         cell state c_t, which PyTorch doesn't return per-step.
        """
        embedded = self.embedding(token_indices)                       # (1, seq_len, embed_dim)
        hidden_states, (_final_h, _final_c) = self.lstm(embedded)       # (1, seq_len, hidden_dim)
        logits = self.output_projection(hidden_states)                  # (1, seq_len, vocab_size)
        return logits, hidden_states


model = LSTMLanguageModel(vocab_size, EMBED_DIM, HIDDEN_DIM)
loss_fn = nn.CrossEntropyLoss()
optimizer = optim.Adam(model.parameters(), lr=0.01)


# ---------------------------------------------------------------------------
# 4. Train: next-word prediction at every timestep, across all sentences
# ---------------------------------------------------------------------------

NUM_EPOCHS = 400

for epoch in range(1, NUM_EPOCHS + 1):
    total_loss = 0.0

    for sentence_indices in encoded_sentences:
        # Standard language-modeling setup: input is all tokens except the
        # last, target is all tokens except the first (shifted by one).
        input_seq = sentence_indices[:-1].unsqueeze(0)   # (1, seq_len)
        target_seq = sentence_indices[1:].unsqueeze(0)   # (1, seq_len)

        logits, _hidden_states = model(input_seq)

        # CrossEntropyLoss expects (N, num_classes), so flatten the batch/time
        # dimensions together.
        loss = loss_fn(logits.squeeze(0), target_seq.squeeze(0))

        optimizer.zero_grad()
        loss.backward()
        optimizer.step()

        total_loss += loss.item()

    if epoch % 50 == 0 or epoch == 1:
        avg_loss = total_loss / len(encoded_sentences)
        print(f"epoch {epoch:4d}  avg loss/sentence: {avg_loss:.4f}")


# ---------------------------------------------------------------------------
# 5. Qualitative test: clip a sentence and see what the LSTM predicts next
# ---------------------------------------------------------------------------

def predict_next_word(prefix_tokens: list[str], top_k: int = 3):
    """Feed a prefix of words through the trained model and return its top-k
    guesses for the very next word, with probabilities."""
    indices = torch.tensor([word_to_index[tok] for tok in prefix_tokens], dtype=torch.long)
    with torch.no_grad():
        logits, _hidden_states = model(indices.unsqueeze(0))
    final_logits = logits[0, -1]                       # logits at the last position
    probabilities = torch.softmax(final_logits, dim=-1)
    top_probs, top_indices = torch.topk(probabilities, top_k)
    return [
        (index_to_word[idx.item()], prob.item())
        for idx, prob in zip(top_indices, top_probs)
    ]


print("\n--- SHORT-RANGE test: predict the object after the local adjective ---")
short_range_correct = 0
for sentence in tokenized_sentences[:8]:
    opened_index = sentence.index("opened")
    cut_point = opened_index + 3
    prefix = sentence[:cut_point]                       # right after "...opened the hidden"
    actual_next_word = sentence[cut_point]

    predicted_word, probability = predict_next_word(prefix, top_k=1)[0]
    is_correct = predicted_word == actual_next_word
    short_range_correct += is_correct

    print(
        f"  prefix ends '...{' '.join(prefix[-4:])}'  ->  "
        f"predicted: {predicted_word!r} (p={probability:.2f})   "
        f"actual: {actual_next_word!r}   {'OK' if is_correct else 'WRONG'}"
    )


print("\n--- LONG-RANGE test: predict the COLOR, ~40 tokens after it last appeared ---")
long_range_correct = 0
for sentence in tokenized_sentences[:8]:
    cut_point = sentence.index("still") + 1             # right after "...said it was still"
    prefix = sentence[:cut_point]
    actual_color = sentence[cut_point]                  # only ever mentioned at index 1
    distance_back = cut_point - 1                       # how many tokens back the clue sits

    top_predictions = predict_next_word(prefix, top_k=3)
    predicted_word = top_predictions[0][0]
    is_correct = predicted_word == actual_color
    long_range_correct += is_correct

    print(
        f"  prefix ends '...{' '.join(prefix[-4:])}'  "
        f"(needed word is {distance_back} tokens back)"
    )
    print(
        f"    top-3 predicted: {top_predictions}   "
        f"actual: {actual_color!r}   {'OK' if is_correct else 'WRONG'}"
    )

print(f"\nshort-range accuracy: {short_range_correct}/8")
print(f"long-range accuracy:  {long_range_correct}/8")

# ---------------------------------------------------------------------------
# 6. Quantitative test: how far back does the gradient from the FINAL
#    prediction actually reach?
#
#    We manually unroll the trained LSTM so that h_0, h_1, ..., h_T are
#    separate tensors in the autograd graph. This lets us directly inspect
#
#        || d(final_loss) / d(h_t) ||
#
#    for every timestep, and compare against the vanilla RNN's numbers.
# ---------------------------------------------------------------------------

print("\n--- Gradient norm ||d(final loss)/d(h_t)|| vs. distance back in time (LSTM) ---")

sample_sentence_indices = encoded_sentences[0]

# Input = every token except the final word.
# The final word is what we want the model to predict.
input_seq = sample_sentence_indices[:-1].unsqueeze(0)   # (1, seq_len)
target_final_word_index = sample_sentence_indices[-1]   # scalar


# ---------------------------------------------------------------------------
# Step 1: Embed the input exactly as the trained model normally would
# ---------------------------------------------------------------------------

embedded = model.embedding(input_seq)
# shape: (1, seq_len, EMBED_DIM)


# ---------------------------------------------------------------------------
# Step 2: Manually run the SAME recurrence used by nn.LSTM
#
# PyTorch packs all four gates' weights into single stacked matrices:
#   weight_ih_l0: shape (4*hidden_size, input_size)
#   weight_hh_l0: shape (4*hidden_size, hidden_size)
#   bias_ih_l0, bias_hh_l0: shape (4*hidden_size,)
#
# The four gates are stacked in this fixed order: input (i), forget (f),
# cell/candidate (g), output (o). So we slice out each gate's H-sized chunk
# before using it.
#
# PyTorch's one-layer LSTM computes, at each timestep t:
#   i_t = sigmoid(W_ii @ x_t + b_ii + U_ii @ h_(t-1) + b_hi)
#   f_t = sigmoid(W_if @ x_t + b_if + U_if @ h_(t-1) + b_hf)
#   g_t = tanh   (W_ig @ x_t + b_ig + U_ig @ h_(t-1) + b_hg)   <- candidate
#   o_t = sigmoid(W_io @ x_t + b_io + U_io @ h_(t-1) + b_ho)
#   c_t = f_t * c_(t-1) + i_t * g_t          <- the "cell state highway"
#   h_t = o_t * tanh(c_t)
#
# We use model.lstm's TRAINED parameters directly.
# ---------------------------------------------------------------------------

batch_size = embedded.shape[0]
seq_len = embedded.shape[1]

# Slice the stacked weight/bias matrices into their four gates.
W_ih = model.lstm.weight_ih_l0     # (4*HIDDEN_DIM, EMBED_DIM)
W_hh = model.lstm.weight_hh_l0     # (4*HIDDEN_DIM, HIDDEN_DIM)
b_ih = model.lstm.bias_ih_l0       # (4*HIDDEN_DIM,)
b_hh = model.lstm.bias_hh_l0       # (4*HIDDEN_DIM,)

W_ii, W_if, W_ig, W_io = W_ih.chunk(4, dim=0)
U_ii, U_if, U_ig, U_io = W_hh.chunk(4, dim=0)
b_ii, b_if, b_ig, b_io = b_ih.chunk(4, dim=0)
b_hi, b_hf, b_hg, b_ho = b_hh.chunk(4, dim=0)

# nn.LSTM uses all-zero initial hidden AND cell states if none are provided.
h = torch.zeros(batch_size, HIDDEN_DIM, dtype=embedded.dtype, device=embedded.device)
c = torch.zeros(batch_size, HIDDEN_DIM, dtype=embedded.dtype, device=embedded.device)

hidden_states = []   # h_t at every timestep (what we'll inspect gradients on)
cell_states = []     # c_t at every timestep (the actual "highway")

for t in range(seq_len):

    # Current embedded word: shape (1, EMBED_DIM)
    x_t = embedded[:, t, :]

    i_t = torch.sigmoid(
        torch.nn.functional.linear(x_t, W_ii, b_ii)
        + torch.nn.functional.linear(h, U_ii, b_hi)
    )
    f_t = torch.sigmoid(
        torch.nn.functional.linear(x_t, W_if, b_if)
        + torch.nn.functional.linear(h, U_if, b_hf)
    )
    g_t = torch.tanh(
        torch.nn.functional.linear(x_t, W_ig, b_ig)
        + torch.nn.functional.linear(h, U_ig, b_hg)
    )
    o_t = torch.sigmoid(
        torch.nn.functional.linear(x_t, W_io, b_io)
        + torch.nn.functional.linear(h, U_io, b_ho)
    )

    # The cell state update is just an elementwise scale-and-add — no matrix
    # multiply squashing c_(t-1) on its way to c_t. THIS is the shortcut path
    # that lets gradients survive many more timesteps than in a vanilla RNN.
    c = f_t * c + i_t * g_t
    h = o_t * torch.tanh(c)

    # Both are non-leaf tensors, so explicitly retain their gradients.
    h.retain_grad()
    c.retain_grad()

    hidden_states.append(h)
    cell_states.append(c)


# ---------------------------------------------------------------------------
# Step 3: Use ONLY the final hidden state to make the final prediction
# ---------------------------------------------------------------------------

final_hidden = hidden_states[-1]                    # (1, HIDDEN_DIM)

final_timestep_logits = model.output_projection(
    final_hidden
)                                                   # (1, vocab_size)

final_target = target_final_word_index.unsqueeze(0) # (1,)

final_loss = loss_fn(
    final_timestep_logits,
    final_target
)


# ---------------------------------------------------------------------------
# Step 4: Backpropagate from ONLY that final prediction
# ---------------------------------------------------------------------------

model.zero_grad()

final_loss.backward()


# ---------------------------------------------------------------------------
# Step 5: Inspect gradient magnitude at every hidden state
# ---------------------------------------------------------------------------

tokens_in_sample = tokenized_sentences[0]

print(
    f"{'timestep':>9} "
    f"{'dist. from end':>15} "
    f"{'||grad||':>14}   "
    f"token"
)

for t in reversed(range(seq_len)):

    # hidden_states[t].grad has shape (1, HIDDEN_DIM)
    grad_norm = hidden_states[t].grad.norm().item()

    distance_from_end = seq_len - 1 - t

    print(
        f"{t:9d} "
        f"{distance_from_end:15d} "
        f"{grad_norm:14.10f}   "
        f"{tokens_in_sample[t]}"
    )