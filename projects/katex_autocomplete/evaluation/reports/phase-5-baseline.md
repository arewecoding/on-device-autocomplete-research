# Phase 5 Baseline Report

Status: checked-in local baseline for the standalone KaTeX completion engine

## Completion metrics

| Metric | Value |
|---|---:|
| sample size | 5 |
| coverage | 0.8 |
| abstention rate | 0.2 |
| valid rate | 1 |
| MRR | 0.8 |
| recall@1 | 0.8 |
| recall@3 | 0.8 |
| recall@5 | 0.8 |
| average keystrokes saved | 3 |

## Retrieval metrics

| Metric | Value |
|---|---:|
| sample size | 2 |
| MRR | 1 |
| recall@1 | 1 |
| recall@3 | 1 |
| recall@5 | 1 |

## Fixture inventory

- completion fixtures: 5
- retrieval records: 3
- retrieval queries: 2

## Notes

- This baseline is deterministic and generated from checked-in fixtures.
- It measures the current non-neural engine only.
- The numbers are useful as regression guards, not as a claim of production readiness.
