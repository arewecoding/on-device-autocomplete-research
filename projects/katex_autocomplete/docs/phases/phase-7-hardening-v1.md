# Phase 7: hardening, final docs, and non-neural v1 decision

> Describes the TypeScript prototype; the current design is the
> [Rust plan](../rust-engine-plan.md).

Status: completed locally on `standalone-katex-completion-engine`

## Goal

Finish the standalone KaTeX completion engine as a credible non-neural v1 by:

- hardening the adapter surfaces
- tightening final documentation
- making an explicit decision about whether a non-neural v1 is the right
  product boundary for the next step

## Delivered

- stronger CLI and LSP edge-case tests around help output, invalid scope input,
  macro forwarding, and closed-document behavior
- a reproducible built-artifact smoke script that exercises both CLI and LSP
  adapters after compilation
- final phase and routing-document updates across the project and repository
- an explicit v1 decision ADR that records why the current non-neural boundary
  is good enough to carry forward

## Decisions

- Non-neural v1 remains the right immediate target because the problem is narrow
  enough for deterministic completion plus retrieval to be useful and auditable.
- Transport/runtime wiring for a full LSP server remains a next-step concern,
  not a blocker for the standalone engine itself.
- Hardening in this phase favors reproducibility and boundary clarity over
  breadth of new features.

## Deferred

- JSON-RPC transport/runtime packaging for the standalone LSP
- broader human evaluation over real note-writing sessions
- a learned reranker or constrained small model layered on top of the current
  deterministic baseline
- direct Sushi integration

## Verification

- `npm.cmd install`
- `npm.cmd run typecheck`
- `npm.cmd test`
- `npm.cmd run eval:check`
- `npm.cmd run smoke:adapters`
- `npm.cmd run format:check`
- `npm.cmd run lint`
- `npm.cmd run build`

## Notes

- This phase closes the first standalone implementation loop: profile, analyzer,
  deterministic completion, retrieval, evaluation, adapter surfaces, and final
  v1 decision all now live inside one self-contained project folder.
- The strongest next move after this phase is integration planning, not more
  speculative model-building inside the standalone core.
