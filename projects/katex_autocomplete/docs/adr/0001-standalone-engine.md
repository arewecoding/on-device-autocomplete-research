# ADR 0001: Build a standalone KaTeX completion engine first

Status: accepted

## Context

The research started from a notes-app integration problem, but the core
engineering questions are broader than any one host:

- What is the exact KaTeX language boundary we support?
- How do we describe partial formulas around a caret?
- What are the host-neutral completion, validation, memory, and retrieval
  contracts?
- How do we expose those capabilities to editors without coupling them to one
  UI or persistence model?

Keeping the first implementation tied to one application would make every early
decision look like an application quirk instead of an engine contract.

## Decision

Build the KaTeX completion system as an independent TypeScript workspace with:

- a browser-safe core;
- separate storage, CLI, and LSP adapters;
- explicit request and response contracts;
- host-provided scope, macros, and persistence decisions; and
- documentation that treats application integration as a later adapter problem.

## Consequences

Positive:

- The engine can be tested without a live editor.
- Host integrations stay thin and replaceable.
- The memory system becomes a deliberate contract instead of an accidental
  application database shape.
- LSP, CLI, and application adapters can share the same core evaluation logic.

Tradeoffs:

- There is more initial scaffolding than a direct application spike.
- Adapter work is deferred, so there is no UI payoff in Phase 0.
- We need stronger documentation because the host context is no longer implicit.

## References

- KaTeX documentation: <https://katex.org/docs/api>
- Language Server Protocol: <https://microsoft.github.io/language-server-protocol/>
- SQLite FTS5: <https://sqlite.org/fts5.html>
