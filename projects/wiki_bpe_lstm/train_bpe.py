"""
train_bpe.py

A real (not toy) Byte Pair Encoding tokenizer trainer, built from scratch.

Unlike a naive BPE implementation that rescans the entire corpus to recount
every pair after every single merge (which is O(num_merges * corpus_size),
too slow for anything but a toy example), this uses the standard efficient
approach:

  1. Count word frequencies once.
  2. Represent each word as a tuple of symbols (starting as individual
     characters) plus an end-of-word marker.
  3. Build an index: pair -> set of words containing that pair, so that
     after a merge we only need to update the words actually affected by
     it, not the whole corpus.
  4. Use a max-heap to always pick the most frequent pair next, with lazy
     invalidation (stale heap entries are skipped rather than removed,
     which is cheap and standard practice).

This is the same overall approach used by real BPE implementations (e.g.
subword-nmt's learn_bpe.py), just written from scratch here.
"""

import heapq
import json
import re
from collections import Counter, defaultdict
from datasets import load_dataset
from pathlib import Path
from typing import Any

WORD_PATTERN = re.compile(r"\w+|[^\w\s]")
END_OF_WORD = "</w>"

PROJECT_DIR = Path(__file__).resolve().parent
CORPUS_PATH = PROJECT_DIR / "corpus.txt"
MERGES_PATH = PROJECT_DIR / "merges.json"
VOCAB_PATH = PROJECT_DIR / "vocab.json"

NUM_MERGES = 2000


def get_word_frequencies(text: str) -> Counter[str]:
    """Tokenize into words/punctuation and count how often each token appears."""
    words = WORD_PATTERN.findall(text.lower())
    return Counter(words)


def word_to_symbols(word: str) -> tuple[str, ...]:
    """Convert 'low' into ('l', 'o', 'w', '</w>')."""
    return tuple(word) + (END_OF_WORD,)


def get_pair_stats(
    word_freqs: dict[tuple[str, ...], int],
) -> tuple[defaultdict[tuple[str, str], int], defaultdict[tuple[str, str], set[tuple[str, ...]]]]:
    """
    Count adjacent symbol pairs and remember which words contain each pair.

    Example:
      word ('l', 'o', 'w', '</w>') contributes pairs:
        ('l', 'o'), ('o', 'w'), ('w', '</w>')
    """
    pair_counts: defaultdict[tuple[str, str], int] = defaultdict(int)
    pair_to_words: defaultdict[tuple[str, str], set[tuple[str, ...]]] = defaultdict(set)

    for word, freq in word_freqs.items():
        for i in range(len(word) - 1):
            pair = (word[i], word[i + 1])
            pair_counts[pair] += freq
            pair_to_words[pair].add(word)

    return pair_counts, pair_to_words


def merge_word(word: tuple[str, ...], pair: tuple[str, str]) -> tuple[str, ...]:
    """Merge every occurrence of pair inside one word's symbol tuple."""
    merged_symbol = pair[0] + pair[1]
    new_word: list[str] = []
    i = 0

    while i < len(word):
        if i < len(word) - 1 and (word[i], word[i + 1]) == pair:
            new_word.append(merged_symbol)
            i += 2
        else:
            new_word.append(word[i])
            i += 1

    return tuple(new_word)


def train_bpe(
    text: str,
    num_merges: int,
    verbose_every: int = 200,
) -> tuple[list[tuple[str, str]], list[str]]:
    """
    Learn BPE merge rules from raw text.

    Returns:
      merges: ordered merge rules, e.g. [('t', 'h'), ('th', 'e')]
      vocab: final list of symbols after all merges
    """
    token_counts = get_word_frequencies(text)

    # During training, keys are not raw strings. They are the current symbol
    # representation of each token, because this representation changes after
    # each merge.
    word_freqs = {
        word_to_symbols(word): freq
        for word, freq in token_counts.items()
    }

    pair_counts, pair_to_words = get_pair_stats(word_freqs)

    # Python's heapq is a min-heap, so negative counts make the most frequent
    # pair come out first.
    heap = [(-count, pair) for pair, count in pair_counts.items()]
    heapq.heapify(heap)

    merges: list[tuple[str, str]] = []
    vocab = {symbol for word in word_freqs for symbol in word}

    for merge_step in range(num_merges):
        best_pair = pop_current_best_pair(heap, pair_counts, pair_to_words)

        if best_pair is None or pair_counts[best_pair] < 2:
            break

        best_pair_count = pair_counts[best_pair]
        new_symbol = best_pair[0] + best_pair[1]
        merges.append(best_pair)
        vocab.add(new_symbol)

        update_words_for_merge(
            best_pair=best_pair,
            word_freqs=word_freqs,
            pair_counts=pair_counts,
            pair_to_words=pair_to_words,
            heap=heap,
        )

        if verbose_every and (merge_step + 1) % verbose_every == 0:
            print(
                f"  merge {merge_step + 1:5d}: {best_pair} -> {new_symbol!r} "
                f"(count {best_pair_count}, vocab size {len(vocab)})"
            )

    return merges, sorted(vocab)


def pop_current_best_pair(
    heap: list[tuple[int, tuple[str, str]]],
    pair_counts: defaultdict[tuple[str, str], int],
    pair_to_words: defaultdict[tuple[str, str], set[tuple[str, ...]]],
) -> tuple[str, str] | None:
    """Return the most frequent pair, skipping stale heap entries."""
    while heap:
        neg_count, pair = heapq.heappop(heap)
        current_count = pair_counts.get(pair, 0)
        still_occurs = bool(pair_to_words.get(pair))

        if current_count == -neg_count and still_occurs:
            return pair

    return None


def update_words_for_merge(
    best_pair: tuple[str, str],
    word_freqs: dict[tuple[str, ...], int],
    pair_counts: defaultdict[tuple[str, str], int],
    pair_to_words: defaultdict[tuple[str, str], set[tuple[str, ...]]],
    heap: list[tuple[int, tuple[str, str]]],
) -> None:
    """Apply one merge and update only the words that contain that pair."""
    affected_words = list(pair_to_words[best_pair])

    for old_word in affected_words:
        freq = word_freqs.pop(old_word, None)
        if freq is None:
            continue

        remove_old_pair_counts(old_word, freq, pair_counts, pair_to_words)

        new_word = merge_word(old_word, best_pair)
        word_freqs[new_word] = word_freqs.get(new_word, 0) + freq

        add_new_pair_counts(new_word, freq, pair_counts, pair_to_words, heap)


def remove_old_pair_counts(
    old_word: tuple[str, ...],
    freq: int,
    pair_counts: defaultdict[tuple[str, str], int],
    pair_to_words: defaultdict[tuple[str, str], set[tuple[str, ...]]],
) -> None:
    """Remove one word's old contribution from pair counts and pair index."""
    for i in range(len(old_word) - 1):
        pair = (old_word[i], old_word[i + 1])
        pair_counts[pair] -= freq
        pair_to_words[pair].discard(old_word)


def add_new_pair_counts(
    new_word: tuple[str, ...],
    freq: int,
    pair_counts: defaultdict[tuple[str, str], int],
    pair_to_words: defaultdict[tuple[str, str], set[tuple[str, ...]]],
    heap: list[tuple[int, tuple[str, str]]],
) -> None:
    """Add one word's new pair counts and push updated counts onto the heap."""
    for i in range(len(new_word) - 1):
        pair = (new_word[i], new_word[i + 1])
        pair_counts[pair] += freq
        pair_to_words[pair].add(new_word)
        heapq.heappush(heap, (-pair_counts[pair], pair))


def apply_bpe(word: str, merges: list[tuple[str, str]]) -> list[str]:
    """Encode a single word using the learned merges in training order."""
    merge_rank = {pair: i for i, pair in enumerate(merges)}
    symbols = list(word_to_symbols(word.lower()))

    while len(symbols) > 1:
        pairs_here = [
            (symbols[i], symbols[i + 1])
            for i in range(len(symbols) - 1)
        ]
        candidates = [
            (merge_rank[pair], pair)
            for pair in pairs_here
            if pair in merge_rank
        ]

        if not candidates:
            break

        _, best_pair = min(candidates)
        symbols = list(merge_word(tuple(symbols), best_pair))

    return symbols


def load_corpus(path: Path) -> str:
    """Read the training corpus from disk."""
    if not path.exists():
        raise FileNotFoundError(
            f"Could not find {path}. Put corpus.txt next to train_bpe.py."
        )
    return path.read_text(encoding="utf-8")


def save_json(path: Path, data: Any) -> None:
    """Write JSON in a readable format."""
    path.write_text(json.dumps(data, indent=2), encoding="utf-8")


def print_merge_examples(merges: list[tuple[str, str]]) -> None:
    """Show the first and last learned merge rules."""
    print("\n--- First 20 merges learned ---")
    for i, (a, b) in enumerate(merges[:20], start=1):
        print(f"  {i:3d}. {a!r} + {b!r} -> {a + b!r}")

    print("\n--- Last 20 merges learned ---")
    start_index = max(1, len(merges) - 19)
    for i, (a, b) in enumerate(merges[-20:], start=start_index):
        print(f"  {i:3d}. {a!r} + {b!r} -> {a + b!r}")


def print_encoding_examples(merges: list[tuple[str, str]]) -> None:
    """Encode a few words so the learned tokenizer is easy to inspect."""
    print("\n--- Encoding some test words ---")
    test_words = [
        "darcy",
        "elizabeth",
        "unhappiness",
        "rabbit-hole",
        "wonderland",
        "netherfield",
        "extraordinary",
        "gryphon",
    ]
    for word in test_words:
        tokens = apply_bpe(word, merges)
        print(f"  {word!r:20s} -> {tokens}")


def main() -> None:
    corpus_text = load_corpus(CORPUS_PATH)

    print(
        f"corpus length: {len(corpus_text):,} characters, "
        f"{len(corpus_text.split()):,} whitespace-split words"
    )

    merges, vocab = train_bpe(corpus_text, NUM_MERGES, verbose_every=100)

    print(f"\nlearned {len(merges)} merges, final vocab size {len(vocab)}")

    save_json(MERGES_PATH, [list(pair) for pair in merges])
    save_json(VOCAB_PATH, vocab)
    print(f"saved merges to {MERGES_PATH.name}")
    print(f"saved vocab to {VOCAB_PATH.name}")

    print_merge_examples(merges)
    print_encoding_examples(merges)


if __name__ == "__main__":
    main()
