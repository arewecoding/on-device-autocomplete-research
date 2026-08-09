"""
encode_corpus.py

Turn a raw text corpus into a numpy array of token IDs, using a previously
trained BPE tokenizer (merges.json + vocab.json from train_bpe.py).

Two things this specifically avoids, both lessons learned the hard way
earlier in this project:

  1. Never holds the whole corpus (or a full per-token list of it) in memory
     at once — reads the file twice, streaming line by line both times.

  2. Never re-runs the BPE merge algorithm once per WORD OCCURRENCE (which
     would mean running it 598,163 times just for the word "the"). Instead,
     it runs BPE once per DISTINCT word type (531,849 times, not 105 million),
     caches the result, and looks up the cache for every occurrence. This is
     the same "count once, reuse everywhere" idea as get_word_frequencies,
     just applied to encoding instead of counting.

Usage:
    python3 encode_corpus.py --corpus wikitext103_full.txt \\
                              --merges merges.json --vocab vocab.json \\
                              --out tokens.npy
"""

import argparse
import json
import re
from collections import Counter

import numpy as np

WORD_PATTERN = re.compile(r"\w+|[^\w\s]")
END_OF_WORD = "</w>"


def get_word_frequencies_from_file(path: str, encoding: str = "utf-8") -> Counter:
    """Same memory-safe streaming counter used during BPE training."""
    counts: Counter = Counter()
    with open(path, "r", encoding=encoding) as f:
        for line in f:
            counts.update(WORD_PATTERN.findall(line.lower()))
    return counts


def word_to_symbols(word: str) -> tuple:
    return tuple(word) + (END_OF_WORD,)


def merge_word(word: tuple, pair: tuple) -> tuple:
    merged_symbol = pair[0] + pair[1]
    new_word = []
    i = 0
    while i < len(word):
        if i < len(word) - 1 and (word[i], word[i + 1]) == pair:
            new_word.append(merged_symbol)
            i += 2
        else:
            new_word.append(word[i])
            i += 1
    return tuple(new_word)


def apply_bpe(word: str, merge_rank: dict) -> list:
    """Encode a single word using the learned merges, in the order they
    were learned (earlier merges = higher priority)."""
    symbols = list(word_to_symbols(word))
    while len(symbols) > 1:
        pairs_here = [(symbols[i], symbols[i + 1]) for i in range(len(symbols) - 1)]
        candidates = [(merge_rank[p], p) for p in pairs_here if p in merge_rank]
        if not candidates:
            break
        _, best_pair = min(candidates)
        symbols = list(merge_word(tuple(symbols), best_pair))
    return symbols


def build_encode_cache(word_freqs: dict, merge_rank: dict, symbol_to_id: dict) -> dict:
    """
    Run BPE ONCE per distinct word type, cache word -> list of token IDs.
    Unknown symbols (shouldn't normally happen if vocab.json came from this
    same corpus) fall back to a single <UNK> id so encoding never crashes.
    """
    unk_id = symbol_to_id.get("<unk>", 0)
    cache = {}
    for word in word_freqs:
        symbols = apply_bpe(word, merge_rank)
        cache[word] = [symbol_to_id.get(sym, unk_id) for sym in symbols]
    return cache


def main():
    parser = argparse.ArgumentParser(description="Encode a text corpus into BPE token IDs")
    parser.add_argument("--corpus", required=True)
    parser.add_argument("--merges", required=True)
    parser.add_argument("--vocab", required=True)
    parser.add_argument("--out", default="tokens.npy")
    args = parser.parse_args()

    with open(args.merges) as f:
        merges = [tuple(pair) for pair in json.load(f)]
    merge_rank = {pair: i for i, pair in enumerate(merges)}

    with open(args.vocab) as f:
        vocab = json.load(f)
    symbol_to_id = {sym: i for i, sym in enumerate(vocab)}

    print(f"vocab size: {len(vocab)}")
    print(f"merges: {len(merges)}")

    # --- Pass 1: count distinct word types (same streaming counter as training) ---
    print("\npass 1/2: counting word frequencies...")
    word_freqs = get_word_frequencies_from_file(args.corpus)
    print(f"distinct word types: {len(word_freqs):,}   "
          f"total word occurrences: {sum(word_freqs.values()):,}")

    # --- Build the per-word-type encode cache (this is the expensive part,
    #     but only proportional to VOCABULARY size, not corpus size) ---
    print("\nbuilding per-word-type BPE encode cache...")
    cache = build_encode_cache(word_freqs, merge_rank, symbol_to_id)

    # Total token count = sum over word types of (occurrences * subword pieces)
    total_tokens = sum(word_freqs[w] * len(cache[w]) for w in word_freqs)
    print(f"total tokens after subword splitting: {total_tokens:,}")

    # Choose the smallest safe dtype for the vocab size, to keep the token
    # array itself memory-efficient (a plain Python list of this many ints
    # would need many GB of overhead; a fixed-width numpy array needs
    # exactly total_tokens * dtype_size bytes, nothing more).
    dtype = np.uint16 if len(vocab) <= 65535 else np.uint32
    print(f"using dtype {dtype.__name__} "
          f"({total_tokens * np.dtype(dtype).itemsize / 1e6:.1f} MB array)")

    token_ids = np.empty(total_tokens, dtype=dtype)

    # --- Pass 2: stream through the corpus again, writing into the
    #     preallocated array using the cache (no re-running BPE at all now) ---
    print("\npass 2/2: encoding corpus using the cache...")
    write_pos = 0
    with open(args.corpus, "r", encoding="utf-8") as f:
        for line in f:
            for word in WORD_PATTERN.findall(line.lower()):
                ids = cache[word]
                n = len(ids)
                token_ids[write_pos:write_pos + n] = ids
                write_pos += n

    assert write_pos == total_tokens, f"expected {total_tokens}, wrote {write_pos}"

    np.save(args.out, token_ids)
    print(f"\nsaved {write_pos:,} tokens to {args.out}")


if __name__ == "__main__":
    main()
