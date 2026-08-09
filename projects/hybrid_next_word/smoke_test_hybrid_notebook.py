"""Execute a tiny CPU version of the generated notebook for integration testing."""

from __future__ import annotations

import json
import sys
import tempfile
from pathlib import Path


ROOT = Path(__file__).resolve().parent
if hasattr(sys.stdout, "reconfigure"):
    sys.stdout.reconfigure(encoding="utf-8")
notebook = json.loads((ROOT / "hybrid_next_word_colab.ipynb").read_text(encoding="utf-8"))

replacements = {
    'vocab_size: int = 12_000': 'vocab_size: int = 512',
    'embedding_dim: int = 256': 'embedding_dim: int = 32',
    'hidden_dim: int = 512': 'hidden_dim: int = 64',
    'num_layers: int = 2': 'num_layers: int = 1',
    'sequence_length: int = 128': 'sequence_length: int = 16',
    'batch_size: int = 64': 'batch_size: int = 4',
    'epochs_small: int = 3': 'epochs_small: int = 1',
    'checkpoint_every_steps: int = 500': 'checkpoint_every_steps: int = 1',
    'num_workers: int = 2 if IN_COLAB else 0': 'num_workers: int = 0',
    'smoke_test: bool = False': 'smoke_test: bool = True',
    'smoke_train_documents: int = 12': 'smoke_train_documents: int = 4',
    'smoke_validation_documents: int = 4': 'smoke_validation_documents: int = 2',
    'smoke_max_steps: int = 25': 'smoke_max_steps: int = 2',
    'ngram_max_base_words: int = 250_000': 'ngram_max_base_words: int = 1_000',
    'tokenizer_source = DATA_DIR / "flat" / "corpus_pretrain.txt"':
        'tokenizer_source = DATA_DIR / "flat" / "validation_local.txt"',
    'count=20 if CFG.smoke_test else 100': 'count=3 if CFG.smoke_test else 100',
}

with tempfile.TemporaryDirectory(prefix="hybrid_notebook_smoke_") as temporary:
    temporary_path = Path(temporary)
    namespace = globals()
    namespace["display"] = lambda value: print(value)
    for cell_index, cell in enumerate(notebook["cells"]):
        if cell["cell_type"] != "code" or "%pip" in cell["source"]:
            continue
        source = cell["source"]
        for old, new in replacements.items():
            source = source.replace(old, new)
        source = source.replace(
            'DRIVE_PROJECT_DIR = Path("/content/drive/MyDrive/next_word_predictor") if IN_COLAB else Path.cwd()',
            f'DRIVE_PROJECT_DIR = Path(r"{temporary_path}")',
        )
        source = source.replace(
            'DATA_DIR = PROJECT_DIR / "data" / "next_word_v1" / "generated"',
            f'DATA_DIR = Path(r"{ROOT / "data" / "next_word_v1" / "generated"}")',
        )
        print(f"\n--- executing code cell {cell_index} ---")
        exec(compile(source, f"notebook_cell_{cell_index}", "exec"), namespace)

    latest = temporary_path / "artifacts" / "hybrid_lstm_v1" / "checkpoints" / "small_smoke" / "latest.pt"
    assert latest.exists(), latest
    checkpoint = torch.load(latest, map_location="cpu", weights_only=False)
    required_keys = {
        "model", "optimizer", "scheduler", "scaler", "epoch", "next_batch",
        "global_step", "best_score", "history", "rng_state", "architecture", "training",
    }
    assert required_keys.issubset(checkpoint), required_keys - set(checkpoint)
    assert (temporary_path / "artifacts" / "hybrid_lstm_v1" / "ngram" / "backoff_5gram.pkl.gz").exists()
    assert (temporary_path / "artifacts" / "hybrid_lstm_v1" / "validation_predictions_small.csv").exists()
    print("\nSMOKE_TEST_OK", latest)
