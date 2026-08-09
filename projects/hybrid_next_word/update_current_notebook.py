"""Refresh the user's current Colab notebook while preserving its Drive path."""

from __future__ import annotations

import json
from pathlib import Path


ROOT = Path(__file__).resolve().parent
SOURCE = ROOT / "hybrid_next_word_colab.ipynb"
TARGET = ROOT / "artifacts" / "test_2" / "hybrid_next_word_colab.ipynb"
BACKUP = TARGET.with_name("hybrid_next_word_colab.before_eval_fix.ipynb")

fresh = json.loads(SOURCE.read_text(encoding="utf-8"))
current_bytes = TARGET.read_bytes()
current = json.loads(current_bytes.decode("utf-8"))

def source_text(cell: dict) -> str:
    source = cell.get("source", "")
    return "".join(source) if isinstance(source, list) else source

if not BACKUP.exists():
    BACKUP.write_bytes(current_bytes)

drive_lines = [
    line
    for line in source_text(current["cells"][4]).splitlines()
    if line.startswith("DRIVE_PROJECT_DIR = ")
]
if len(drive_lines) != 1:
    raise RuntimeError(f"Expected one DRIVE_PROJECT_DIR assignment, found {drive_lines!r}")

fresh_config = source_text(fresh["cells"][4])
fresh_default_lines = [
    line for line in fresh_config.splitlines() if line.startswith("DRIVE_PROJECT_DIR = ")
]
if len(fresh_default_lines) != 1:
    raise RuntimeError("Generated notebook has an unexpected Drive configuration cell")
fresh["cells"][4]["source"] = fresh_config.replace(fresh_default_lines[0], drive_lines[0])

# Retain Colab-specific file metadata, but intentionally clear stale outputs by
# taking the fresh cells. The completed checkpoint/history remain in Drive.
fresh["metadata"] = {
    key: value
    for key, value in current.get("metadata", fresh["metadata"]).items()
    if key != "widgets"  # stale tqdm widget state accounts for ~100 KB
}
TARGET.write_text(json.dumps(fresh, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")

print("Updated:", TARGET)
print("Backup:", BACKUP)
print("Preserved:", drive_lines[0])
