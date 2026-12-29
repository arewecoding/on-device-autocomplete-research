# ADR 0003: Use a bounded structural analyzer instead of a full parser

Status: accepted

## Context

The completion engine needs to understand unfinished formulas at interactive
latency. At the same time, the source under the caret is often malformed:
missing braces, half-typed commands, open environments, and pending scripts are
normal states during editing.

A strict parser would either fail too often or require much more complexity than
the product needs at this stage.

## Decision

Use a bounded, linear-time structural analyzer that:

- scans a window around the selection rather than the whole document forever;
- tracks command prefixes, groups, environments, rows, mode, and scripts;
- infers replacement ranges and next argument expectations when possible; and
- tolerates malformed input by preserving partial state instead of throwing.

## Consequences

Positive:

- The analyzer stays fast and predictable for interactive completion.
- It models real editing states instead of only valid finished formulas.
- Its output is transparent enough to debug and test directly.

Tradeoffs:

- It is intentionally weaker than a full TeX parser.
- Some semantic nuances are deferred to later completion and validation stages.
- The analyzer reports structural expectations, not mathematical correctness.

## References

- KaTeX API: <https://katex.org/docs/api>
- Language Server Protocol position semantics:
  <https://microsoft.github.io/language-server-protocol/specifications/lsp/3.18/specification/#position>
