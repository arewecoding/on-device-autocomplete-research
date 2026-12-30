# ADR 0009: Rebuild the deterministic engine as a Rust library

Status: accepted (public names chosen, not reserved)

## Context

ADR 0008 made the TypeScript engine a non-neural v1. Since then the goals have
become sharper:

- The engine should be a library other people can use on its own, not only a
  component of one app.
- The first host is Lattice, a Tauri app, whose backend is already Rust.
- The transformer track needs a grammar component that can tell, token by token,
  which continuations are still legal. The TypeScript analyzer cannot do this:
  it derives arity from snippet slots, does not track `\left`/`\right`, and
  rejects about a third of valid prefixes in probes.
- The TypeScript validator depends on running KaTeX, which a Rust library, a
  language server or a decoder loop should not need.

## Decision

Rebuild the deterministic engine in Rust, following
[the Rust engine plan](../rust-engine-plan.md):

- Checking uses our own grammar checker, generated from KaTeX's command tables.
  Real KaTeX is used only in tests, as an oracle (plan D1).
- Requests carry inline or display mode; newlines and display-only environments
  are allowed in display mode (D2). Lattice needs both.
- The workspace lives in this repository at `projects/katex_autocomplete/rust/`
  (D6).
- The public API is synchronous and has a `CandidateProvider` extension point
  (D4, D5).
- The TypeScript engine stays as the behaviour reference until the Rust engine
  passes its ported tests, then becomes legacy.

The non-neural boundary of ADR 0008 still holds for this rebuild: no model is
part of the deterministic milestones. The provider interface and grammar state
are designed so a model can be added later without changing the core.

The project is licensed under Apache-2.0 (decided 2026-12-23), with a NOTICE
crediting KaTeX, whose source the catalog is generated from. The public crate and
npm names (D7) were decided on 2026-12-30: the `katex-complete` family
([releasing](../releasing.md#names)). They are not reserved, and every crate
keeps `publish = false` until the release.

## Consequences

### Positive

- One core serves a crate, an npm/WASM package, a language server and a Tauri
  plugin.
- The grammar state doubles as the decoding mask for the transformer track.
- No JavaScript runtime is needed at completion time.

### Tradeoffs

- Our checker can disagree with KaTeX. The differential test against real KaTeX
  (target at least 99.5% agreement) is what keeps it honest, and it must stay in
  CI.
- Two implementations exist until the TypeScript engine is retired.
