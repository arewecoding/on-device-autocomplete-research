# Cloud execution plan for data and transformer training

Decision date: 2026-09-06. Status: accepted user direction; implementation pending.

We brainstorm, write code, and review experiments locally. Dataset collection,
generation, corpus processing, large evaluation runs, and transformer training
run in Google Colab. Bulk data and model artifacts live in cloud storage.

This document is the canonical execution policy for the data and model tracks.
It supplements the completed engine and playground plans; their phase numbers
are separate from the Phase 2A–2G data sequence below.

## Local and cloud responsibilities

| Local repository | Colab and persistent cloud storage |
| --- | --- |
| Pipeline code, notebooks, configuration, schemas | Source downloads and raw records |
| Small synthetic fixtures and unit tests | Normalization, validation, deduplication, splitting |
| Plans, citations, source and generation manifests | LLM generation jobs and their outputs |
| Compact experiment summaries and artifact references | Tokenization, model training, full evaluation |
| Playground development and small integration checks | Dataset releases, tokenizer files, checkpoints, logs |

Small local tests are for verifying code. They must not require downloading a
corpus, calling a generation API, or training a model. Cloud execution does not
change the goal of a locally usable autocomplete module.

## Revised phase deliverables

| Phase | Deliverable and execution location |
| --- | --- |
| 2A — Taxonomy | Completed local coverage definitions and seed fixtures. |
| 2B — Contracts | Completed local schemas, provenance rules, and fixtures. |
| 2C — Validation | Develop reusable validators locally with fixture tests. Add a Colab bootstrap/smoke notebook that runs the same validators and verifies persistent output and resume behavior on tiny fixtures. |
| 2D — Ingestion | Develop source adapters locally; download and process sources in Colab into resumable cloud shards. Produce the first real pilot corpus. |
| 2E — Synthetic generation | Author task manifests locally; dispatch provider-neutral generation from Colab, saving task results, validation outcomes, costs, and resume state to cloud storage. |
| 2F — Evaluation corpus | Build and freeze the full evaluation corpus in the cloud; retain compact fixtures and versioned reports in Git. |
| 2G — Mixture experiments | Assemble versioned cloud dataset releases and compare coverage and mixtures. Preserve structural-family split boundaries. |
| Later transformer phase | Develop model/training code locally, execute through Colab notebooks, and persist resumable checkpoints and evaluation reports in cloud storage. |

Each implementation phase retains the agreed rhythm: behavior tests first,
implementation, appropriate verification, and a dedicated descriptive commit.
Do not report a Colab acceptance check as passed based only on a local test.

## Storage and notebook contract

Plan to use Google Drive for initial durable storage. Keep the storage root
configurable so another cloud store can be substituted later. Colab runtime
disk is temporary scratch space, not the authoritative copy of any artifact.

Suggested layout beneath a configured `CLOUD_ROOT`:

```text
katex-autocomplete/
  sources/                 # Raw source shards and provenance
  processed/               # Normalized, rejected, and validated shards
  datasets/<version>/      # Frozen splits, manifests, checksums, reports
  generation/<run-id>/      # Task state, responses, usage, accepted records
  training/<run-id>/        # Configuration, tokenizer, checkpoints, metrics
```

Notebooks should configure and invoke reusable code rather than contain a
second pipeline implementation. Bootstrap from an explicit Git commit and
pinned dependencies, including the KaTeX profile/runtime and required Node.js
runtime for existing TypeScript validators. Avoid hardcoded Windows paths.

Every long-running job must:

- Process bounded shards and save a manifest identifying completed work.
- Publish completed artifacts before marking their shard complete; ignore
  incomplete writes on resume and verify checksums where appropriate.
- Resume without duplicating accepted records or silently changing dataset
  versions. Record uncertain API requests explicitly; do not blindly repeat
  potentially billable generation after a disconnect.
- Record code revision, configuration, seeds, source provenance, and tool versions.
- Use temporary runtime storage for active I/O and copy completed artifacts to
  durable storage at bounded intervals. A disconnect may lose the current shard,
  but must not invalidate completed work.

Training checkpoints must include model, optimizer, scheduler, mixed-precision
scaler when used, RNG state, and data/sampler progress. Load RNG state in the
device/type expected by the framework; preserve the earlier CPU ByteTensor
restore lesson. Save periodically and retain a bounded set of recent checkpoints
plus the best checkpoint. Document the maximum work that can be lost between saves.

Read API credentials through runtime secret facilities, never checked-in cells
or configuration. Personal notes remain excluded from this dataset track.

## Scale and capacity planning

These are provisional experiment budgets, not measured requirements or quality
guarantees:

- Pilot: 25k–30k accepted formulas to verify the complete pipeline.
- First transformer experiments: 100k, then 300k accepted formulas.
- Potential scratch-training scale: 1–3 million accepted formulas, contingent
  on measured improvements. Pretrained adaptation may need less task data.
- Budget approximately 10 GB of cloud workspace for initial experiments and
  30–50 GB for million-scale work, excluding large source archives or pretrained
  models. Measure actual bytes per record and retention overhead during the pilot.

Track unique formulas, structural families, tokenizer token counts, and total
training tokens separately. Create prefix examples during training rather than
persisting many copies of each formula. Repeated epochs do not add unique data.
Measure Colab throughput before estimating training duration or choosing a
larger model; do not assume a particular GPU or uninterrupted runtime.

## Future acceptance checks

- A fresh Colab runtime can bootstrap an explicit revision and process fixtures.
- Reconnecting to persistent storage resumes completed shards without duplicates.
- A training checkpoint can restore progress and continue a tiny cloud smoke run.
- Dataset/model manifests identify the inputs needed to reproduce an experiment.
- Full datasets and checkpoints are unnecessary for local development or Git clone.

## Decision provenance

This execution split was explicitly requested by the user on 2026-09-06.
Capacity figures are planning estimates from the project discussion and should
be replaced with pilot measurements. No cloud resources or paid jobs are created
by this documentation change.
