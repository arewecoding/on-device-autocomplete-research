<script lang="ts">
  import "katex/dist/katex.min.css";

  import { onMount, tick } from "svelte";

  import type { CompletionCandidate } from "@arewecoding/katex-completion-core";

  import type {
    PlaygroundHealthResponse,
    PlaygroundInspectResponse
  } from "$lib/contracts";
  import type { PlaygroundClient } from "$lib/services/playground-client";

  type Props = {
    client: PlaygroundClient;
    initialSource?: string;
    initialSelectionStart?: number;
    initialSelectionEnd?: number;
  };

  let {
    client,
    initialSource = "\\sq",
    initialSelectionStart,
    initialSelectionEnd
  }: Props = $props();

  let textareaEl = $state<HTMLTextAreaElement | null>(null);
  let source = $state("\\sq");
  let health = $state<PlaygroundHealthResponse | null>(null);
  let result = $state<PlaygroundInspectResponse | null>(null);
  let pending = $state(false);
  let error = $state<string | null>(null);
  let activeCandidateIndex = $state(0);
  let dropdownOpen = $state(false);

  let requestVersion = 0;

  const candidates = $derived(result?.completion.candidates ?? []);
  const activeCandidate = $derived(candidates[activeCandidateIndex] ?? null);

  const clamp = (value: number, minimum: number, maximum: number): number =>
    Math.min(Math.max(value, minimum), maximum);

  const getSelection = (): { start: number; end: number } => {
    const start = textareaEl?.selectionStart ?? source.length;
    const end = textareaEl?.selectionEnd ?? start;

    return {
      start: clamp(start, 0, source.length),
      end: clamp(end, 0, source.length)
    };
  };

  const getCaretOffset = (candidate: CompletionCandidate): number => {
    if (candidate.snippet?.tabStops.length) {
      return candidate.snippet.tabStops[0] ?? candidate.textEdit.newText.length;
    }

    const firstPlaceholderIndex = candidate.textEdit.newText.indexOf("{}");
    if (firstPlaceholderIndex >= 0) {
      return firstPlaceholderIndex + 1;
    }

    return candidate.textEdit.newText.length;
  };

  const setSelection = async (start: number, end: number = start): Promise<void> => {
    await tick();
    textareaEl?.focus();
    textareaEl?.setSelectionRange(start, end);
  };

  const inspectFromEditor = async (): Promise<void> => {
    const selection = getSelection();
    const currentRequest = ++requestVersion;

    pending = true;
    error = null;

    try {
      const payload = await client.inspect({
        text: source,
        selectionStart: selection.start,
        selectionEnd: selection.end,
        maxCandidates: 8,
        scopeKind: "document",
        scopeId: "playground"
      });

      if (currentRequest !== requestVersion) {
        return;
      }

      result = payload;
      activeCandidateIndex = 0;
      dropdownOpen = payload.completion.candidates.length > 0;
    } catch (caught) {
      if (currentRequest !== requestVersion) {
        return;
      }

      error = caught instanceof Error ? caught.message : String(caught);
      result = null;
      dropdownOpen = false;
    } finally {
      if (currentRequest === requestVersion) {
        pending = false;
      }
    }
  };

  const acceptCandidate = async (candidate: CompletionCandidate): Promise<void> => {
    const { range, newText } = candidate.textEdit;
    const nextSource =
      source.slice(0, range.start) + newText + source.slice(range.end);
    const caretOffset = getCaretOffset(candidate);
    const nextCaret = range.start + caretOffset;

    source = nextSource;
    dropdownOpen = false;

    await setSelection(nextCaret);
    await inspectFromEditor();
  };

  const acceptActiveCandidate = async (): Promise<void> => {
    if (!activeCandidate) {
      return;
    }

    await acceptCandidate(activeCandidate);
  };

  const moveActiveCandidate = (direction: 1 | -1): void => {
    if (!candidates.length) {
      return;
    }

    activeCandidateIndex =
      (activeCandidateIndex + direction + candidates.length) % candidates.length;
  };

  const handleInput = async (event: Event): Promise<void> => {
    source = (event.currentTarget as HTMLTextAreaElement).value;
    await inspectFromEditor();
  };

  const handleSelectionChange = async (): Promise<void> => {
    if (!result) {
      return;
    }

    await inspectFromEditor();
  };

  const handleKeydown = async (event: KeyboardEvent): Promise<void> => {
    if (!dropdownOpen || !candidates.length) {
      return;
    }

    if (event.key === "ArrowDown") {
      event.preventDefault();
      moveActiveCandidate(1);
      return;
    }

    if (event.key === "ArrowUp") {
      event.preventDefault();
      moveActiveCandidate(-1);
      return;
    }

    if (event.key === "Tab" || event.key === "Enter") {
      event.preventDefault();
      await acceptActiveCandidate();
      return;
    }

    if (event.key === "Escape") {
      event.preventDefault();
      dropdownOpen = false;
    }
  };

  onMount(async () => {
    source = initialSource;
    health = await client.loadHealth();

    await tick();

    const start =
      initialSelectionStart === undefined
        ? source.length
        : clamp(initialSelectionStart, 0, source.length);
    const end =
      initialSelectionEnd === undefined
        ? start
        : clamp(initialSelectionEnd, 0, source.length);

    await setSelection(start, end);
    await inspectFromEditor();
  });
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

    <section class="editor-panel">
      <label class="editor-label" for="katex-source">KaTeX source</label>
      <div class="editor-stack">
        <textarea
          id="katex-source"
          bind:this={textareaEl}
          bind:value={source}
          class="editor"
          rows="3"
          spellcheck="false"
          autocapitalize="off"
          autocomplete="off"
          aria-label="KaTeX source"
          oninput={handleInput}
          onclick={handleSelectionChange}
          onkeyup={handleSelectionChange}
          onselect={handleSelectionChange}
          onkeydown={handleKeydown}
        ></textarea>

        {#if dropdownOpen && candidates.length}
          <div class="dropdown-frame">
            <ul class="dropdown" role="listbox" aria-label="Completion suggestions">
              {#each candidates as candidate, index}
                <li
                  role="option"
                  aria-selected={index === activeCandidateIndex}
                  class:active={index === activeCandidateIndex}
                >
                  <button
                    type="button"
                    class="candidate-button"
                    onmousedown={(event) => {
                      event.preventDefault();
                      void acceptCandidate(candidate);
                    }}
                  >
                    <span class="candidate-label">{candidate.label}</span>
                    <span class="candidate-meta">
                      {candidate.kind} • {candidate.source}
                    </span>
                  </button>
                </li>
              {/each}
            </ul>
          </div>
        {/if}
      </div>
    </section>

    <div class="grid">
      <section class="panel">
        <h3>Completions</h3>
        {#if error}
          <div class="empty">{error}</div>
        {:else if candidates.length}
          <ul class="candidate-list">
            {#each candidates as candidate, index}
              <li class:active={index === activeCandidateIndex}>
                <div class="candidate-row">
                  <strong>{candidate.textEdit.newText}</strong>
                  <span>{candidate.kind} • {candidate.source}</span>
                </div>
                {#if candidate.detail}
                  <p>{candidate.detail}</p>
                {/if}
              </li>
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
          {#if result.validation.diagnostics.length}
            <ul class="diagnostic-list">
              {#each result.validation.diagnostics as diagnostic}
                <li>{diagnostic.message}</li>
              {/each}
            </ul>
          {/if}
        {:else}
          <div class="empty">No validation state yet.</div>
        {/if}
      </section>

      <section class="panel">
        <h3>Analyzer</h3>
        {#if result}
          <p>Mode: {result.analysis.mode}</p>
          <p>Command: {result.analysis.activeCommand ?? "(none)"}</p>
          <p>Replacement: {result.analysis.replacementRange.start}–{result.analysis.replacementRange.end}</p>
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

  .editor-panel {
    margin-top: 20px;
    margin-bottom: 20px;
  }

  .editor-label {
    display: block;
    margin-bottom: 8px;
    color: #98958c;
    font-size: 12px;
    font-weight: 700;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }

  .editor-stack {
    position: relative;
  }

  .editor {
    width: 100%;
    box-sizing: border-box;
    min-height: 112px;
    border-radius: 14px;
    border: 1px solid #30312b;
    background: #12130f;
    color: #f0eee8;
    padding: 16px;
    font: 500 15px/1.5 "JetBrains Mono", Consolas, monospace;
  }

  .dropdown-frame {
    position: absolute;
    left: 0;
    right: 0;
    top: calc(100% + 8px);
    z-index: 10;
  }

  .dropdown {
    margin: 0;
    padding: 8px;
    list-style: none;
    border-radius: 14px;
    border: 1px solid #30312b;
    background: #141510;
    box-shadow: 0 12px 30px rgb(0 0 0 / 35%);
  }

  .candidate-button {
    width: 100%;
    border: 0;
    background: transparent;
    color: inherit;
    text-align: left;
    padding: 10px 12px;
    border-radius: 10px;
    cursor: pointer;
  }

  li.active .candidate-button,
  .candidate-button:hover {
    background: #22241d;
  }

  .candidate-label,
  .candidate-row {
    display: flex;
    justify-content: space-between;
    gap: 12px;
  }

  .candidate-meta,
  .candidate-row span {
    color: #98958c;
    font-size: 12px;
  }

  .grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 14px;
  }

  .panel {
    min-height: 160px;
    border: 1px solid #30312b;
    border-radius: 14px;
    background: #141510;
    padding: 16px;
  }

  .candidate-list,
  .diagnostic-list {
    margin: 0;
    padding-left: 18px;
  }

  .candidate-list li.active {
    color: #c9f55a;
  }

  .empty {
    color: #6e6b64;
  }

  .preview :global(.katex-display) {
    margin: 0;
  }
</style>
