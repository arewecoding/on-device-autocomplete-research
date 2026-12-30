# Standalone KaTeX Playground in Svelte — phase-wise implementation plan

> Describes the TypeScript prototype; the current design is the
> [Rust plan](rust-engine-plan.md). "Sushi" below was the planned host then; the
> first host is now Lattice (note added 2026-12-31).

## Summary

We will treat the current engine work as the completed backend foundation and make the standalone Svelte playground the new proving surface for the “fast, valid, non-neural quality floor.” We will not build against Sushi directly in this phase set. Instead, we will build a Svelte-first standalone app inside the current KaTeX workspace, keep the engine packages host-neutral, and make later Sushi integration a thin adapter step.

Chosen defaults:

- Linear: reuse the existing `Sushi KaTeX Autocomplete` project and update issues there
- Frontend: add a SvelteKit app inside the current workspace
- Architecture: the Svelte app talks to a local server-side app service/API layer; UI never imports engine internals directly
- TDD rhythm: each phase starts with failing tests for the intended behavior, then implementation, then verification, then a dedicated commit

## Key implementation changes

### Cross-cutting structure and SOLID boundaries

- Add a new app under the current workspace, e.g. `apps/katex-playground`, and extend workspace config from `packages/*` to include `apps/*`.
- Use SvelteKit for the standalone app so the component, store, route, and API patterns are close to Sushi.
- Replace the current Python `local_web` runtime as the primary playground with the Svelte app; keep `local_web` only as a temporary legacy reference until feature parity is reached, then remove it in the final hardening phase.
- Introduce a thin internal app-service boundary:
  - `CompletionService` interface for completion/analysis/validation requests
  - `RenderPreviewService` for KaTeX rendering-safe preview preparation
  - `SessionStateStore` or equivalent UI-facing store for editor state and results
- Keep dependency direction one-way:
  - Svelte UI → playground app service/API → existing engine packages
  - no engine logic inside Svelte components
  - no direct UI knowledge inside engine packages
- Keep deterministic engine and profile packages as the source of truth; the app may compose data, never redefine syntax policy.

### Linear update plan

- Update `MLR-8` so it explicitly becomes the standalone Phase 1 catalog-completeness issue, including:
  - IDE-style prefix dropdown behavior
  - ambiguous short-prefix coverage such as `\e`, `\s`, `\m`, `\b`
  - common Greek letters, operators, environments, styling commands
- Create or update phase issues in the existing project as:
  - Phase 0 — Standalone Svelte playground foundation and host-neutral app boundary
  - Phase 1 — Expand version-pinned KaTeX command catalog for rich prefix completion
  - Phase 2 — Build IDE-style completion UX in the standalone Svelte editor
  - Phase 3 — Add analyzer/validation/render inspection surfaces and local context controls
  - Phase 4 — Harden the standalone app, smoke tests, docs, and Sushi handoff contract
- Apply labels consistently:
  - Phase 0: `Architecture`, `Frontend`, `Tooling`
  - Phase 1: `KaTeX`, `Architecture`, `Tooling`
  - Phase 2: `KaTeX`, `Frontend`, `Quality`, `Feature`
  - Phase 3: `KaTeX`, `Frontend`, `Evaluation`, `Quality`
  - Phase 4: `Quality`, `Documentation`, `Architecture`

### Phase 0 — Svelte playground foundation

Intent:

- make the standalone Svelte app the official proving surface

Implementation:

- create `apps/katex-playground` using SvelteKit + Vite
- add a local API route such as `POST /api/inspect` and `GET /api/health`
- move the current playground contract into typed TS request/response objects
- build one editor screen with:
  - single-line/multi-line KaTeX input area
  - completion results panel
  - validation panel
  - analyzer state panel
  - rendered preview panel
- import KaTeX CSS/JS in the Svelte app directly from workspace dependencies
- keep current engine invocation on the server side of the Svelte app, not inside browser components

TDD:

- failing route tests for `/api/health` and `/api/inspect`
- failing component test for first successful render of the playground shell
- failing smoke test for end-to-end local request returning `\sqrt{}` from `\sq`

Commit:

- `feat(playground): add standalone svelte foundation`

### Phase 1 — Command catalog completeness and prefix behavior

Intent:

- establish the real command-quality floor for deterministic prefix completion

Implementation:

- expand the version-pinned profile to cover the common KaTeX command surface needed for real note-taking:
  - Greek letters
  - standard relations and operators
  - common styling commands
  - essential environments and structural snippets
- add profile metadata where useful for ranking/grouping:
  - category
  - snippet availability
  - argument structure
- ensure short prefixes return multiple candidates, not only one “best” candidate
- keep deterministic prefix matching simple and strict in v1:
  - prefix match only
  - no fuzzy spelling correction yet
  - no semantic ranking model yet

TDD:

- failing profile tests for representative `\e`, `\s`, `\m`, `\b` coverage
- failing engine tests asserting multi-candidate results for short ambiguous prefixes
- failing snapshot or fixture tests for ordered completion lists on representative inputs

Commit:

- `feat(profile): expand deterministic command surface`

### Phase 2 — IDE-style completion UX in Svelte

Intent:

- make the standalone app feel like a real editor, not an inspection console

Implementation:

- replace the plain textarea behavior with an editor interaction model that supports:
  - dropdown completion list
  - keyboard navigation with arrow keys
  - `Tab` and `Enter` acceptance
  - `Escape` dismissal
  - mouse acceptance
  - selection-aware replacement
- add ghost-text only if it does not conflict with dropdown UX; dropdown remains the primary v1 interaction
- show candidate metadata lightly:
  - command/snippet kind
  - source
  - detail/help text
- prevent accidental invalid acceptance paths by always applying engine-provided text edits
- preserve a clean adapter boundary so later Sushi integration can reuse the interaction state machine

TDD:

- failing component tests for:
  - dropdown opens on matching prefix
  - arrow navigation changes active item
  - `Tab` accepts first item
  - `Escape` dismisses list
  - selection replacement uses engine ranges correctly

Commit:

- `feat(playground): add production-like completion interaction`

### Phase 3 — Inspection, diagnostics, and local context controls

Intent:

- make the standalone app good enough to evaluate the quality floor honestly

Implementation:

- add clearly separated panels for:
  - analyzer state
  - validation diagnostics
  - LSP-shaped diagnostics
  - rendered preview
- add local controls for:
  - scope kind
  - candidate count
  - optional macros input
  - sample/example presets
- add a small fixture/preset switcher to quickly test representative cases like:
  - `\sq`
  - `\e`
  - `\frac{`
  - `x_`
  - styling commands and environment snippets
- optionally add a compact request/response JSON debug drawer, hidden by default
- keep this inspection layer app-only; do not expand engine contracts unless genuinely needed

TDD:

- failing component tests for macro forwarding, diagnostic rendering, and preview updates
- failing route/service tests for macro and scope propagation
- failing smoke test covering one macro-backed example and one invalid-line diagnostic example

Commit:

- `feat(playground): add diagnostics preview and inspection tools`

### Phase 4 — Hardening, cleanup, and Sushi handoff contract

Intent:

- finish the standalone app so it is the stable handoff point for later integration

Implementation:

- remove or formally deprecate the Python `local_web` playground once Svelte parity is complete
- add a dedicated standalone app smoke script that boots the Svelte app or exercises its API/build outputs
- document the standalone app as the canonical demo surface in the KaTeX project README/docs
- add an integration handoff doc that defines exactly what Sushi will consume later:
  - API contract
  - completion request shape
  - response shape
  - expected editor behaviors
  - what remains host-owned
- ensure the current non-neural v1 decision explicitly references the standalone Svelte app as proof surface

TDD:

- failing smoke/build checks before implementation
- final docs/readme consistency checks
- final acceptance test checklist captured in docs and validated by commands

Commit:

- `feat(hardening): finalize standalone svelte proving surface`

## Test plan

- Keep all existing package tests green throughout.
- Add app-level tests with Vitest + Svelte Testing Library + jsdom.
- Add route/service tests for SvelteKit server endpoints.
- Keep or extend smoke scripts so they validate:
  - command completion from built artifacts
  - standalone app API health
  - representative prefix dropdown behavior
- Acceptance scenarios that must pass by the end:
  - `\sq` suggests `\sqrt{}`
  - `\e` shows multiple valid candidates including `\epsilon` and `\eta`
  - invalid input like `\frac{` shows diagnostics
  - script placeholders like `x_` produce valid snippet completion
  - rendered preview updates after acceptance
  - macros can be supplied and do not falsely error
  - keyboard-only completion flow works end to end

## Assumptions and chosen defaults

- The existing standalone engine packages remain the core and are not rewritten into app-specific logic.
- SvelteKit is preferred over a raw Vite Svelte app because it aligns better with Sushi’s frontend architecture and gives us local API routes cleanly.
- The standalone app is the official proving surface; Sushi integration is explicitly deferred.
- Phase numbering for this standalone frontend track starts at Phase 0 again because it is a new execution track built on top of the already-completed engine foundation.
- Linear should be updated within the current existing project rather than split into a new project.
