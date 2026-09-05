# Phase 2A data planning artifacts

Phase 2A defines the dataset map before we collect or generate a larger corpus.
It deliberately does not contain personal notes and it is not a training set.

Files:

- [coverage-matrix.json](coverage-matrix.json): machine-readable taxonomy,
  coverage buckets, source-mix hypothesis, and quality gates.
- [seed-fixtures.json](seed-fixtures.json): tiny representative formula set used
  to keep future ingestion and generation work anchored.

The next phase should treat these files as inputs to dataset contracts,
provenance tracking, validation filters, and generation task manifests.
