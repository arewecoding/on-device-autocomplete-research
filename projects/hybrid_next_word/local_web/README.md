# Local LSTM playground

A small localhost-only interface for testing the adapted model. Typed text is
sent only to the Python process on `127.0.0.1`; the app has no external network
calls and stores no prompts.

## Start

From `projects/hybrid_next_word` with the repository virtual environment active:

```powershell
python local_web/app.py
```

This repository's `.venv` is managed by `uv` and does not contain its own
`pip` executable. If dependencies need to be restored, run this from the
project directory instead of using plain `pip`:

```powershell
uv pip install --python "..\..\.venv\Scripts\python.exe" -r local_web\requirements.txt
```

The app opens `http://127.0.0.1:8765` automatically. Press `Ctrl+C` in the
terminal to stop it.

Use **LSTM only** to inspect the neural model by itself. **Hybrid** combines
its candidates with the saved 5-gram model and a cache built temporarily from
the text currently in the editor. Click a completion or press `Tab` to accept
the first one.

## Verify without leaving a server running

```powershell
python local_web/app.py --self-test
```
