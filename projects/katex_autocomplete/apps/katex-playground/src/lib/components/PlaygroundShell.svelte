<script lang="ts">
  import "katex/dist/katex.min.css";

  import { onMount, tick } from "svelte";

  import type { CompletionCandidate } from "@arewecoding/katex-completion-core";

  import type {
    PlaygroundHealthResponse,
    PlaygroundInspectResponse
  } from "$lib/contracts";
  import type { PlaygroundClient } from "$lib/services/playground-client";
  import {
    DEFAULT_MAX_CANDIDATES,
    DEFAULT_SCOPE_ID,
    DEFAULT_SCOPE_KIND,
    parseMacroEditorValue,
    PLAYGROUND_PRESETS,
    type PlaygroundPreset
  } from "$lib/services/playground-inspection";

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
  let scopeKind = $state(DEFAULT_SCOPE_KIND);
  let scopeId = $state(DEFAULT_SCOPE_ID);
  let maxCandidates = $state(DEFAULT_MAX_CANDIDATES);
  let macrosEditorValue = $state("");
  let selectedPresetId = $state(PLAYGROUND_PRESETS[0]?.id ?? "sqrt");
  let showDebugJson = $state(false);
  let suppressSelectionInspect = $state(false);

  let requestVersion = 0;

  const candidates = $derived(result?.completion.candidates ?? []);
  const activeCandidate = $derived(candidates[activeCandidateIndex] ?? null);
  const parsedMacros = $derived(parseMacroEditorValue(macrosEditorValue));
  const selectedPreset = $derived(
    PLAYGROUND_PRESETS.find((preset) => preset.id === selectedPresetId) ?? null
  );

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
        maxCandidates,
        scopeKind,
        scopeId,
        macros: parsedMacros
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
    if (suppressSelectionInspect) {
      suppressSelectionInspect = false;
      return;
    }

    if (!result) {
      return;
    }

    await inspectFromEditor();
  };

  const applyPreset = async (preset: PlaygroundPreset): Promise<void> => {
    selectedPresetId = preset.id;
    source = preset.source;

    const start = preset.selectionStart ?? preset.source.length;
    const end = preset.selectionEnd ?? start;

    await setSelection(start, end);
    await inspectFromEditor();
  };

  const handleControlChange = async (): Promise<void> => {
    await inspectFromEditor();
  };

  const handleKeydown = async (event: KeyboardEvent): Promise<void> => {
    if (!dropdownOpen || !candidates.length) {
      return;
    }

    if (event.key === "ArrowDown") {
      event.preventDefault();
      suppressSelectionInspect = true;
      moveActiveCandidate(1);
      return;
    }

    if (event.key === "ArrowUp") {
      event.preventDefault();
      suppressSelectionInspect = true;
      moveActiveCandidate(-1);
      return;
    }

    if (event.key === "Tab" || event.key === "Enter") {
      event.preventDefault();
      suppressSelectionInspect = true;
      await acceptActiveCandidate();
      return;
    }

    if (event.key === "Escape") {
      event.preventDefault();
      suppressSelectionInspect = true;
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

    <section class="controls-grid">
      <section class="panel control-panel">
        <h3>Local controls</h3>
        <div class="control-fields">
          <label class="field">
            <span>Preset</span>
            <select
              aria-label="Preset"
              bind:value={selectedPresetId}
              onchange={() => {
                const preset = selectedPreset;
                if (preset) {
                  void applyPreset(preset);
                }
              }}
            >
              {#each PLAYGROUND_PRESETS as preset}
                <option value={preset.id}>{preset.label} — {preset.description}</option>
              {/each}
            </select>
          </label>

          <label class="field">
            <span>Scope kind</span>
            <select
              aria-label="Scope kind"
              bind:value={scopeKind}
              onchange={() => void handleControlChange()}
            >
              <option value="session">session</option>
              <option value="document">document</option>
              <option value="workspace">workspace</option>
              <option value="global">global</option>
            </select>
          </label>

          <label class="field">
            <span>Scope ID</span>
            <input
              aria-label="Scope ID"
              type="text"
              bind:value={scopeId}
              onblur={() => void handleControlChange()}
            />
          </label>

          <label class="field">
            <span>Candidate count</span>
            <input
              aria-label="Candidate count"
              type="number"
              min="1"
              max="10"
              bind:value={maxCandidates}
              onblur={() => void handleControlChange()}
            />
          </label>
        </div>
      </section>

      <section class="panel control-panel">
        <h3>Optional macros</h3>
        <p class="helper">
          One per line, using <code>\name=\expansion</code>.
        </p>
        <textarea
          class="macro-editor"
          aria-label="Optional macros"
          bind:value={macrosEditorValue}
          rows="4"
          spellcheck="false"
          onblur={() => void handleControlChange()}
        ></textarea>
      </section>
    </section>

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
                  aria-selected={index === activeCandidateIndex ? "true" : "false"}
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
          {:else}
            <div class="empty">No validation diagnostics.</div>
          {/if}
        {:else}
          <div class="empty">No validation state yet.</div>
        {/if}
      </section>

      <section class="panel">
        <h3>LSP diagnostics</h3>
        {#if result}
          {#if result.lsp.diagnostics.length}
            <ul class="diagnostic-list">
              {#each result.lsp.diagnostics as diagnostic}
                <li>{diagnostic.message}</li>
              {/each}
            </ul>
          {:else}
            <div class="empty">No LSP diagnostics.</div>
          {/if}
        {:else}
          <div class="empty">No LSP state yet.</div>
        {/if}
      </section>

      <section class="panel">
        <h3>Analyzer</h3>
        {#if result}
          <p>Mode: {result.analysis.mode}</p>
          <p>Command: {result.analysis.activeCommand ?? "(none)"}</p>
          <p>Replacement: {result.analysis.replacementRange.start}–{result.analysis.replacementRange.end}</p>
          <p>Open groups: {result.analysis.openGroupCount}</p>
          <p>Row index: {result.analysis.rowIndex}</p>
        {:else}
          <div class="empty">No analyzer state yet.</div>
        {/if}
      </section>

      <section class="panel panel-wide">
        <h3>Preview</h3>
        {#if result}
          <div class="preview" data-testid="preview-html">
            {@html result.preview.html}
          </div>
          {#if result.preview.error}
            <p class="preview-error">{result.preview.error}</p>
          {/if}
        {:else}
          <div class="empty">No preview yet.</div>
        {/if}
      </section>
    </div>

    <section class="panel debug-panel">
      <button
        type="button"
        class="debug-toggle"
        aria-expanded={showDebugJson}
        onclick={() => {
          showDebugJson = !showDebugJson;
        }}
      >
        {showDebugJson ? "Hide" : "Show"} request/response JSON
      </button>

      {#if showDebugJson}
        <div class="debug-grid">
          <div>
            <h3>Request</h3>
            <pre>{JSON.stringify(
              {
                text: source,
                scopeKind,
                scopeId,
                maxCandidates,
                macros: parsedMacros
              },
              null,
              2
            )}</pre>
          </div>
          <div>
            <h3>Response</h3>
            <pre>{JSON.stringify(result, null, 2)}</pre>
          </div>
        </div>
      {/if}
    </section>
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

  .controls-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 14px;
    margin-top: 20px;
  }

  .control-panel {
    min-height: initial;
  }

  .control-fields {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 12px;
  }

  .field {
    display: flex;
    flex-direction: column;
    gap: 6px;
  }

  .field span,
  .helper {
    color: #98958c;
    font-size: 12px;
  }

  .field input,
  .field select,
  .macro-editor {
    width: 100%;
    box-sizing: border-box;
    border-radius: 10px;
    border: 1px solid #30312b;
    background: #12130f;
    color: #f0eee8;
    padding: 10px 12px;
    font: inherit;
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

  .panel-wide {
    grid-column: 1 / -1;
  }

  .debug-panel {
    margin-top: 14px;
    min-height: initial;
  }

  .debug-toggle {
    border: 1px solid #30312b;
    background: #12130f;
    color: #f0eee8;
    border-radius: 10px;
    padding: 10px 12px;
    cursor: pointer;
  }

  .debug-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 14px;
    margin-top: 14px;
  }

  pre {
    margin: 0;
    white-space: pre-wrap;
    word-break: break-word;
    border-radius: 10px;
    background: #12130f;
    padding: 14px;
    overflow: auto;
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

  .preview-error {
    color: #ffb4a8;
    margin-top: 12px;
  }
</style>
