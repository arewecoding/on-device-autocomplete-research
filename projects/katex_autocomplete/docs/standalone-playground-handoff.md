# Standalone Svelte playground handoff contract

> Describes the TypeScript prototype; the current design is the
> [Rust plan](rust-engine-plan.md). "Sushi" below was the planned host then; the
> first host is now Lattice (note added 2026-12-31).

Status: historical; it was the host-integration contract of the TypeScript
playground

## Purpose

The Svelte playground is the canonical proving surface for the non-neural KaTeX completion engine. A future host, including Sushi, should integrate through the same request/response boundary instead of importing engine internals directly into UI components.

## What the host consumes

The host should treat the local app service or API as the source of truth for:

- completion candidates
- validation diagnostics
- LSP-shaped diagnostics
- preview-safe rendered KaTeX HTML
- analyzer state

The host owns editor rendering, selection tracking, focus, visual styling, persistence, and any higher-level note context composition.

## Request contract

The current inspect route is:

- `POST /api/inspect`

Request shape:

```ts
type PlaygroundInspectRequest = {
  text: string;
  cursor?: number;
  selectionStart?: number;
  selectionEnd?: number;
  scopeKind?: "session" | "document" | "workspace" | "global";
  scopeId?: string;
  maxCandidates?: number;
  macros?: readonly {
    name: string;
    expansion: string;
    argumentCount?: number;
  }[];
};
```

Rules:

- `text` is the current KaTeX source being edited
- `selectionStart` and `selectionEnd` are preferred over `cursor`
- `scopeKind` and `scopeId` identify the retrieval/feedback boundary
- `maxCandidates` is clamped server-side
- `macros` are host-provided and optional

## Response contract

The route returns a single payload that the host can split across surfaces:

```ts
type PlaygroundInspectResponse = {
  request: {
    source: string;
    selection: { start: number; end: number };
    scope: { kind: "session" | "document" | "workspace" | "global"; scopeId: string };
    maxCandidates: number;
  };
  analysis: AnalysisState;
  validation: ValidationResult;
  completion: CompletionResponse;
  lsp: {
    diagnostics: readonly LspDiagnostic[];
    capabilities: LspServerCapabilities;
  };
  preview: {
    html: string;
    error?: string;
  };
  metrics: {
    analysisMs: number;
    validationMs: number;
    completionMs: number;
  };
};
```

## Required host behaviors

Any future host integration should preserve these behaviors:

- apply only engine-provided text edits for acceptance
- keep keyboard completion flow intact:
  - Arrow Up / Down navigates candidates
  - Tab / Enter accepts
  - Escape dismisses
- support selection-aware replacement, not append-only insertion
- avoid saving or mutating durable note state during mere suggestion generation
- keep preview rendering isolated from direct raw HTML construction in the host

## Ownership boundaries

The standalone app owns:

- the API/client contract
- local inspection controls used for evaluation
- host-neutral request composition for the playground

The future host owns:

- editor component choice
- note/block context collection
- storage lifecycle
- feature flags
- layout, affordances, and visual integration

## Current proof surface

As of August 11, 2026, the current proving surface includes:

- SvelteKit playground shell
- local inspect route
- IDE-style dropdown completion
- macros input
- scope and candidate-count controls
- analyzer, validation, LSP diagnostics, preview, and debug JSON surfaces

## Acceptance checks

The current contract is verified by:

- `npm test`
- `npm run playground:check`
- `npm run build`
- `npm run smoke:ts-engine`
