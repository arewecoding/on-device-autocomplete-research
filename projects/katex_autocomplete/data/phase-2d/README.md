# Phase 2D — source ingestion fixtures

This folder contains tiny committed fixtures for the source-ingestion stage.
They prove the local adapter and validation contracts without downloading a
real corpus into the repository.

Corpus-scale ingestion belongs in Colab/cloud storage. The manifest shape here
is intentionally compatible with that path: each source has provenance,
licensing, adapter kind, and default taxonomy hints. Later cloud runs can swap
inline fixture `content` for shard loading while keeping the same record flow.

