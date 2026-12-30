# Evaluation report: set `seed`

**These numbers are in-sample.** The seed formulas were written here, and many of them
(`rust/fixtures/nested.txt`) are part of the corpus the engine was built against. They
show that the harness works, not how good the engine is on unseen formulas.

Written by `npm run evalset:report`; do not edit. Point estimates only; intervals come
from `katex-eval compare`.

- Producer: `engine`; KaTeX 0.19.1
- Formulas: 225; cases: 549
- Split units: 225; the largest holds 1 formulas
- Candidates validated: 1324; invalid: 0; unclosable: 0
- Cases with no prediction: 0; malformed: 0

## Typing simulation (`test` formulas)

`ksr` 0.2655: 5057 keys for 6885 characters of 128 formulas. The simulation sends the gold
prefix only, which approximates an editor that keeps inserted closers after the cursor.

Prefixes with no prediction: 0; malformed rows: 0; `--extra` candidates out of range: 0.

## Split: all

| Cases | n | hit@1 | hit@5 | mrr@5 | structure@1 | useful@1 | offered | wrongOnly | preselectWrong | falseClose@1 | closerRecall@close |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| all | 549 | 0.2149 | 0.3005 | 0.2497 | 0.2131 | 0.2077 | 0.5628 | 0.2623 | 0.2131 | 0 | 0.84 |

### Class (all)

| Class | n | hit@1 | hit@5 | mrr@5 | structure@1 | useful@1 | offered | wrongOnly | preselectWrong | falseClose@1 | closerRecall@close |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| CHAR | 60 | 0.0167 | 0.0167 | 0.0167 | 0.0167 | 0.0167 | 0.0667 | 0.05 | 0.0333 | - | - |
| CLOSE | 75 | 0 | 0 | 0 | 0 | 0 | 0.04 | 0.04 | 0 | - | 0.84 |
| CMD | 60 | 0.0167 | 0.0167 | 0.0167 | 0.0167 | 0.0167 | 0.0667 | 0.05 | 0.0333 | - | - |
| DELIM | 23 | 0.3913 | 0.5652 | 0.471 | 0.3913 | 0.3043 | 0.8696 | 0.3043 | 0.2609 | - | - |
| END | 23 | 0.913 | 0.913 | 0.913 | 0.913 | 0.913 | 0.913 | 0 | 0 | - | - |
| ENV0 | 13 | 0 | 0 | 0 | 0 | 0 | 1 | 1 | 0 | - | - |
| ENV1 | 13 | 0.3846 | 0.6923 | 0.4936 | 0.3846 | 0.3846 | 1 | 0.3077 | 0.6154 | - | - |
| ENV2 | 12 | 0.5 | 0.75 | 0.6111 | 0.5 | 0.5 | 0.9167 | 0.1667 | 0.4167 | - | - |
| NOCLOSE | 45 | 0.0222 | 0.0222 | 0.0222 | 0.0222 | 0.0222 | 0.0444 | 0.0222 | 0 | 0 | - |
| P0 | 30 | 0.1667 | 0.2 | 0.1833 | 0.1667 | 0.1667 | 0.9667 | 0.7667 | 0 | - | - |
| P1 | 60 | 0.1833 | 0.4 | 0.2667 | 0.1833 | 0.1833 | 0.95 | 0.55 | 0.7667 | - | - |
| P2 | 60 | 0.3833 | 0.5833 | 0.4736 | 0.3667 | 0.35 | 0.9667 | 0.3833 | 0.5 | - | - |
| P3 | 45 | 0.4889 | 0.7111 | 0.5689 | 0.4889 | 0.4889 | 0.9778 | 0.2667 | 0.4 | - | - |
| SCRIPT | 30 | 0.4333 | 0.4333 | 0.4333 | 0.4333 | 0.4333 | 1 | 0.5667 | 0 | - | - |

### Group (all)

| Group | n | hit@1 | hit@5 | mrr@5 | structure@1 | useful@1 | offered | wrongOnly | preselectWrong | falseClose@1 | closerRecall@close |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| CHAR | 60 | 0.0167 | 0.0167 | 0.0167 | 0.0167 | 0.0167 | 0.0667 | 0.05 | 0.0333 | - | - |
| CLOSE | 75 | 0 | 0 | 0 | 0 | 0 | 0.04 | 0.04 | 0 | - | 0.84 |
| CMD | 60 | 0.0167 | 0.0167 | 0.0167 | 0.0167 | 0.0167 | 0.0667 | 0.05 | 0.0333 | - | - |
| NOCLOSE | 45 | 0.0222 | 0.0222 | 0.0222 | 0.0222 | 0.0222 | 0.0444 | 0.0222 | 0 | 0 | - |
| PFX | 195 | 0.3128 | 0.4974 | 0.3873 | 0.3077 | 0.3026 | 0.9641 | 0.4667 | 0.4821 | - | - |
| STRUCT | 114 | 0.4737 | 0.5702 | 0.5139 | 0.4737 | 0.4561 | 0.9474 | 0.3772 | 0.1667 | - | - |

### Stratum (all)

| Stratum | n | hit@1 | hit@5 | mrr@5 | structure@1 | useful@1 | offered | wrongOnly | preselectWrong | falseClose@1 | closerRecall@close |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| invented | 549 | 0.2149 | 0.3005 | 0.2497 | 0.2131 | 0.2077 | 0.5628 | 0.2623 | 0.2131 | 0 | 0.84 |

### Trigger (all)

| Trigger | n | hit@1 | hit@5 | mrr@5 | structure@1 | useful@1 | offered | wrongOnly | preselectWrong | falseClose@1 | closerRecall@close |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| automatic | 549 | 0.2149 | 0.3005 | 0.2497 | 0.2131 | 0.2077 | 0.5628 | 0.2623 | 0.2131 | 0 | 0.84 |

### Depth (all)

| Depth | n | hit@1 | hit@5 | mrr@5 | structure@1 | useful@1 | offered | wrongOnly | preselectWrong | falseClose@1 | closerRecall@close |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | 195 | 0.1487 | 0.2718 | 0.1986 | 0.1487 | 0.1487 | 0.7692 | 0.4974 | 0.4103 | - | - |
| 1 | 272 | 0.2647 | 0.3456 | 0.2973 | 0.261 | 0.2537 | 0.4853 | 0.1397 | 0.1287 | 0 | 0.7959 |
| 2 | 66 | 0.1667 | 0.1818 | 0.1742 | 0.1667 | 0.1667 | 0.303 | 0.1212 | 0.0152 | 0 | 0.913 |
| 3 | 6 | 0.3333 | 0.3333 | 0.3333 | 0.3333 | 0.3333 | 0.3333 | 0 | 0 | 0 | 1 |
| 4 | 7 | 0.5714 | 0.5714 | 0.5714 | 0.5714 | 0.4286 | 0.7143 | 0.1429 | 0.1429 | 0 | - |
| 5 | 3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | - | 1 |

### In a script (all)

| In a script | n | hit@1 | hit@5 | mrr@5 | structure@1 | useful@1 | offered | wrongOnly | preselectWrong | falseClose@1 | closerRecall@close |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| false | 485 | 0.2082 | 0.3031 | 0.2472 | 0.2062 | 0.2 | 0.5546 | 0.2515 | 0.2392 | 0 | 0.8438 |
| true | 64 | 0.2656 | 0.2813 | 0.2688 | 0.2656 | 0.2656 | 0.625 | 0.3438 | 0.0156 | 0 | 0.8182 |

## Split: dev

| Cases | n | hit@1 | hit@5 | mrr@5 | structure@1 | useful@1 | offered | wrongOnly | preselectWrong | falseClose@1 | closerRecall@close |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| all | 245 | 0.2041 | 0.3143 | 0.2482 | 0.2041 | 0.2 | 0.5878 | 0.2735 | 0.2408 | 0 | 0.8462 |

### Class (dev)

| Class | n | hit@1 | hit@5 | mrr@5 | structure@1 | useful@1 | offered | wrongOnly | preselectWrong | falseClose@1 | closerRecall@close |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| CHAR | 30 | 0.0333 | 0.0333 | 0.0333 | 0.0333 | 0.0333 | 0.0333 | 0 | 0 | - | - |
| CLOSE | 26 | 0 | 0 | 0 | 0 | 0 | 0.1154 | 0.1154 | 0 | - | 0.8462 |
| CMD | 30 | 0 | 0 | 0 | 0 | 0 | 0.0333 | 0.0333 | 0.0333 | - | - |
| DELIM | 10 | 0.3 | 0.5 | 0.3833 | 0.3 | 0.2 | 0.9 | 0.4 | 0.4 | - | - |
| END | 7 | 1 | 1 | 1 | 1 | 1 | 1 | 0 | 0 | - | - |
| ENV0 | 6 | 0 | 0 | 0 | 0 | 0 | 1 | 1 | 0 | - | - |
| ENV1 | 5 | 0.2 | 1 | 0.4833 | 0.2 | 0.2 | 1 | 0 | 0.8 | - | - |
| ENV2 | 5 | 0.4 | 1 | 0.6667 | 0.4 | 0.4 | 1 | 0 | 0.6 | - | - |
| NOCLOSE | 19 | 0 | 0 | 0 | 0 | 0 | 0.0526 | 0.0526 | 0 | 0 | - |
| P0 | 11 | 0.1818 | 0.1818 | 0.1818 | 0.1818 | 0.1818 | 1 | 0.8182 | 0 | - | - |
| P1 | 32 | 0.2188 | 0.4688 | 0.3203 | 0.2188 | 0.2188 | 0.9688 | 0.5 | 0.75 | - | - |
| P2 | 26 | 0.3462 | 0.5769 | 0.4551 | 0.3462 | 0.3462 | 1 | 0.4231 | 0.5769 | - | - |
| P3 | 21 | 0.5714 | 0.7619 | 0.6262 | 0.5714 | 0.5714 | 1 | 0.2381 | 0.381 | - | - |
| SCRIPT | 17 | 0.3529 | 0.3529 | 0.3529 | 0.3529 | 0.3529 | 1 | 0.6471 | 0 | - | - |

### Group (dev)

| Group | n | hit@1 | hit@5 | mrr@5 | structure@1 | useful@1 | offered | wrongOnly | preselectWrong | falseClose@1 | closerRecall@close |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| CHAR | 30 | 0.0333 | 0.0333 | 0.0333 | 0.0333 | 0.0333 | 0.0333 | 0 | 0 | - | - |
| CLOSE | 26 | 0 | 0 | 0 | 0 | 0 | 0.1154 | 0.1154 | 0 | - | 0.8462 |
| CMD | 30 | 0 | 0 | 0 | 0 | 0 | 0.0333 | 0.0333 | 0.0333 | - | - |
| NOCLOSE | 19 | 0 | 0 | 0 | 0 | 0 | 0.0526 | 0.0526 | 0 | 0 | - |
| PFX | 90 | 0.3333 | 0.5333 | 0.4137 | 0.3333 | 0.3333 | 0.9889 | 0.4556 | 0.5222 | - | - |
| STRUCT | 50 | 0.38 | 0.56 | 0.4517 | 0.38 | 0.36 | 0.98 | 0.42 | 0.22 | - | - |

### Stratum (dev)

| Stratum | n | hit@1 | hit@5 | mrr@5 | structure@1 | useful@1 | offered | wrongOnly | preselectWrong | falseClose@1 | closerRecall@close |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| invented | 245 | 0.2041 | 0.3143 | 0.2482 | 0.2041 | 0.2 | 0.5878 | 0.2735 | 0.2408 | 0 | 0.8462 |

### Trigger (dev)

| Trigger | n | hit@1 | hit@5 | mrr@5 | structure@1 | useful@1 | offered | wrongOnly | preselectWrong | falseClose@1 | closerRecall@close |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| automatic | 245 | 0.2041 | 0.3143 | 0.2482 | 0.2041 | 0.2 | 0.5878 | 0.2735 | 0.2408 | 0 | 0.8462 |

### Depth (dev)

| Depth | n | hit@1 | hit@5 | mrr@5 | structure@1 | useful@1 | offered | wrongOnly | preselectWrong | falseClose@1 | closerRecall@close |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | 100 | 0.15 | 0.31 | 0.2115 | 0.15 | 0.15 | 0.74 | 0.43 | 0.38 | - | - |
| 1 | 115 | 0.2435 | 0.3391 | 0.2841 | 0.2435 | 0.2348 | 0.4957 | 0.1565 | 0.1652 | 0 | 0.8421 |
| 2 | 24 | 0.2083 | 0.2083 | 0.2083 | 0.2083 | 0.2083 | 0.4167 | 0.2083 | 0.0417 | 0 | 0.8571 |
| 3 | 2 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | - |
| 4 | 4 | 0.5 | 0.5 | 0.5 | 0.5 | 0.5 | 0.75 | 0.25 | 0.25 | - | - |

### In a script (dev)

| In a script | n | hit@1 | hit@5 | mrr@5 | structure@1 | useful@1 | offered | wrongOnly | preselectWrong | falseClose@1 | closerRecall@close |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| false | 209 | 0.201 | 0.3301 | 0.2527 | 0.201 | 0.1962 | 0.5837 | 0.2536 | 0.2823 | 0 | 0.8889 |
| true | 36 | 0.2222 | 0.2222 | 0.2222 | 0.2222 | 0.2222 | 0.6111 | 0.3889 | 0 | 0 | 0.75 |

## Split: test

| Cases | n | hit@1 | hit@5 | mrr@5 | structure@1 | useful@1 | offered | wrongOnly | preselectWrong | falseClose@1 | closerRecall@close |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| all | 304 | 0.2237 | 0.2895 | 0.2509 | 0.2204 | 0.2138 | 0.5428 | 0.2533 | 0.1908 | 0 | 0.8367 |

### Class (test)

| Class | n | hit@1 | hit@5 | mrr@5 | structure@1 | useful@1 | offered | wrongOnly | preselectWrong | falseClose@1 | closerRecall@close |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| CHAR | 30 | 0 | 0 | 0 | 0 | 0 | 0.1 | 0.1 | 0.0667 | - | - |
| CLOSE | 49 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | - | 0.8367 |
| CMD | 30 | 0.0333 | 0.0333 | 0.0333 | 0.0333 | 0.0333 | 0.1 | 0.0667 | 0.0333 | - | - |
| DELIM | 13 | 0.4615 | 0.6154 | 0.5385 | 0.4615 | 0.3846 | 0.8462 | 0.2308 | 0.1538 | - | - |
| END | 16 | 0.875 | 0.875 | 0.875 | 0.875 | 0.875 | 0.875 | 0 | 0 | - | - |
| ENV0 | 7 | 0 | 0 | 0 | 0 | 0 | 1 | 1 | 0 | - | - |
| ENV1 | 8 | 0.5 | 0.5 | 0.5 | 0.5 | 0.5 | 1 | 0.5 | 0.5 | - | - |
| ENV2 | 7 | 0.5714 | 0.5714 | 0.5714 | 0.5714 | 0.5714 | 0.8571 | 0.2857 | 0.2857 | - | - |
| NOCLOSE | 26 | 0.0385 | 0.0385 | 0.0385 | 0.0385 | 0.0385 | 0.0385 | 0 | 0 | 0 | - |
| P0 | 19 | 0.1579 | 0.2105 | 0.1842 | 0.1579 | 0.1579 | 0.9474 | 0.7368 | 0 | - | - |
| P1 | 28 | 0.1429 | 0.3214 | 0.2054 | 0.1429 | 0.1429 | 0.9286 | 0.6071 | 0.7857 | - | - |
| P2 | 34 | 0.4118 | 0.5882 | 0.4877 | 0.3824 | 0.3529 | 0.9412 | 0.3529 | 0.4412 | - | - |
| P3 | 24 | 0.4167 | 0.6667 | 0.5187 | 0.4167 | 0.4167 | 0.9583 | 0.2917 | 0.4167 | - | - |
| SCRIPT | 13 | 0.5385 | 0.5385 | 0.5385 | 0.5385 | 0.5385 | 1 | 0.4615 | 0 | - | - |

### Group (test)

| Group | n | hit@1 | hit@5 | mrr@5 | structure@1 | useful@1 | offered | wrongOnly | preselectWrong | falseClose@1 | closerRecall@close |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| CHAR | 30 | 0 | 0 | 0 | 0 | 0 | 0.1 | 0.1 | 0.0667 | - | - |
| CLOSE | 49 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | - | 0.8367 |
| CMD | 30 | 0.0333 | 0.0333 | 0.0333 | 0.0333 | 0.0333 | 0.1 | 0.0667 | 0.0333 | - | - |
| NOCLOSE | 26 | 0.0385 | 0.0385 | 0.0385 | 0.0385 | 0.0385 | 0.0385 | 0 | 0 | 0 | - |
| PFX | 105 | 0.2952 | 0.4667 | 0.3646 | 0.2857 | 0.2762 | 0.9429 | 0.4762 | 0.4476 | - | - |
| STRUCT | 64 | 0.5469 | 0.5781 | 0.5625 | 0.5469 | 0.5313 | 0.9219 | 0.3438 | 0.125 | - | - |

### Stratum (test)

| Stratum | n | hit@1 | hit@5 | mrr@5 | structure@1 | useful@1 | offered | wrongOnly | preselectWrong | falseClose@1 | closerRecall@close |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| invented | 304 | 0.2237 | 0.2895 | 0.2509 | 0.2204 | 0.2138 | 0.5428 | 0.2533 | 0.1908 | 0 | 0.8367 |

### Trigger (test)

| Trigger | n | hit@1 | hit@5 | mrr@5 | structure@1 | useful@1 | offered | wrongOnly | preselectWrong | falseClose@1 | closerRecall@close |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| automatic | 304 | 0.2237 | 0.2895 | 0.2509 | 0.2204 | 0.2138 | 0.5428 | 0.2533 | 0.1908 | 0 | 0.8367 |

### Depth (test)

| Depth | n | hit@1 | hit@5 | mrr@5 | structure@1 | useful@1 | offered | wrongOnly | preselectWrong | falseClose@1 | closerRecall@close |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 0 | 95 | 0.1474 | 0.2316 | 0.1851 | 0.1474 | 0.1474 | 0.8 | 0.5684 | 0.4421 | - | - |
| 1 | 157 | 0.2803 | 0.3503 | 0.307 | 0.2739 | 0.2675 | 0.4777 | 0.1274 | 0.1019 | 0 | 0.7667 |
| 2 | 42 | 0.1429 | 0.1667 | 0.1548 | 0.1429 | 0.1429 | 0.2381 | 0.0714 | 0 | 0 | 0.9375 |
| 3 | 4 | 0.5 | 0.5 | 0.5 | 0.5 | 0.5 | 0.5 | 0 | 0 | - | 1 |
| 4 | 3 | 0.6667 | 0.6667 | 0.6667 | 0.6667 | 0.3333 | 0.6667 | 0 | 0 | 0 | - |
| 5 | 3 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | 0 | - | 1 |

### In a script (test)

| In a script | n | hit@1 | hit@5 | mrr@5 | structure@1 | useful@1 | offered | wrongOnly | preselectWrong | falseClose@1 | closerRecall@close |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| false | 276 | 0.2138 | 0.2826 | 0.2431 | 0.2101 | 0.2029 | 0.5326 | 0.25 | 0.2065 | 0 | 0.8261 |
| true | 28 | 0.3214 | 0.3571 | 0.3286 | 0.3214 | 0.3214 | 0.6429 | 0.2857 | 0.0357 | 0 | 1 |

## Most common missed targets (`dev`)

| Target | Cases |
| --- | --- |
| `}` | 22 |
| `\begin` | 9 |
| `2` | 6 |
| `i` | 4 |
| `+` | 3 |
| `-` | 3 |
| `\frac` | 3 |
| `\phi` | 3 |
| `\sqrt` | 3 |
| `d` | 3 |
