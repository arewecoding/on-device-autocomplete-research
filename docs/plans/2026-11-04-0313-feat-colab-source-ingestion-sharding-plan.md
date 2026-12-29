---
title: "Colab Source Ingestion and Cloud Sharding - Plan"
type: feat
date: 2026-11-04
artifact_contract: ce-unified-plan/v1
product_contract_source: ce-brainstorm
execution: code
---

# Colab Source Ingestion and Cloud Sharding - Plan

## Goal Capsule

- **Objective:** The KaTeX autocomplete project has an unattended, crash-resilient cloud ingestion pipeline capable of harvesting, validating, and sharding a 25k–30k formula pilot corpus into persistent Google Drive storage without data duplication or split leakage.
- **Means:** A hybrid Python-Node execution runner in Google Colab that downloads MathStackExchange and ArXiv archive subsets, extracts raw LaTeX formulas in bounded local shards, validates them against our compiled TypeScript engine, and publishes verified JSONL shards with atomic manifests to Google Drive (KD1, KD2, KD3).
- **Product Authority:** Covers the Phase 2D data execution deliverable. Downstream Phase 2E synthetic LLM generation and model tokenization/training are explicitly excluded from this plan's active scope.
- **Stop Conditions:** 25,000–30,000 KaTeX-validated formulas published to Google Drive, archive inputs exhausted, or unrecoverable Google Drive quota error encountered.
- **Execution Profile:** `code`

---

## Product Contract

### Summary
Establishes the Google Colab execution runner and cloud storage architecture for Phase 2D source ingestion. Python in Colab streams and decompresses large public math archives (MathStackExchange Posts.xml and ArXiv LaTeX papers) onto Colab's local temporary disk, buffers them into raw JSONL shards (1,000–2,500 formulas), and invokes the compiled `@arewecoding/katex-completion-core` validation CLI to produce normalized, deduplicated, and validated records. Deterministic structural hash splitting guarantees zero split leakage across shards without distributed coordination. Shards are published atomically to Google Drive alongside row manifests for instant disconnect recovery.

### Problem Frame
The local repository contains mature, hardened validation pipelines, structural family analyzers, and PII filters, but extracting tens of thousands of real-world formulas from multi-gigabyte XML and tar archives cannot run on local development machines without exhausting local disk and memory. Google Colab provides the necessary compute and high-bandwidth network connectivity, but introduces ephemeral runtime storage and unexpected session disconnects. Without a structured sharding, manifest-based checkpointing, and deterministic split assignment strategy, long-running ingestion jobs risk duplicated records, corrupted shards, and split leakage between training and evaluation partitions.

### Requirements

- R1. The Colab ingestion runner must download public MathStackExchange archive dumps and selected ArXiv math subsets directly to Colab local runtime disk (`/content/tmp`), streaming and extracting raw formulas using the markdown-latex extraction adapter without loading entire archives into RAM.
- R2. Raw extracted formulas must be partitioned into bounded local shards of 1,000 to 2,500 records before validation.
- R3. The runner must invoke the compiled TypeScript dataset validation CLI from `katex-completion-core` in Node.js on each raw shard, executing KaTeX syntax validation, profile support verification, PII detection, and structural fingerprinting.
- R4. Split assignment must be computed deterministically from `hash(structuralFamilyId) % 100` into an 80% train, 10% validation, and 10% test split, ensuring that all variants of a structural family are quarantined to the same split across independent shards without cross-shard communication.
- R5. Each completed shard must be written to persistent Google Drive storage (`/content/drive/MyDrive/katex-autocomplete/processed/`) as a pair of files: the data shard (`shard-XXXXX.jsonl`) and an atomic manifest (`shard-XXXXX.manifest.json`) containing record count, accepted/rejected breakdown, and SHA-256 checksums.
- R6. On startup or session reconnection, the runner must inspect existing completed manifests in Google Drive and resume ingestion from the next unprocessed archive segment without duplicating previously accepted formulas.
- R7. The pipeline must generate an aggregate dataset summary report when the target 25k–30k accepted formula pilot threshold is reached, detailing total yield, rejection categorization, domain distribution, and structural family counts.

### Key Flows

- F1. Unattended Shard Ingestion and Checkpointing
  - **Trigger:** Colab runner notebook executes ingestion cell.
  - **Actors:** Colab Python runner, Node.js validation CLI, Google Drive filesystem.
  - **Steps:**
    1. Python script reads source archive stream from local disk or URL.
    2. Python extracts formulas matching `$...$` and `$$...$$` blocks into a temporary raw JSONL shard under `/content/tmp/`.
    3. Once 1,000–2,500 raw records accumulate, the Python runner invokes `node projects/katex_autocomplete/scripts/validate-shard.mjs` on the shard.
    4. The Node.js validator derives structural fingerprints, evaluates KaTeX validity, flags PII, computes deterministic hash split, and writes validated records.
    5. Python runner computes SHA-256 checksum and generates the shard manifest.
    6. Both the JSONL shard and manifest are copied to Google Drive durable storage.
    7. Temporary raw and processed files on Colab local disk are purged.
  - **Outcome:** A persistent, verified shard is published to Google Drive with exact accounting.

- F2. Disconnect Recovery and Resumption
  - **Trigger:** Colab session restarts or reconnects after a timeout.
  - **Actors:** Colab Python runner, Google Drive.
  - **Steps:**
    1. Runner mounts Google Drive and scans `/content/drive/MyDrive/katex-autocomplete/processed/*.manifest.json`.
    2. Runner parses completed shard IDs and highest processed archive byte/post offsets.
    3. Runner resumes archive decompression starting from the uncommitted offset.
  - **Outcome:** Zero duplicate records written, zero lost work beyond the single interrupted local shard.

### Key Decisions

- KD1. **Hybrid Python-Node Ingestion Architecture (session-settled: user-directed — chosen over pure Node.js or pre-bundled single artifact).** Python handles archive downloading, streaming XML parsing, and Google Drive file synchronization, while the compiled Node.js CLI in `katex-completion-core` executes the authoritative TypeScript validation rules. This reuses our validated parsing logic without reimplementing KaTeX validation in Python. Governs R1, R3.
- KD2. **Bounded Local Staging and Atomic Drive Publishing (session-settled: user-directed — chosen over direct streaming to Drive or monolithic files).** Shards are limited to 1,000–2,500 records and staged exclusively on `/content/tmp`. Completed shards are copied to Google Drive only after validation passes, accompanied by an atomic `.manifest.json`. This avoids Google Drive API rate-limiting on small I/O operations and guarantees crash resilience. Governs R2, R5, R6.
- KD3. **Deterministic Structural Hash Splitting (session-settled: user-directed — chosen over two-pass map-reduce or shared state files).** Split assignment is computed via `hash(structuralFamilyId) % 100` into `train` (<80), `validation` (80–89), and `test` (90–99). Because the hash function is pure and deterministic, split leakage is mathematically impossible across independent workers and shards without needing cross-shard coordination or shared lock files. Governs R4.
- KD4. **Google Drive as Canonical Pilot Store (session-settled: user-approved — chosen over ad-hoc Drive paths).** Google Drive under `/content/drive/MyDrive/katex-autocomplete/` serves as the authoritative cloud store for Phase 2D pilot shards, matching the storage layout defined in `projects/katex_autocomplete/docs/data/cloud-execution-plan.md`. Governs R5, R7.

### Success Criteria

- 25,000 to 30,000 KaTeX-renderable mathematical formulas ingested and validated into Google Drive.
- Exactly zero split leakage between `train`, `validation`, and `test` splits across all generated shards.
- 100% of accepted records pass strict KaTeX rendering validation and language profile support checks.
- Disconnect resilience verified: terminating Colab mid-run and restarting resumes cleanly without producing duplicate record IDs or corrupted JSONL files.
- Aggregate pilot manifest records accurate source provenance, licensing, rejection breakdown, and family cap statistics.

### Scope Boundaries

#### In Scope
- Development of a Colab execution runner notebook (`projects/katex_autocomplete/notebooks/phase-2d-ingestion.ipynb`) and supporting Python extraction scripts.
- Creation of a dedicated batch validation CLI entry point in `projects/katex_autocomplete/scripts/validate-shard.mjs` accepting shard input/output paths.
- Archive streaming adapters for MathStackExchange (Posts.xml archive) and ArXiv LaTeX subset dumps.
- Deterministic structural hash splitting and atomic manifest generation.
- Publishing verified JSONL shards to Google Drive storage.

#### Out of Scope
- Scraping live interactive websites or behind-login portals.
- Phase 2E synthetic LLM formula generation (deferred to next phase).
- Tokenizer training and neural model weight optimization (deferred to transformer phase).
- Web playground modifications or local IDE extensions.

### Sources & Research
- Repo origin: `projects/katex_autocomplete/docs/data/cloud-execution-plan.md` (Phase 2D pilot corpus requirements and storage contract).
- Ingestion contracts: `projects/katex_autocomplete/docs/data/phase-2b-dataset-contracts.md`.
- Local validation implementation: `projects/katex_autocomplete/packages/katex-completion-core/src/dataset-validation.ts`.
- Ingestion pipeline implementation: `projects/katex_autocomplete/packages/katex-completion-core/src/dataset-ingestion.ts`.

---

## Planning Contract

### Key Technical Decisions

- KTD1. Hybrid Python-Node CLI Bridge (session-settled: user-directed — chosen over pure Node.js or pre-bundled single artifact: Python handles archive streaming decompression and Drive I/O, while Node CLI executes the authoritative KaTeX validation engine). Governs R1, R3.
  - Python scripts running in Colab handle the HTTP downloading, streaming decompression (`xml.etree.ElementTree.iterparse` and `tarfile` streaming), regex extraction of LaTeX math segments, and Google Drive I/O synchronization.
  - Node.js CLI script (`projects/katex_autocomplete/scripts/validate-shard.mjs`) is invoked as a subprocess on each staged raw shard (`shard-XXXXX.raw.jsonl`), reusing the exact TypeScript KaTeX validation engine and profile checks from `@arewecoding/katex-completion-core`.

- KTD2. Bounded Local Shard Staging with Atomic Drive Manifest Publishing (session-settled: user-directed — chosen over direct Drive streaming: stages 1,000–2,500 records on `/content/tmp` and publishes to Drive only with atomic `.manifest.json` and SHA-256 verification). Governs R2, R5, R6.
  - Direct writes of thousands of tiny individual records to Google Drive trigger FUSE latency bottlenecks and API rate limits.
  - Staging buffers records on Colab local SSD (`/content/tmp/raw_shards/` and `/content/tmp/processed_shards/`).
  - Publishing writes the full validated `.jsonl` file to Google Drive first, followed by the atomic `.manifest.json` containing SHA-256 checksum, record count, and accepted/rejected metrics.
  - A shard is considered complete by downstream readers if and only if its `.manifest.json` is present and matches the file's SHA-256 hash.

- KTD3. Pure Deterministic Structural Hash Splitting (session-settled: user-directed — chosen over two-pass coordination or shared locks: maps `hash(structuralFamilyId) % 100` to train (<80), validation (80-89), and test (90-99) with zero cross-shard communication). Governs R4.
  - Split assignment is computed using a pure deterministic cryptographic hash: `parseInt(sha256(familyId).slice(0, 8), 16) % 100`.
  - Buckets: 0–79 = `train` (80%), 80–89 = `validation` (10%), 90–99 = `test` (10%).
  - Because `structuralFamilyId` is derived solely from the formula's normalized skeleton and command structure, every occurrence and variation of a structural family across any shard is mathematically quarantined to the same split partition without needing central state.

- KTD4. Canonical Drive Storage Layout and Manifest Schema (session-settled: user-approved — chosen over ad-hoc Drive paths: adheres to `cloud-execution-plan.md` directory layout with per-shard and aggregate JSON manifests). Governs R5, R7.
  - Cloud storage root is configurable (defaults to `/content/drive/MyDrive/katex-autocomplete/`).
  - Shards reside in `processed/shard-XXXXX.jsonl` with companion `processed/shard-XXXXX.manifest.json`.
  - When the 25k–30k pilot target is reached, `scripts/verify-cloud-shards.mjs` generates the aggregate frozen manifest under `datasets/pilot-v1/manifest.json`.

### High-Level Technical Design

```mermaid
flowchart TD
    subgraph ColabLocalDisk["Google Colab Local Runtime (/content/tmp)"]
        Archive["Archive Stream (Posts.xml / arXiv tar)"] -->|"Streaming Extract (iterparse)"| PyExtractor["Python Stream Extractor"]
        PyExtractor -->|"Bounded Buffer (1,000-2,500 records)"| RawShard["shard-XXXXX.raw.jsonl"]
        RawShard -->|"Subprocess Call"| NodeCLI["scripts/validate-shard.mjs (Node 22)"]
        NodeCLI -->|"KaTeX Profile & Syntax Validation"| ValidatedShard["shard-XXXXX.jsonl"]
        NodeCLI -->|"Hash Split: hash(familyId) % 100"| SplitAssign["Split Assignment (train/val/test)"]
        SplitAssign --> ValidatedShard
        NodeCLI -->|"Compute Counts & SHA-256"| LocalManifest["shard-XXXXX.manifest.json"]
    end

    subgraph GoogleDrive["Google Drive Persistent Store (/content/drive/MyDrive/katex-autocomplete/)"]
        ValidatedShard -->|"Atomic Copy"| DriveShard["processed/shard-XXXXX.jsonl"]
        LocalManifest -->|"Atomic Copy (Commit Marker)"| DriveManifest["processed/shard-XXXXX.manifest.json"]
        DriveManifest -->|"Audit & Aggregation"| PilotVerifier["scripts/verify-cloud-shards.mjs"]
        PilotVerifier -->|"Frozen Pilot Manifest"| AggregateManifest["datasets/pilot-v1/manifest.json"]
    end
```

#### Shard Manifest Schema (`shard-XXXXX.manifest.json`)
```json
{
  "$schema": "http://json-schema.org/draft-07/schema#",
  "title": "DatasetShardManifest",
  "type": "object",
  "required": [
    "shardId",
    "sourceId",
    "createdAt",
    "sha256",
    "totalRawRecords",
    "acceptedRecords",
    "rejectedRecords",
    "splitCounts",
    "rejectionBreakdown",
    "sourceOffset"
  ],
  "properties": {
    "shardId": { "type": "string" },
    "sourceId": { "type": "string" },
    "createdAt": { "type": "string", "format": "date-time" },
    "sha256": { "type": "string", "pattern": "^[a-f0-9]{64}$" },
    "totalRawRecords": { "type": "integer", "minimum": 0 },
    "acceptedRecords": { "type": "integer", "minimum": 0 },
    "rejectedRecords": { "type": "integer", "minimum": 0 },
    "splitCounts": {
      "type": "object",
      "required": ["train", "validation", "test"],
      "properties": {
        "train": { "type": "integer", "minimum": 0 },
        "validation": { "type": "integer", "minimum": 0 },
        "test": { "type": "integer", "minimum": 0 }
      }
    },
    "rejectionBreakdown": {
      "type": "object",
      "additionalProperties": { "type": "integer" }
    },
    "sourceOffset": {
      "type": "object",
      "required": ["lastProcessedId", "lastProcessedByteOffset"],
      "properties": {
        "lastProcessedId": { "type": ["string", "integer"] },
        "lastProcessedByteOffset": { "type": "integer" }
      }
    }
  }
}
```

### Assumptions

- Google Colab standard free tier runtime provides at least 12GB RAM, 70GB local runtime disk space, and 12 hours maximum session duration.
- The user has mounted Google Drive at `/content/drive/` with at least 2GB free storage space.
- Node.js >= 22.0.0 is installed in the Colab container via NodeSource binary distributions (`curl -fsSL https://deb.nodesource.com/setup_22.x | bash - && apt-get install -y nodejs`).
- Public archives used: MathStackExchange Posts.xml dump (~2GB compressed 7z / ~10GB uncompressed XML) and ArXiv LaTeX subset dumps.

### Implementation Constraints

- All committed repository code, unit tests, and CLI scripts must reside under `projects/katex_autocomplete/`.
- Deterministic structural hash splitting must be purely functional, independent of global state, processing order, or shard index.
- Validation engine execution must operate offline without runtime network access.
- Code and documentation must adhere to repository linting, TypeScript 6 strict compilation, and formatting checks (`npm run format:check`).

### Sequencing & Dependencies

- Phase 1: Core Shard Validator & Split Engine (U1) — establishes the CLI and pure hash split algorithm, tested locally with existing fixtures.
- Phase 2: Python Streaming Extractors (U2) — implements low-memory XML and tar streaming extractors with mock archive tests.
- Phase 3: Colab Notebook & Smoke Check (U3) — packages setup, dependencies, smoke cell, batch loop, and resume logic into an executable notebook.
- Phase 4: Cloud Shard Verifier & Aggregator (U4) — implements the post-ingestion verification tool that checks SHA-256 integrity, proves zero split leakage, and generates the frozen pilot manifest.

---

## Implementation Units

### U1. Repository Shard Validation CLI and Split Engine

- **Goal:** Implement the CLI script `projects/katex_autocomplete/scripts/validate-shard.mjs` and wire deterministic structural hash splitting into `@arewecoding/katex-completion-core`.
- **Requirements:** R3, R4, R5 (cites KTD1, KTD3, KTD4).
- **Files touched:**
  - `projects/katex_autocomplete/packages/katex-completion-core/src/dataset-validation.ts`
  - `projects/katex_autocomplete/packages/katex-completion-core/src/dataset-ingestion.ts`
  - `projects/katex_autocomplete/packages/katex-completion-core/src/dataset-validation.test.ts`
  - `projects/katex_autocomplete/scripts/validate-shard.mjs`
- **Approach:**
  - In `dataset-ingestion.ts` and `dataset-validation.ts`, introduce `assignDeterministicSplit(structuralFamilyId: string): DatasetSplit` computing SHA-256 hex digest, slicing 8 hex characters, parsing as integer, and applying modulo 100 (0–79: `train`, 80–89: `validation`, 90–99: `test`).
  - Update `createRecords` in `dataset-ingestion.ts` to assign `split: assignDeterministicSplit(structuralFamilyId)`.
  - Author `projects/katex_autocomplete/scripts/validate-shard.mjs` with Node CLI options: `--input-shard <path>`, `--output-shard <path>`, `--manifest-output <path>`, `--source-id <id>`, `--last-id <id>`, `--last-offset <bytes>`.
  - Stream raw records line by line from `input-shard` to minimize memory footprint, run `createDatasetValidationPipeline`, write accepted records to `output-shard` in JSONL, calculate SHA-256 hash, and write atomic `.manifest.json`.
- **Test Scenarios:**
  - Unit test: `assignDeterministicSplit` tested against 10,000 synthetic family IDs; verify ~80% train, ~10% val, ~10% test distribution and strict determinism (same family ID always returns identical split).
  - CLI integration test: run `validate-shard.mjs` on a synthetic 100-record JSONL shard; verify output file contains only accepted records, rejected reasons are tabulated in manifest, and manifest SHA-256 matches output file hash.
- **Verification:**
  - `npm --workspace @arewecoding/katex-completion-core test`
  - `node projects/katex_autocomplete/scripts/validate-shard.mjs --help`

### U2. Python Streaming Archive Extractors

- **Goal:** Implement memory-bounded streaming extractors in Python for MathStackExchange (Posts.xml) and ArXiv LaTeX archives.
- **Requirements:** R1, R2, R6 (cites KTD1, KTD2).
- **Files touched:**
  - `projects/katex_autocomplete/scripts/cloud/extract_math_stackexchange.py`
  - `projects/katex_autocomplete/scripts/cloud/extract_arxiv.py`
  - `projects/katex_autocomplete/scripts/cloud/test_extractors.py`
- **Approach:**
  - In `extract_math_stackexchange.py`, use `xml.etree.ElementTree.iterparse` to parse `<row>` elements in `Posts.xml` incrementally, clearing elements from memory after processing.
  - Extract display math (`$$...$$`, `\[...\]`) and inline math (`$...$`, `\(...\)`) from the post body using compiled regexes, skipping posts without math and stripping non-math markdown.
  - Buffer extracted formulas into `/content/tmp/raw_shards/shard-XXXXX.raw.jsonl` until the shard reaches 1,000–2,500 records.
  - Accept `--resume-post-id <id>` to skip already-processed posts on resume without scanning the entire archive.
  - In `extract_arxiv.py`, stream `.tar` or `.tar.gz` archive member files incrementally, extracting math formulas from `.tex` source files.
- **Test Scenarios:**
  - Unit test with mock XML snippet (10 posts): extracts math formulas accurately, handles multiline math blocks, ignores prose, and outputs valid JSONL.
  - Streaming memory test: verify Python memory usage stays under 50MB RSS during a simulated 10,000-post iteration.
  - Resume parameter test: verify `--resume-post-id` resumes iteration from the correct record.
- **Verification:**
  - `python projects/katex_autocomplete/scripts/cloud/test_extractors.py`

### U3. Google Colab Runner Notebook

- **Goal:** Create the runnable end-to-end ingestion notebook `projects/katex_autocomplete/notebooks/phase-2d-ingestion.ipynb`.
- **Requirements:** R1, R2, R3, R5, R6 (cites KTD1, KTD2, KTD4).
- **Files touched:**
  - `projects/katex_autocomplete/notebooks/phase-2d-ingestion.ipynb`
- **Approach:**
  - Notebook structure:
    - **Cell 1: Environment & Runtime Setup:** Mount Google Drive at `/content/drive/`, install Node.js 22 LTS, clone/pull the repository, install dependencies via `npm ci`, and build packages via `npm run build`.
    - **Cell 2: 50-Formula Smoke Check:** Execute a 50-formula sample extraction and validation pipeline end-to-end, publishing a smoke shard to `/content/drive/MyDrive/katex-autocomplete/processed/smoke-00001.jsonl` and verifying the manifest.
    - **Cell 3: Ingestion Orchestrator:** Download archive dump to local `/content/tmp/`, execute `extract_math_stackexchange.py` or `extract_arxiv.py` into bounded raw shards, invoke `node projects/katex_autocomplete/scripts/validate-shard.mjs` on each raw shard, copy verified shards to Google Drive, and delete local temporary shards.
    - **Cell 4: Disconnect Recovery & Progress Monitor:** Scan existing manifests on Drive, report total validated formula count, rejection categories, and resume execution from the latest `lastProcessedId`.
- **Test Scenarios:**
  - Notebook JSON validation: confirm `.ipynb` passes syntax checks and renders all markdown and code cells cleanly.
  - Smoke cell execution in a mock cloud environment: completes without errors, generating valid shard and manifest.
- **Verification:**
  - `python -m json.tool projects/katex_autocomplete/notebooks/phase-2d-ingestion.ipynb > /dev/null`

### U4. Shard Verification and Pilot Manifest Aggregator

- **Goal:** Implement `projects/katex_autocomplete/scripts/verify-cloud-shards.mjs` to audit Drive shards, verify zero split leakage, and compile the final pilot corpus manifest.
- **Requirements:** R4, R5, R7 (cites KTD3, KTD4).
- **Files touched:**
  - `projects/katex_autocomplete/scripts/verify-cloud-shards.mjs`
  - `projects/katex_autocomplete/scripts/verify-cloud-shards.test.ts`
- **Approach:**
  - Author CLI script taking `--shards-dir <path>` and `--output-manifest <path>`.
  - For each `shard-XXXXX.jsonl` and `shard-XXXXX.manifest.json` pair:
    - Recompute SHA-256 of `.jsonl` and verify exact match with `.manifest.json`.
    - Track all `structuralFamilyId` entries grouped by split (`train`, `validation`, `test`).
  - Assert that `train ∩ validation = ∅`, `train ∩ test = ∅`, and `validation ∩ test = ∅` (zero split leakage). If any overlap is found, abort with an exit code 1 error identifying the leaked family IDs.
  - Aggregate statistics: total formulas, total structural families, yield percentage, rejection reasons breakdown, and split percentages.
  - Write aggregate summary report and `datasets/pilot-v1/manifest.json`.
- **Test Scenarios:**
  - Valid shards audit: verifies clean set of 3 shards, calculates correct cumulative counts, passes zero-leakage check.
  - Corrupted shard test: detects modified record or mismatched SHA-256 and raises fatal integrity error.
  - Leaked family test: injects identical family ID into train and test splits, verifies verifier flags the split leakage and exits with code 1.
- **Verification:**
  - `npm --workspace @arewecoding/katex-completion-core test`
  - `node projects/katex_autocomplete/scripts/verify-cloud-shards.mjs --help`

---

## Verification Contract

### Automated Verification Commands

| Command | Working Directory | Target | Quality Gate |
|---|---|---|---|
| `npm run typecheck` | `projects/katex_autocomplete` | TypeScript workspace | Zero compilation or type errors |
| `npm test` | `projects/katex_autocomplete` | Core & CLI Vitest suite | All test suites pass (100% pass rate) |
| `npm run format:check` | `projects/katex_autocomplete` | Codebase formatting | Zero formatting or whitespace defects |
| `npm run lint` | `projects/katex_autocomplete` | Workspace lint | Zero ESLint / import rule violations |
| `python projects/katex_autocomplete/scripts/cloud/test_extractors.py` | Repository root | Python extraction tests | All unit and stream parsing tests pass |
| `node projects/katex_autocomplete/scripts/verify-cloud-shards.mjs --shards-dir <test-dir>` | Repository root | Shard audit & zero-leakage | SHA-256 integrity check and zero split leakage |

### Cloud Smoke Gate (Colab Runtime)

- Execute Cell 2 of `notebooks/phase-2d-ingestion.ipynb`:
  - 50 raw formulas extracted and validated.
  - `smoke-00001.jsonl` and `smoke-00001.manifest.json` published to Google Drive.
  - Manifest SHA-256 verified against published file.
  - Zero unhandled exceptions.

---

## Definition of Done

### Global Criteria
- [ ] All code and scripts strictly reside within `projects/katex_autocomplete/`.
- [ ] TypeScript typecheck, tests, and formatting checks pass with zero warnings or errors.
- [ ] Zero split leakage between `train`, `validation`, and `test` partitions mathematically guaranteed and empirically verified by `verify-cloud-shards.mjs`.
- [ ] Crash recovery verified: interrupted runs resume from `lastProcessedId` without duplicate records.
- [ ] Temporary local files purged after each shard publication to prevent disk exhaustion.
- [ ] Zero dead-end scripts, scratch files, or unreferenced dependencies left in the tree.

### Unit Completion Criteria
- [ ] **U1:** `scripts/validate-shard.mjs` runs line-by-line validation, applies deterministic hash splitting, and produces `.manifest.json`.
- [ ] **U2:** `extract_math_stackexchange.py` and `extract_arxiv.py` stream large archives in under 50MB RAM and buffer bounded shards.
- [ ] **U3:** `notebooks/phase-2d-ingestion.ipynb` runs environment setup, 50-formula smoke cell, and unattended batch extraction with resume logic.
- [ ] **U4:** `scripts/verify-cloud-shards.mjs` verifies SHA-256 checksums, asserts zero split leakage, and generates `datasets/pilot-v1/manifest.json`.
