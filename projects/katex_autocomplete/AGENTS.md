# KaTeX project execution guidance

- Read `docs/data/cloud-execution-plan.md` before planning or implementing dataset
  collection, corpus processing, synthetic generation, or transformer training.
- The user chose local brainstorming, programming, and small fixture tests, with
  corpus-scale compute and storage in the cloud. Google Colab is the execution
  target. Do not assume a local dataset download, local training run, or local GPU.
- Keep notebooks thin and reusable pipeline code in this project. Use configurable
  cloud paths, pinned environments, resumable shards, and persistent checkpoints.
- Colab runtime disk is scratch space; durable data and checkpoints must be saved
  to configured cloud storage. Google Drive is the initial planned default.
- Commit code, notebooks, schemas, small fixtures, manifests, and concise reports;
  keep bulk datasets, caches, and training artifacts out of Git. Never commit keys
  or notebook outputs containing credentials or private data.
- This decision concerns research data and training. The standalone playground,
  eventual on-device inference, and optional personal memory remain separate.

