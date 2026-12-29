<script lang="ts">
  import type { Span } from "@arewecoding/katex-complete-wasm";

  import type { Outcome } from "$lib/engine/session";
  import type { Preview } from "$lib/preview";

  type Props = {
    outcome: Outcome | null;
    preview: (Preview & { readonly disagrees: boolean }) | null;
    onselect: (span: Span) => void;
    onclose: () => void;
  };

  let { outcome, preview, onselect, onclose }: Props = $props();

  const slice = (value: string, span: Span): string =>
    value.slice(span.start, span.end);

  const range = (span: Span): string => `${span.start}–${span.end}`;

  const completion = $derived(outcome?.completion ?? null);
  const analysis = $derived(outcome?.analysis ?? null);
</script>

<div class="grid">
  <section class="panel" aria-label="Completions">
    <h3>Completions</h3>
    {#if completion && (completion.candidates.length || completion.close)}
      <ul>
        {#each completion.candidates as candidate, index}
          <li>
            <div class="row">
              <strong>{candidate.label}</strong>
              <span class="muted">{candidate.kind} • {candidate.source}</span>
            </div>
            <div class="muted">
              {candidate.detail}
              (replaces {range(candidate.edit.range)}){#if index === 0 && completion.preselect}
                <em> preselected</em>{/if}
            </div>
          </li>
        {/each}
        {#if completion.close}
          <li>
            <button type="button" onclick={onclose}>
              Close with {completion.close.edit.newText}
            </button>
            <span class="muted">Ctrl+Enter</span>
          </li>
        {/if}
      </ul>
      {#if completion.isIncomplete}
        <p class="muted">more candidates matched</p>
      {/if}
    {:else}
      <p class="muted">No completions here.</p>
    {/if}
  </section>

  <section class="panel" aria-label="Check">
    <h3>Check</h3>
    {#if outcome?.check.diagnostics.length}
      <ul>
        {#each outcome.check.diagnostics as diagnostic}
          <li>
            <button type="button" onclick={() => onselect(diagnostic.span)}>
              {diagnostic.kind}
              <code>{slice(outcome.value, diagnostic.span)}</code>
              at {range(diagnostic.span)}
              {#if diagnostic.opener}
                (opened by <code>{slice(outcome.value, diagnostic.opener)}</code>
                at {range(diagnostic.opener)})
              {/if}
            </button>
          </li>
        {/each}
      </ul>
    {:else if outcome}
      <p>No problems found.</p>
    {:else}
      <p class="muted">No result yet.</p>
    {/if}
  </section>

  <section class="panel" aria-label="At the cursor">
    <h3>At the cursor</h3>
    {#if outcome && analysis}
      <p>Mode: {analysis.mode}</p>
      <p>
        Open:
        {#if analysis.open.length}
          {analysis.open
            .map(
              (open) =>
                (open.command ?? "group") +
                (open.argument === null ? "" : ` argument ${open.argument}`) +
                (open.row === null ? "" : ` row ${open.row}`) +
                (open.column === null ? "" : ` column ${open.column}`)
            )
            .join(", ")}
        {:else}
          (nothing)
        {/if}
      </p>
      <p>
        Partial word:
        {analysis.partial ? slice(outcome.value, analysis.partial) : "(none)"}
      </p>
      <p>
        Closers: <code>{analysis.closers.suffix || "(none)"}</code>,
        {analysis.closers.complete ? "completes" : "does not complete"} the input
        {#if analysis.closers.replacePartial}
          (replaces
          <code>{slice(outcome.value, analysis.closers.replacePartial)}</code>
          at {range(analysis.closers.replacePartial)})
        {/if}
      </p>
      {#if analysis.diagnostics.length}
        <ul>
          {#each analysis.diagnostics as diagnostic}
            <li>{diagnostic.kind} at {range(diagnostic.span)}</li>
          {/each}
        </ul>
      {/if}
    {:else}
      <p class="muted">No result yet.</p>
    {/if}
  </section>

  <section class="panel" aria-label="Preview">
    <h3>Preview</h3>
    {#if preview}
      {#if preview.disagrees}
        <p class="badge">KaTeX and check disagree</p>
      {/if}
      <div class="preview" data-testid="preview-html">
        {@html preview.html}
      </div>
    {:else}
      <p class="muted">No preview yet.</p>
    {/if}
  </section>
</div>

<style>
  .grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 14px;
  }

  ul {
    margin: 0;
    padding-left: 18px;
  }

  .row {
    display: flex;
    justify-content: space-between;
    gap: 12px;
  }

  .muted {
    color: #98958c;
    font-size: 12px;
  }

  .badge {
    display: inline-block;
    padding: 4px 10px;
    border: 1px solid #ffb4a8;
    border-radius: 999px;
    color: #ffb4a8;
    font-size: 12px;
  }

  .preview {
    overflow: auto;
  }

  .preview :global(pre) {
    color: #ffb4a8;
    white-space: pre-wrap;
  }

  .preview :global(.katex-display) {
    margin: 0;
  }

  @media (max-width: 720px) {
    .grid {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
