"""Build a privacy-conscious next-word-prediction dataset.

The dataset has two deliberately separate roles:

1. WikiText-103 supplies general English language modelling data.
2. Four non-personal Obsidian-note categories supply the target note-taking
   domain: technical brainstorms, design decisions, short explanations, and
   project ideas.

The script never edits the source vaults. It reads UTF-8 Markdown, removes
Markdown/code/math/Obsidian syntax, redacts obvious identifiers, deduplicates
documents, assigns splits at source-file level, and writes provenance-aware
JSONL plus flat-text compatibility corpora.

The flat files are convenient for the current encode_corpus.py. The JSONL
files are canonical because they preserve document boundaries and provenance.
"""

from __future__ import annotations

import argparse
import hashlib
import heapq
import json
import math
import re
import unicodedata
from collections import Counter, defaultdict
from dataclasses import asdict, dataclass
from pathlib import Path
from typing import Iterable, Iterator, Sequence

try:
    import pyarrow as pa
    import pyarrow.ipc as ipc
except ImportError as exc:  # pragma: no cover - dependency check
    raise SystemExit(
        "PyArrow is required to read the cached Hugging Face Arrow files. "
        "Install it with: python -m pip install pyarrow"
    ) from exc


VERSION = "1.0.0"
DEFAULT_NOTES_ROOT = Path(r"C:\Users\ADMIN\Documents\Notes")
DEFAULT_OUTPUT_ROOT = Path("data/next_word_v1/generated")
DEFAULT_HF_DATASETS_CACHE = Path(r"C:\Users\ADMIN\.cache\huggingface\datasets")

WORD_RE = re.compile(r"\b[\w][\w'’-]*\b", flags=re.UNICODE)
EMAIL_RE = re.compile(r"(?i)\b[A-Z0-9._%+-]+@[A-Z0-9.-]+\.[A-Z]{2,}\b")
URL_RE = re.compile(r"(?i)\b(?:https?://|www\.)\S+")
IP_RE = re.compile(r"(?<!\d)(?:\d{1,3}\.){3}\d{1,3}(?!\d)")
PHONE_RE = re.compile(r"(?<!\w)(?:\+\d{1,3}[ -]?)?(?:\(?\d{3}\)?[ -]?)\d{3}[ -]\d{4}(?!\w)")
SECRET_RE = re.compile(
    r"(?im)\b(api[_ -]?key|access[_ -]?token|secret|password)\b\s*[:=]\s*[^\s`]{8,}"
)
ASSISTANT_OPENING_RE = re.compile(
    r"(?is)^\s*(?:certainly[!,.]|this is a great architectural move|"
    r"below is a concise|first off, stop doubting|creating .{0,100} is an exciting project|"
    r"building .{0,100} can be a rewarding project)"
)
WIKITEXT_ARTICLE_HEADING_RE = re.compile(r"^\s*=\s+[^=].*?\s+=\s*$")

PERSONAL_PATH_PARTS = {
    "journal",
    "relationship",
    "therapist",
    "personal",
    "stat-map",
}

# Explicitly selected user-authored notes. AI conversations, generated reports,
# large documentation dumps, papers, and personal journals are intentionally
# absent. Paths are relative to DEFAULT_NOTES_ROOT.
TECHNICAL_BRAINSTORM_FILES = (
    Path("AI Notes/plans-projects/Interesting Stuff/Interesting Idea/Thoughts about Transformers, Attention and Information.md"),
    Path("AI Notes/plans-projects/Ideas/idk1.md"),
    Path("AI Notes/plans-projects/Projects/Notes App/V1/Design/Ideas.md"),
    Path("AI Notes/plans-projects/Projects/Notes App/V1/Design/PDF App and Writable notes.md"),
)

DESIGN_DECISION_ROOTS = (
    Path("AI Notes/plans-projects/Projects/Notes App/V1/Notes"),
    Path("AI Notes/plans-projects/Projects/Notes App/V1/BUGS"),
)
DESIGN_DECISION_FILES = (
    Path("AI Notes/plans-projects/Projects/Notes App/V1/Design/PDF viewer and Canvas (Skia Canvas Kit).md"),
    Path("AI Notes/plans-projects/Projects/Notes App/V1/Design/Things to do.md"),
    Path("AI Notes/plans-projects/Projects/Notes App/V1/Progress.md"),
)

SHORT_EXPLANATION_ROOTS = (
    Path("Study"),
    Path("Vault 1/Vault 1/Study"),
)

PROJECT_IDEA_ROOTS: tuple[Path, ...] = ()
PROJECT_IDEA_FILES = (
    Path("AI Notes/plans-projects/Projects/ToDo App - TUI/First Draft.md"),
    Path("AI Notes/plans-projects/Projects/Anime Recommender System/Ideation.md"),
)

# Content review found these to be personal, assistant-generated, or to contain
# direct identifiers despite living outside a Journal directory.
EXPLICIT_EXCLUDE_FILES = {
    Path("AI Notes/plans-projects/Projects/Notes App/V1/Notes/Untitled.md"),
    Path("Vault 1/Vault 1/Planning/Finances.md"),
    Path("Vault 1/Vault 1/Planning/Future Projects/Project Nexus (Open-Source AI Gateway).md"),
    Path("Vault 1/Vault 1/Study/CMI/Admission and Financial Assistance.md"),
    Path("Vault 1/Vault 1/Study/CMI Prep/Pre Exam Prep.md"),
    Path("Vault 1/Vault 1/Study/CMI Prep/quick notes.md"),
    Path("Vault 1/Vault 1/Study/CMI/Sem 2/LAA/LAA Assignment 4.md"),
}

# A small number of mixed notes have a clearly labelled user-authored prefix.
# Keep only that prefix; never train on the assistant response that follows.
SOURCE_TRUNCATION_MARKERS = {
    Path("AI Notes/plans-projects/Projects/Anime Recommender System/Ideation.md"):
        "#### Gemini Answer",
}

# The migrated "Old notes..." copies overlap with better-organized notes in
# Vault 1. Excluding them prevents fuzzy duplicates before split assignment.
LOCAL_EXCLUDE_SUBSTRINGS = (
    "old notes that are to be injested properly",
    "chat-with-gpt",
    "claude",
    "gpt convo",
)


@dataclass(frozen=True)
class SourceDocument:
    source_id: str
    category: str
    relative_path: str
    text: str
    word_count: int
    content_sha256: str


@dataclass(frozen=True)
class Record:
    id: str
    split: str
    source: str
    category: str
    text: str
    word_count: int
    content_sha256: str
    source_id: str
    relative_path: str | None
    license: str


def stable_hash(value: str, seed: str = "") -> str:
    return hashlib.sha256(f"{seed}\0{value}".encode("utf-8")).hexdigest()


def word_count(text: str) -> int:
    return len(WORD_RE.findall(text))


def normalize_for_dedup(text: str) -> str:
    text = unicodedata.normalize("NFKC", text).lower()
    text = re.sub(r"\s+", " ", text)
    return text.strip()


def redact_identifiers(text: str, counters: Counter[str]) -> str:
    substitutions = (
        (SECRET_RE, "SECRET", "secret_like"),
        (EMAIL_RE, "EMAIL", "email"),
        (URL_RE, "URL", "url"),
        (IP_RE, "IP_ADDRESS", "ip_address"),
        (PHONE_RE, "PHONE", "phone"),
    )
    for pattern, replacement, label in substitutions:
        text, count = pattern.subn(replacement, text)
        counters[label] += count
    return text


def remove_frontmatter(lines: list[str]) -> list[str]:
    while lines and not lines[0].strip():
        lines.pop(0)
    if not lines or lines[0].strip() != "---":
        return lines
    for index in range(1, min(len(lines), 100)):
        if lines[index].strip() == "---":
            return lines[index + 1 :]
    return lines


def strip_fenced_regions(lines: list[str]) -> list[str]:
    output: list[str] = []
    in_code = False
    in_math = False
    for line in lines:
        stripped = line.strip()
        if stripped.startswith("```") or stripped.startswith("~~~"):
            in_code = not in_code
            continue
        if stripped.startswith("$$") and stripped.endswith("$$") and len(stripped) > 4:
            output.append("MATH")
            continue
        if stripped == "$$":
            if not in_math:
                output.append("MATH")
            in_math = not in_math
            continue
        if in_code or in_math:
            continue
        output.append(line)
    return output


def clean_markdown(raw: str, redactions: Counter[str]) -> str:
    text = unicodedata.normalize("NFC", raw.replace("\r\n", "\n"))
    lines = strip_fenced_regions(remove_frontmatter(text.split("\n")))
    text = "\n".join(lines)

    # Obsidian comments and embeds.
    text = re.sub(r"(?s)%%.*?%%", " ", text)
    text = re.sub(r"!\[\[[^\]]+\]\]", " ", text)

    # Obsidian links keep the display label (or target when no alias exists).
    text = re.sub(r"\[\[([^\]|]+)\|([^\]]+)\]\]", r"\2", text)
    text = re.sub(r"\[\[([^\]]+)\]\]", r"\1", text)

    # Markdown links retain human-readable anchor text; images disappear.
    text = re.sub(r"!\[[^\]]*\]\([^)]*\)", " ", text)
    text = re.sub(r"\[([^\]]+)\]\([^)]*\)", r"\1", text)

    # Remove block LaTeX and inline equations while retaining surrounding prose.
    text = re.sub(r"(?s)\\\[.*?\\\]", " MATH ", text)
    text = re.sub(r"(?s)\\begin\{[^}]+\}.*?\\end\{[^}]+\}", " MATH ", text)
    text = re.sub(r"\$[^$\n]+\$", " MATH ", text)

    # Inline code names can be useful vocabulary; remove only the delimiters.
    text = re.sub(r"`([^`\n]+)`", r"\1", text)
    text = re.sub(r"<[^>]+>", " ", text)
    text = redact_identifiers(text, redactions)

    cleaned_lines: list[str] = []
    for line in text.split("\n"):
        stripped = line.strip()
        if not stripped:
            if cleaned_lines and cleaned_lines[-1] != "":
                cleaned_lines.append("")
            continue
        if re.match(r"^\|?(?:\s*:?-+:?\s*\|)+", stripped):
            continue
        if stripped.startswith("|") and stripped.endswith("|"):
            stripped = stripped.strip("|").replace("|", ". ")
        stripped = re.sub(r"^#{1,6}\s*", "", stripped)
        stripped = re.sub(r"^>\s*(?:\[![^\]]+\]\s*)?", "", stripped)
        stripped = re.sub(r"^\s*(?:[-*+]\s+|\d+[.)]\s+)", "", stripped)
        stripped = re.sub(r"^\[[ xX]\]\s*", "", stripped)
        stripped = stripped.replace("**", "").replace("__", "")
        stripped = re.sub(r"(?<!\w)[*_~]+|[*_~]+(?!\w)", "", stripped)
        stripped = re.sub(r"\s+\^[\w-]+$", "", stripped)
        stripped = stripped.replace("[]", "")
        stripped = re.sub(r"\(URL\)", "URL", stripped)
        stripped = re.sub(r"[ \t]+", " ", stripped).strip()
        if stripped:
            cleaned_lines.append(stripped)

    text = "\n".join(cleaned_lines)
    text = re.sub(r"\n{3,}", "\n\n", text).strip()
    return text


def iter_markdown_files(root: Path) -> Iterator[Path]:
    if not root.exists():
        return
    for path in sorted(root.rglob("*.md"), key=lambda item: item.as_posix().lower()):
        if any(part.lower() in {".obsidian", ".git", "stat-map"} for part in path.parts):
            continue
        yield path


def assert_non_personal(path: Path, notes_root: Path) -> None:
    relative_parts = {part.lower() for part in path.relative_to(notes_root).parts}
    blocked = relative_parts & PERSONAL_PATH_PARTS
    if blocked:
        raise ValueError(f"Refusing personal path {path}; matched {sorted(blocked)}")


def collect_candidate_paths(notes_root: Path) -> dict[str, list[Path]]:
    categories: dict[str, list[Path]] = defaultdict(list)

    for relative in TECHNICAL_BRAINSTORM_FILES:
        categories["technical_brainstorming"].append(notes_root / relative)

    for relative_root in DESIGN_DECISION_ROOTS:
        categories["design_decisions"].extend(iter_markdown_files(notes_root / relative_root))
    categories["design_decisions"].extend(notes_root / path for path in DESIGN_DECISION_FILES)

    for relative_root in SHORT_EXPLANATION_ROOTS:
        categories["short_explanations"].extend(iter_markdown_files(notes_root / relative_root))

    for relative_root in PROJECT_IDEA_ROOTS:
        categories["project_ideas"].extend(iter_markdown_files(notes_root / relative_root))
    categories["project_ideas"].extend(notes_root / path for path in PROJECT_IDEA_FILES)

    assigned: set[Path] = set()
    explicit_excludes = {(notes_root / path).resolve() for path in EXPLICIT_EXCLUDE_FILES}
    result: dict[str, list[Path]] = {}
    for category in (
        "technical_brainstorming",
        "design_decisions",
        "short_explanations",
        "project_ideas",
    ):
        kept: list[Path] = []
        for path in categories[category]:
            path = path.resolve()
            if not path.exists() or path in assigned or path in explicit_excludes:
                continue
            lowered = path.as_posix().lower()
            if any(fragment in lowered for fragment in LOCAL_EXCLUDE_SUBSTRINGS):
                continue
            assert_non_personal(path, notes_root.resolve())
            kept.append(path)
            assigned.add(path)
        result[category] = sorted(kept, key=lambda item: item.as_posix().lower())
    return result


def load_local_documents(
    notes_root: Path,
    min_words: int,
    redactions: Counter[str],
) -> tuple[dict[str, list[SourceDocument]], dict[str, int]]:
    candidates = collect_candidate_paths(notes_root)
    documents: dict[str, list[SourceDocument]] = defaultdict(list)
    audit = Counter()
    seen_content: dict[str, str] = {}

    for category, paths in candidates.items():
        audit[f"candidate_files_{category}"] = len(paths)
        for path in paths:
            relative_path = path.relative_to(notes_root)
            raw = path.read_text(encoding="utf-8")
            marker = SOURCE_TRUNCATION_MARKERS.get(relative_path)
            if marker and marker in raw:
                raw = raw.split(marker, 1)[0]
                audit["truncated_mixed_source_files"] += 1
            text = clean_markdown(raw, redactions)
            words = word_count(text)
            if words < min_words:
                audit["skipped_too_short"] += 1
                continue
            if ASSISTANT_OPENING_RE.search(text):
                audit["skipped_assistant_opening"] += 1
                continue
            normalized = normalize_for_dedup(text)
            content_hash = stable_hash(normalized)
            relative = relative_path.as_posix()
            if content_hash in seen_content:
                audit["skipped_duplicate_files"] += 1
                continue
            seen_content[content_hash] = relative
            source_id = stable_hash(relative, seed="local-source")[:20]
            documents[category].append(
                SourceDocument(
                    source_id=source_id,
                    category=category,
                    relative_path=relative,
                    text=text,
                    word_count=words,
                    content_sha256=content_hash,
                )
            )
    return dict(documents), dict(audit)


def stratified_source_splits(
    documents: dict[str, list[SourceDocument]],
    seed: str,
) -> dict[str, list[SourceDocument]]:
    splits: dict[str, list[SourceDocument]] = defaultdict(list)
    for category, items in documents.items():
        count = len(items)
        if count < 3:
            # Too little independent material for a meaningful category
            # holdout. Keep it in train rather than pretending one note is a
            # useful validation set.
            ordered = sorted(items, key=lambda item: stable_hash(item.source_id, seed=seed))
            splits["train"].extend(ordered)
            continue

        # Balance by words, not only file counts. Note sizes vary from a few
        # dozen words to long lecture notes; a hash-slice can otherwise make
        # validation several times larger than test. Greedy squared-error
        # assignment keeps long documents together while approaching 80/10/10.
        total_words = sum(item.word_count for item in items)
        targets = {
            "train": total_words * 0.80,
            "validation": total_words * 0.10,
            "test": total_words * 0.10,
        }
        assigned_words = {split: 0 for split in targets}
        assigned_items: dict[str, list[SourceDocument]] = {split: [] for split in targets}
        ordered = sorted(
            items,
            key=lambda item: (-item.word_count, stable_hash(item.source_id, seed=seed)),
        )

        for item in ordered:
            best_split = min(
                targets,
                key=lambda candidate: sum(
                    (
                        assigned_words[split]
                        + (item.word_count if split == candidate else 0)
                        - targets[split]
                    )
                    ** 2
                    / max(1.0, targets[split] ** 2)
                    for split in targets
                ),
            )
            assigned_items[best_split].append(item)
            assigned_words[best_split] += item.word_count

        # Extremely uneven tiny categories can leave a holdout empty. Move the
        # smallest training document so every category remains represented.
        for holdout in ("validation", "test"):
            if not assigned_items[holdout] and len(assigned_items["train"]) > 1:
                moved = min(assigned_items["train"], key=lambda item: item.word_count)
                assigned_items["train"].remove(moved)
                assigned_items[holdout].append(moved)

        for split, assigned in assigned_items.items():
            splits[split].extend(assigned)
    return dict(splits)


def local_records(splits: dict[str, list[SourceDocument]]) -> dict[str, list[Record]]:
    records: dict[str, list[Record]] = defaultdict(list)
    for split, documents in splits.items():
        for document in documents:
            records[split].append(
                Record(
                    id=f"local-{document.source_id}",
                    split=split,
                    source="local_notes",
                    category=document.category,
                    text=document.text,
                    word_count=document.word_count,
                    content_sha256=document.content_sha256,
                    source_id=document.source_id,
                    relative_path=document.relative_path,
                    license="private-user-owned",
                )
            )
        records[split].sort(key=lambda item: stable_hash(item.id, seed=f"order-{split}"))
    return dict(records)


def find_wikitext_arrow_dir(cache_root: Path) -> Path:
    pattern = "Salesforce___wikitext/wikitext-103-raw-v1/0.0.0/*"
    candidates = sorted(path for path in cache_root.glob(pattern) if path.is_dir())
    for path in reversed(candidates):
        if list(path.glob("wikitext-train*.arrow")):
            return path
    raise FileNotFoundError(
        "Could not find cached wikitext-103-raw-v1 Arrow files under "
        f"{cache_root}. Load Salesforce/wikitext once or pass --wikitext-arrow-dir."
    )


def iter_arrow_strings(paths: Sequence[Path]) -> Iterator[str]:
    for path in paths:
        with pa.memory_map(str(path), "r") as source:
            reader = ipc.open_stream(source)
            for batch in reader:
                column = batch.column(batch.schema.get_field_index("text"))
                # Converting one Arrow batch at a time is substantially faster
                # than crossing the Python/C boundary once per scalar value.
                for value in column.to_pylist():
                    yield value or ""


def clean_wikitext_article(lines: Sequence[str]) -> str:
    text = "\n".join(line.strip() for line in lines)
    replacements = {
        "@-@": "-",
        "@,@": ",",
        "@.@": ".",
    }
    for old, new in replacements.items():
        text = text.replace(old, new)
    text = re.sub(r"^\s*=+\s*(.*?)\s*=+\s*$", r"\1", text, flags=re.MULTILINE)
    text = re.sub(r"[ \t]+", " ", text)
    text = re.sub(r"\n{3,}", "\n\n", text).strip()
    return text


def iter_wikitext_articles(paths: Sequence[Path]) -> Iterator[tuple[str, str]]:
    current: list[str] = []
    title = "untitled"
    for raw in iter_arrow_strings(paths):
        line = raw.strip()
        if WIKITEXT_ARTICLE_HEADING_RE.match(line):
            if current:
                text = clean_wikitext_article(current)
                if text:
                    yield title, text
            title = re.sub(r"^\s*=+\s*|\s*=+\s*$", "", line).strip()
            current = [line]
        elif line:
            current.append(line)
        elif current and current[-1] != "":
            current.append("")
    if current:
        text = clean_wikitext_article(current)
        if text:
            yield title, text


def wiki_record(split: str, title: str, text: str) -> Record:
    # WikiText has already been normalized and deduplicated upstream. Avoid a
    # second full Unicode/regex normalization over ~500 MB during every build.
    content_hash = hashlib.sha256(text.encode("utf-8")).hexdigest()
    source_id = stable_hash(title + "\0" + content_hash, seed="wikitext")[:20]
    return Record(
        id=f"wiki-{source_id}",
        split=split,
        source="wikitext_103_raw",
        category="general_base",
        text=text,
        word_count=len(text.split()),
        content_sha256=content_hash,
        source_id=source_id,
        relative_path=None,
        license="CC-BY-SA-4.0",
    )


def iter_wikitext_records(
    arrow_dir: Path,
    split: str,
    min_words: int = 80,
) -> Iterator[Record]:
    paths = sorted(arrow_dir.glob(f"wikitext-{split}*.arrow"))
    if not paths:
        raise FileNotFoundError(f"No Arrow files for split {split!r} in {arrow_dir}")
    seen: set[str] = set()
    for title, text in iter_wikitext_articles(paths):
        record = wiki_record(split, title, text)
        if record.word_count < min_words or record.content_sha256 in seen:
            continue
        seen.add(record.content_sha256)
        yield record


def load_wikitext_split(
    arrow_dir: Path,
    split: str,
    min_words: int = 80,
) -> list[Record]:
    return list(iter_wikitext_records(arrow_dir, split, min_words=min_words))


def sample_records_by_word_budget(
    records: Iterable[Record],
    target_words: int,
    seed: str,
) -> list[Record]:
    """Select whole documents by deterministic hash priority.

    This avoids taking only the first topics from WikiText and avoids cutting an
    article in the middle. A heap keeps the lowest-priority-hash documents whose
    combined size is close to the requested budget.
    """

    heap: list[tuple[int, int, Record]] = []
    total_words = 0
    serial = 0
    for record in records:
        priority = int(stable_hash(record.id, seed=seed)[:16], 16)
        heapq.heappush(heap, (-priority, serial, record))
        serial += 1
        total_words += record.word_count
        while heap and total_words - heap[0][2].word_count >= target_words:
            _, _, removed = heapq.heappop(heap)
            total_words -= removed.word_count

    selected = [item[2] for item in heap]
    selected.sort(key=lambda item: stable_hash(item.id, seed=f"order-{seed}"))
    return selected


def sample_anchor_records(
    records: Sequence[Record],
    target_words: int,
    seed: str,
) -> list[Record]:
    """Choose a reproducible whole-document anchor close to a small budget."""

    if not records or target_words <= 0:
        return []
    ordered = sorted(records, key=lambda item: stable_hash(item.id, seed=seed))
    maximum = math.ceil(target_words * 1.10)
    minimum = math.floor(target_words * 0.90)
    selected: list[Record] = []
    total = 0
    for record in ordered:
        if total + record.word_count <= maximum:
            selected.append(record)
            total += record.word_count
            if total >= minimum:
                break
    if total < minimum:
        # A single article may be larger than the entire adaptation anchor.
        # Prefer the article closest to the target over a large overshoot.
        closest = min(records, key=lambda item: abs(item.word_count - target_words))
        if not selected or abs(closest.word_count - target_words) < abs(total - target_words):
            selected = [closest]
    return sorted(selected, key=lambda item: stable_hash(item.id, seed=f"order-{seed}"))


def validate_no_leakage(record_sets: dict[str, list[Record]]) -> None:
    source_owner: dict[str, str] = {}
    content_owner: dict[str, str] = {}
    for split, records in record_sets.items():
        for record in records:
            previous = source_owner.setdefault(record.source_id, split)
            if previous != split:
                raise ValueError(f"Source leakage: {record.source_id} in {previous} and {split}")
            previous_content = content_owner.setdefault(record.content_sha256, split)
            if previous_content != split:
                raise ValueError(
                    f"Content leakage: {record.content_sha256} in {previous_content} and {split}"
                )


def write_jsonl(path: Path, records: Sequence[Record]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("w", encoding="utf-8", newline="\n") as handle:
        for record in records:
            handle.write(json.dumps(asdict(record), ensure_ascii=False) + "\n")


def write_flat_text(path: Path, records: Sequence[Record]) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    with path.open("w", encoding="utf-8", newline="\n") as handle:
        for index, record in enumerate(records):
            text = record.text.strip()
            if text and text[-1] not in ".!?":
                text += "."
            if index:
                handle.write("\n\n")
            handle.write(text)
            handle.write("\n")


def interleave_by_hash(record_groups: Sequence[Sequence[Record]], seed: str) -> list[Record]:
    combined = [record for group in record_groups for record in group]
    return sorted(combined, key=lambda item: stable_hash(item.id, seed=seed))


def summarize(records: Sequence[Record]) -> dict[str, object]:
    by_category: dict[str, dict[str, int]] = defaultdict(lambda: {"records": 0, "words": 0})
    for record in records:
        by_category[record.category]["records"] += 1
        by_category[record.category]["words"] += record.word_count
    return {
        "records": len(records),
        "words": sum(record.word_count for record in records),
        "by_category": dict(sorted(by_category.items())),
    }


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--notes-root", type=Path, default=DEFAULT_NOTES_ROOT)
    parser.add_argument("--output-root", type=Path, default=DEFAULT_OUTPUT_ROOT)
    parser.add_argument("--hf-cache", type=Path, default=DEFAULT_HF_DATASETS_CACHE)
    parser.add_argument("--wikitext-arrow-dir", type=Path)
    parser.add_argument("--base-train-words", type=int, default=5_000_000)
    parser.add_argument("--small-base-words", type=int, default=750_000)
    parser.add_argument("--adapt-explanation-words", type=int, default=4_000)
    parser.add_argument("--min-local-words", type=int, default=20)
    parser.add_argument("--seed", default="next-word-v1-2026-08-09")
    return parser.parse_args()


def main() -> None:
    args = parse_args()
    notes_root = args.notes_root.resolve()
    output_root = args.output_root.resolve()
    arrow_dir = (
        args.wikitext_arrow_dir.resolve()
        if args.wikitext_arrow_dir
        else find_wikitext_arrow_dir(args.hf_cache)
    )

    redactions: Counter[str] = Counter()
    local_documents, local_audit = load_local_documents(
        notes_root=notes_root,
        min_words=args.min_local_words,
        redactions=redactions,
    )
    split_documents = stratified_source_splits(local_documents, seed=args.seed)
    local = local_records(split_documents)

    print("Loading WikiText-103 train articles from the local cache...")
    wiki_train = sample_records_by_word_budget(
        iter_wikitext_records(arrow_dir, "train"),
        target_words=args.base_train_words,
        seed=f"{args.seed}-base-train",
    )
    wiki_validation = load_wikitext_split(arrow_dir, "validation")
    wiki_test = load_wikitext_split(arrow_dir, "test")

    all_split_records = {
        "train": interleave_by_hash((wiki_train, local.get("train", [])), f"{args.seed}-train"),
        "validation": interleave_by_hash(
            (wiki_validation, local.get("validation", [])), f"{args.seed}-validation"
        ),
        "test": interleave_by_hash((wiki_test, local.get("test", [])), f"{args.seed}-test"),
    }
    validate_no_leakage(all_split_records)

    jsonl_dir = output_root / "jsonl"
    for split, records in all_split_records.items():
        write_jsonl(jsonl_dir / f"{split}.jsonl", records)
        write_jsonl(jsonl_dir / f"local_{split}.jsonl", local.get(split, []))

    # Flat text corpora for the current streaming encoder.
    flat_dir = output_root / "flat"
    pretrain_records = all_split_records["train"]
    local_train = local.get("train", [])
    explanation_records = [
        record for record in local_train if record.category == "short_explanations"
    ]
    other_local_records = [
        record for record in local_train if record.category != "short_explanations"
    ]
    sampled_explanations = sample_records_by_word_budget(
        explanation_records,
        target_words=args.adapt_explanation_words,
        seed=f"{args.seed}-adapt-explanations",
    )
    adapt_local = interleave_by_hash(
        (other_local_records, sampled_explanations), f"{args.seed}-adapt-local"
    )
    local_train_words = sum(record.word_count for record in adapt_local)
    anchor_records = sample_anchor_records(
        wiki_train,
        target_words=max(1, local_train_words),
        seed=f"{args.seed}-adapt-anchor",
    )
    adapt_records = interleave_by_hash((adapt_local, anchor_records), f"{args.seed}-adapt")
    small_base = sample_records_by_word_budget(
        wiki_train,
        target_words=args.small_base_words,
        seed=f"{args.seed}-small",
    )
    small_experiment = interleave_by_hash((small_base, local_train), f"{args.seed}-small-order")

    write_flat_text(flat_dir / "corpus_pretrain.txt", pretrain_records)
    write_flat_text(flat_dir / "corpus_adapt.txt", adapt_records)
    write_flat_text(flat_dir / "corpus_experiment_small.txt", small_experiment)
    write_flat_text(flat_dir / "validation_local.txt", local.get("validation", []))
    write_flat_text(flat_dir / "test_local.txt", local.get("test", []))
    write_flat_text(flat_dir / "validation_base.txt", wiki_validation)
    write_flat_text(flat_dir / "test_base.txt", wiki_test)

    manifest = {
        "dataset": "next_word_v1",
        "version": VERSION,
        "seed": args.seed,
        "notes_root": str(notes_root),
        "wikitext_arrow_dir": str(arrow_dir),
        "sources": {
            "local_notes": {
                "license": "private-user-owned",
                "personal_paths_allowed": False,
                "categories": list(local_documents),
            },
            "wikitext_103_raw": {
                "license": "CC-BY-SA-4.0",
                "dataset": "Salesforce/wikitext",
                "config": "wikitext-103-raw-v1",
                "url": "https://huggingface.co/datasets/Salesforce/wikitext",
            },
        },
        "build_config": {
            "base_train_word_budget": args.base_train_words,
            "small_base_word_budget": args.small_base_words,
            "adapt_explanation_word_budget": args.adapt_explanation_words,
            "min_local_words": args.min_local_words,
        },
        "local_audit": local_audit,
        "redactions": dict(redactions),
        "splits": {split: summarize(records) for split, records in all_split_records.items()},
        "local_splits": {split: summarize(local.get(split, [])) for split in ("train", "validation", "test")},
        "flat_corpora": {
            "corpus_pretrain": summarize(pretrain_records),
            "corpus_adapt": summarize(adapt_records),
            "corpus_adapt_local": summarize(adapt_local),
            "corpus_experiment_small": summarize(small_experiment),
            "adapt_base_anchor_words": sum(record.word_count for record in anchor_records),
        },
    }
    output_root.mkdir(parents=True, exist_ok=True)
    (output_root / "manifest.json").write_text(
        json.dumps(manifest, indent=2, ensure_ascii=False) + "\n",
        encoding="utf-8",
    )

    print(json.dumps({"output_root": str(output_root), **manifest["flat_corpora"]}, indent=2))


if __name__ == "__main__":
    main()
