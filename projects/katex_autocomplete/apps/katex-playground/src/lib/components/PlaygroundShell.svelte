<script lang="ts">
  import "katex/dist/katex.min.css";

  import type {
    PlaygroundHealthResponse,
    PlaygroundInspectResponse
  } from "$lib/contracts";

  type Props = {
    health: PlaygroundHealthResponse | null;
    result: PlaygroundInspectResponse | null;
    pending: boolean;
    error: string | null;
  };

  let { health, result, pending, error }: Props = $props();
</script>

<main class="shell">
  <header class="topbar">
    <div class="brand">
      <span class="brand-mark" aria-hidden="true">K</span>
      <div>
        <p class="eyebrow">Standalone engine playground</p>
        <h1>KaTeX Playground</h1>
      </div>
    </div>
    <div class:ready={health !== null} class="status">
      {#if health}
        Ready • {health.workspace}
      {:else}
        Loading local engine
      {/if}
    </div>
  </header>

  <section class="workspace">
    <div class="workspace-head">
      <div>
        <p class="section-number">01 / SOURCE</p>
        <h2>Type KaTeX and inspect the deterministic engine.</h2>
      </div>
      <div class="meta">{pending ? "Inspecting…" : "Local only"}</div>
    </div>

    <div class="grid">
      <section class="panel">
        <h3>Completions</h3>
        {#if error}
          <div class="empty">{error}</div>
        {:else if result?.completion.candidates.length}
          <ul>
            {#each result.completion.candidates as candidate}
              <li>{candidate.textEdit.newText}</li>
            {/each}
          </ul>
        {:else}
          <div class="empty">No completion results yet.</div>
        {/if}
      </section>

      <section class="panel">
        <h3>Validation</h3>
        {#if result}
          <p>{result.validation.valid ? "Valid" : "Needs attention"}</p>
        {:else}
          <div class="empty">No validation state yet.</div>
        {/if}
      </section>

      <section class="panel">
        <h3>Analyzer</h3>
        {#if result}
          <p>Mode: {result.analysis.mode}</p>
          <p>Command: {result.analysis.activeCommand ?? "(none)"}</p>
        {:else}
          <div class="empty">No analyzer state yet.</div>
        {/if}
      </section>

      <section class="panel">
        <h3>Preview</h3>
        {#if result}
          <div class="preview" data-testid="preview-html">
            {@html result.preview.html}
          </div>
        {:else}
          <div class="empty">No preview yet.</div>
        {/if}
      </section>
    </div>
  </section>
</main>

<style>
  :global(body) {
    margin: 0;
    font-family: Inter, system-ui, sans-serif;
    background: #111210;
    color: #f0eee8;
  }

  .shell {
    width: min(1120px, calc(100% - 32px));
    margin: 0 auto;
    padding: 28px 0;
  }

  .topbar,
  .workspace-head {
    display: flex;
    justify-content: space-between;
    gap: 20px;
    align-items: center;
  }

  .brand {
    display: flex;
    gap: 12px;
    align-items: center;
  }

  .brand-mark {
    width: 42px;
    height: 42px;
    border-radius: 12px;
    display: grid;
    place-items: center;
    background: #c9f55a;
    color: #111210;
    font-weight: 700;
  }

  .eyebrow,
  .section-number {
    color: #98958c;
    font-size: 10px;
    font-weight: 700;
    letter-spacing: 0.14em;
    text-transform: uppercase;
  }

  .status,
  .meta {
    padding: 8px 12px;
    border: 1px solid #30312b;
    border-radius: 999px;
    color: #98958c;
    font-size: 12px;
  }

  .ready {
    color: #c9f55a;
  }

  .workspace {
    margin-top: 24px;
    padding: 24px;
    border-radius: 18px;
    border: 1px solid #30312b;
    background: #181916;
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 14px;
    margin-top: 20px;
  }

  .panel {
    min-height: 160px;
    border: 1px solid #30312b;
    border-radius: 14px;
    background: #141510;
    padding: 16px;
  }

  .empty {
    color: #6e6b64;
  }

  .preview :global(.katex-display) {
    margin: 0;
  }
</style>
