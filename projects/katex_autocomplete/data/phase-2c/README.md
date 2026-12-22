# Phase 2C validation fixtures

Phase 2C turns the Phase 2B dataset contracts into executable validation code.
The files here are intentionally tiny: they prove the local validator behavior
without downloading a corpus, calling an LLM, or running cloud-scale jobs.

## Included fixture bundle

- `validation-fixtures.json` contains a valid accepted formula and a KaTeX-valid
  formula that uses a user-defined macro (`\RR`). Since the profile now covers
  every built-in KaTeX command, user macros are the remaining gap between
  renderer support and profile support, and this keeps the smoke path honest
  about it.

## Local boundary

Corpus-scale validation, sharding, persistent outputs, and resume manifests will
run in Colab/cloud storage. This local folder only carries fixtures small enough
to commit and use in unit/smoke tests.
