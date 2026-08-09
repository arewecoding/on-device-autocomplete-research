"""
rnn_vanishing_gradient_torch.py

PyTorch version of the vanishing-gradient experiment.

What this script does:
  1. Builds a small synthetic corpus. Every sentence mentions a COLOR and a
     NOUN right at the start, then has ~20+ words of unrelated filler, then:
       - a SHORT-RANGE cue near the end   ("...opened the front ___" -> "door")
       - a LONG-RANGE cue further along   ("...said it was still ___" -> COLOR)
     The long-range cue can only be answered correctly by remembering the
     color mentioned way back at the start of the sentence.

  2. Trains a plain (vanilla) RNN language model on next-word prediction.

  3. Tests the trained RNN on both cues, to see whether it can actually use
     information from ~40 tokens back vs. information from 1 token back.

  4. Directly measures how much gradient signal from the FINAL prediction
     reaches back to each earlier timestep's hidden state. This is the
     actual numerical fingerprint of the vanishing gradient problem.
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

# The sentence template: color/noun appear once at the start, and the color
# is repeated once more at the very end as the thing the model must recall.
SENTENCE_TEMPLATE = (
    "the {color} {noun} {filler} grandma opened the front door and said it was still {color}"
)


def build_sentence(color: str, noun: str, filler: str) -> str:
    return SENTENCE_TEMPLATE.format(color=color, noun=noun, filler=filler)


NUM_SENTENCES = 24

rng = random.Random(42)

all_combinations = list(itertools.product(COLORS, NOUNS, FILLERS))
chosen_combinations = rng.sample(all_combinations, NUM_SENTENCES)

raw_sentences = [build_sentence(color, noun, filler)
                 for color, noun, filler in chosen_combinations]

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

print(f"sentences: {len(raw_sentences)}   vocab size: {vocab_size}   "
      f"tokens per sentence: {len(tokenized_sentences[0])}")

# Each sentence becomes a list of token indices, e.g. [3, 17, 42, ...]
encoded_sentences = [
    torch.tensor([word_to_index[tok] for tok in sentence], dtype=torch.long)
    for sentence in tokenized_sentences
]


# ---------------------------------------------------------------------------
# 3. Model: embedding -> vanilla RNN -> linear projection back to vocab
# ---------------------------------------------------------------------------

EMBED_DIM = 16
HIDDEN_DIM = 32


class VanillaRNNLanguageModel(nn.Module):
    """A minimal next-word predictor: Embedding -> RNN -> Linear."""

    def __init__(self, vocab_size: int, embed_dim: int, hidden_dim: int):
        super().__init__()
        self.embedding = nn.Embedding(vocab_size, embed_dim)
        # nonlinearity="tanh" is the default and matches the classic vanilla RNN cell:
        #   h_t = tanh(W_x @ x_t + W_h @ h_{t-1} + b)
        self.rnn = nn.RNN(input_size=embed_dim, hidden_size=hidden_dim,
                           nonlinearity="tanh", batch_first=True)
        self.output_projection = nn.Linear(hidden_dim, vocab_size)

    def forward(self, token_indices: torch.Tensor):
        """
        token_indices: shape (batch=1, seq_len)
        Returns:
          logits:  shape (batch=1, seq_len, vocab_size) — raw scores at every timestep
          hidden_states: shape (batch=1, seq_len, hidden_dim) — the RNN's hidden
                         state at every timestep (needed later for the gradient probe)
        """
        embedded = self.embedding(token_indices)              # (1, seq_len, embed_dim)
        hidden_states, _final_hidden = self.rnn(embedded)      # (1, seq_len, hidden_dim)
        logits = self.output_projection(hidden_states)         # (1, seq_len, vocab_size)
        return logits, hidden_states


model = VanillaRNNLanguageModel(vocab_size, EMBED_DIM, HIDDEN_DIM)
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

        # CrossEntropyLoss expects (N, num_classes), so flatten the
        # batch/time dimensions together.
        loss = loss_fn(logits.squeeze(0), target_seq.squeeze(0))

        optimizer.zero_grad()
        loss.backward()
        optimizer.step()

        total_loss += loss.item()

    if epoch % 50 == 0 or epoch == 1:
        avg_loss = total_loss / len(encoded_sentences)
        print(f"epoch {epoch:4d}  avg loss/sentence: {avg_loss:.4f}")


# ---------------------------------------------------------------------------
# 5. Qualitative test: clip a sentence and see what the RNN predicts next
# ---------------------------------------------------------------------------

def predict_next_word(prefix_tokens: list[str], top_k: int = 3):
    """Feed a prefix of words through the trained model and return its
    top-k guesses for the very next word, with probabilities."""
    indices = torch.tensor([word_to_index[tok] for tok in prefix_tokens], dtype=torch.long)
    with torch.no_grad():
        logits, _hidden_states = model(indices.unsqueeze(0))
    final_logits = logits[0, -1]                       # logits at the last position
    probabilities = torch.softmax(final_logits, dim=-1)
    top_probs, top_indices = torch.topk(probabilities, top_k)
    return [(index_to_word[idx.item()], prob.item())
            for idx, prob in zip(top_indices, top_probs)]


print("\n--- SHORT-RANGE test: predict the word right after 'opened the front' ---")
short_range_correct = 0
for sentence in tokenized_sentences[:8]:
    cut_point = sentence.index("front") + 1             # right after "...opened the front"
    prefix = sentence[:cut_point]
    actual_next_word = sentence[cut_point]

    predicted_word, probability = predict_next_word(prefix, top_k=1)[0]
    is_correct = predicted_word == actual_next_word
    short_range_correct += is_correct

    print(f"  prefix ends '...{' '.join(prefix[-4:])}'  ->  "
          f"predicted: {predicted_word!r} (p={probability:.2f})   "
          f"actual: {actual_next_word!r}   {'OK' if is_correct else 'WRONG'}")


print("\n--- LONG-RANGE test: predict the COLOR, ~40 tokens after it last appeared ---")
long_range_correct = 0
for sentence in tokenized_sentences[:8]:
    cut_point = sentence.index("still") + 1             # right after "...said it was still"
    prefix = sentence[:cut_point]
    actual_color = sentence[cut_point]                  # only ever mentioned at index 1
    distance_back = cut_point - 1                        # how many tokens back the clue sits

    top_predictions = predict_next_word(prefix, top_k=3)
    predicted_word = top_predictions[0][0]
    is_correct = predicted_word == actual_color
    long_range_correct += is_correct

    print(f"  prefix ends '...{' '.join(prefix[-4:])}'  "
          f"(needed word is {distance_back} tokens back)")
    print(f"    top-3 predicted: {top_predictions}   "
          f"actual: {actual_color!r}   {'OK' if is_correct else 'WRONG'}")

print(f"\nshort-range accuracy: {short_range_correct}/8")
print(f"long-range accuracy:  {long_range_correct}/8")
