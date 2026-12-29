<script lang="ts">
  import "katex/dist/katex.min.css";

  import { onMount } from "svelte";

  import {
    KatexError,
    type Definitions,
    type EngineOptions,
    type MathMode,
    type Span,
    type Strictness
  } from "@arewecoding/katex-complete-wasm";

  import CandidateList from "./CandidateList.svelte";
  import Panels from "./Panels.svelte";
  import { planAccept, type Insertable } from "$lib/editor/edits";
  import {
    classifyChange,
    CLOSED_LIST,
    decideKey,
    listFor,
    type EditorSnapshot,
    type ListCause
  } from "$lib/editor/keys";
  import {
    acceptInSession,
    moveCaret,
    nextStop,
    previousStop,
    updateSession,
    type SessionMove,
    type SnippetSession
  } from "$lib/editor/snippet-session";
  import { Session, type LoadEngine, type Outcome } from "$lib/engine/session";
  import { addSample, formatMs, summarize } from "$lib/engine/timing";
  import {
    DEFAULT_MAX_CANDIDATES,
    MAX_MAX_CANDIDATES,
    parseMacroEditorValue,
    PLAYGROUND_PRESETS
  } from "$lib/presets";
  import { renderPreview, type Preview } from "$lib/preview";

  type Props = {
    loadEngine: LoadEngine;
    initialSource?: string;
    initialSelectionStart?: number;
    initialSelectionEnd?: number;
  };

  let {
    loadEngine,
    initialSource = "\\sq",
    initialSelectionStart,
    initialSelectionEnd
  }: Props = $props();

  type Status = "loading" | "ready" | "failed" | "crashed";

  const OPERATIONS = ["complete", "check", "analyze"] as const;

  let textareaEl: HTMLTextAreaElement;
  let session: Session | null = null;

  let status = $state<Status>("loading");
  let failure = $state<string | null>(null);
  let macroError = $state<string | null>(null);

  let mode = $state<MathMode>("inline");
  /** The mode picked by hand, which a preset without one returns to. */
  let chosenMode: MathMode = "inline";
  let strictness = $state<Strictness>("default");
  let definitions = $state<Definitions>("allow");
  let maxCandidates = $state(DEFAULT_MAX_CANDIDATES);
  let macrosEditorValue = $state("");
  let selectedPresetId = $state(PLAYGROUND_PRESETS[0]?.id ?? "");
  let showDebugJson = $state(false);

  // The textarea is not bound: assigning its value would break native undo.
  // These mirror it, as of the last engine run.
  let snapshot: EditorSnapshot = { value: "", selection: { start: 0, end: 0 } };
  let composing = false;
  let accepting = false;
  let snippet: SnippetSession | null = null;
  /** What each accept replaced, to put the caret back when it is undone. */
  let undoable: (EditorSnapshot & { readonly range: Span })[] = [];

  let list = $state.raw(CLOSED_LIST);
  let outcome = $state.raw<Outcome | null>(null);
  let preview = $state.raw<(Preview & { disagrees: boolean }) | null>(null);
  /** The options of the engine in use, which the preview follows. */
  let engineOptions: EngineOptions = {};

  let loadMs = $state<number | null>(null);
  let newMs = $state<number | null>(null);
  let katexMs = $state<number | null>(null);
  let meanMs = $state<number | null>(null);
  let samples = $state.raw({
    complete: [] as number[],
    check: [] as number[],
    analyze: [] as number[]
  });
  let previewFrame = 0;

  const candidates = $derived(outcome?.completion.candidates ?? []);
  const stats = $derived(
    OPERATIONS.map((name) => ({ name, summary: summarize(samples[name]) }))
  );

  const describe = (error: unknown): string =>
    error instanceof Error ? error.message : String(error);

  const fail = (error: unknown): void => {
    status =
      error instanceof KatexError && error.code === "crashed"
        ? "crashed"
        : "failed";
    failure = describe(error);
    list = CLOSED_LIST;
  };

  const read = (): EditorSnapshot => ({
    value: textareaEl.value,
    selection: {
      start: textareaEl.selectionStart,
      end: textareaEl.selectionEnd
    }
  });

  const schedulePreview = (): void => {
    cancelAnimationFrame(previewFrame);
    previewFrame = requestAnimationFrame(() => {
      if (!outcome) {
        return;
      }

      const start = performance.now();
      const rendered = renderPreview(outcome.value, {
        display: mode,
        strictness: engineOptions.strictness ?? "default",
        macros: engineOptions.macros ?? []
      });

      katexMs = performance.now() - start;
      preview = {
        ...rendered,
        disagrees:
          (rendered.error === undefined) !==
          (outcome.check.diagnostics.length === 0)
      };
    });
  };

  /** The three engine calls for the snapshot, and what the list does then. */
  const run = (cause: ListCause): void => {
    if (status !== "ready" || !session) {
      return;
    }

    try {
      const result = session.run({
        ...snapshot,
        mode,
        maxCandidates,
        trigger: cause === "invoke" ? "invoked" : "automatic"
      });

      if (!result) {
        return;
      }

      outcome = result;
      samples = {
        complete: addSample(samples.complete, result.timings.complete),
        check: addSample(samples.check, result.timings.check),
        analyze: addSample(samples.analyze, result.timings.analyze)
      };
      meanMs = null;
      list = listFor(cause, snapshot.value, result.completion);
      schedulePreview();
    } catch (error) {
      fail(error);
    }
  };

  /** Every editor event ends here; the engine runs only if something differs. */
  const sync = (): void => {
    // A queued `select` can arrive after unmounting.
    if (!session || composing || accepting) {
      return;
    }

    const next = read();
    const change = classifyChange(snapshot, next);

    if (change === "none") {
      return;
    }

    snippet =
      change === "edit"
        ? updateSession(snippet, snapshot.value, next.value, next.selection)
        : snippet && moveCaret(snippet, next.selection);
    snapshot = next;
    run(change);
  };

  const select = (span: Span): void => {
    textareaEl.focus();
    textareaEl.setSelectionRange(span.start, span.end);
  };

  /** Through the browser's editing, so that Ctrl+Z undoes it. */
  const replaceRange = (range: Span, text: string): void => {
    select(range);

    if (
      typeof document.execCommand === "function" &&
      document.execCommand("insertText", false, text)
    ) {
      return;
    }

    textareaEl.setRangeText(text, range.start, range.end, "end");
    textareaEl.dispatchEvent(
      new InputEvent("input", {
        bubbles: true,
        inputType: "insertText",
        data: text
      })
    );
  };

  const accept = (candidate: Insertable | null | undefined): void => {
    if (!candidate) {
      return;
    }

    const plan = planAccept(snapshot.value, candidate);

    undoable.push({ ...snapshot, range: plan.range });

    // The insertion's own events are not an edit by the user.
    accepting = true;
    try {
      replaceRange(plan.range, plan.newText);
      select(plan.selection);
    } finally {
      accepting = false;
    }

    snippet = acceptInSession(snippet, plan);
    snapshot = read();
    run("accept");
  };

  const goTo = (move: SessionMove): void => {
    snippet = move.session;
    select(move.selection);
    snapshot = read();
    run("caret");
  };

  const handleKeydown = (event: KeyboardEvent): void => {
    if (composing || event.isComposing) {
      return;
    }

    // The caret may have moved without its event having arrived yet.
    sync();

    const action = decideKey(event, {
      list,
      candidateCount: candidates.length,
      preselect: outcome?.completion.preselect ?? false,
      hasClose: Boolean(outcome?.completion.close),
      session: snippet
    });

    if (action.type === "default") {
      return;
    }

    event.preventDefault();

    switch (action.type) {
      case "move":
        list = action.list;
        break;
      case "accept":
        accept(candidates[action.index]);
        break;
      case "dismissList":
        list = CLOSED_LIST;
        break;
      case "endSession":
        snippet = null;
        break;
      case "nextStop":
        if (snippet) {
          goTo(nextStop(snippet));
        }
        break;
      case "previousStop": {
        const move = snippet && previousStop(snippet);

        if (move) {
          goTo(move);
        }
        break;
      }
      case "invoke":
        run("invoke");
        break;
      case "applyCloser":
        accept(outcome?.completion.close);
        break;
    }
  };

  /**
   * Native undo restores the range that the accept selected to replace it, so
   * the next key would overwrite it. Puts back the selection from before.
   */
  const restoreSelection = (): void => {
    const now = read();
    const undone = undoable.findLast(
      ({ value, range }) =>
        value === now.value &&
        range.start === now.selection.start &&
        range.end === now.selection.end
    );

    if (undone) {
      select(undone.selection);
    }
  };

  const handleInput = (event: Event): void => {
    const { isComposing, inputType } = event as InputEvent;

    if (inputType === "historyUndo") {
      restoreSelection();
    }

    // compositionend runs once for the whole composition.
    if (!isComposing) {
      sync();
    }
  };

  const handleCompositionEnd = (): void => {
    composing = false;
    sync();
  };

  /** Puts a new source in the editor and runs, whatever it was before. */
  const load = (source: string, start: number, end: number): void => {
    textareaEl.value = source;
    select({ start, end });
    snippet = null;
    undoable = [];
    snapshot = read();
    run("edit");
  };

  const applyPreset = (): void => {
    const preset = PLAYGROUND_PRESETS.find(
      (entry) => entry.id === selectedPresetId
    );

    if (preset) {
      const cursor = preset.cursor ?? preset.source.length;

      mode = preset.mode ?? chosenMode;
      load(preset.source, cursor, cursor);
    }
  };

  const rerun = (): void => {
    run(list.open ? "edit" : "dismiss");
  };

  const wantedOptions = (): EngineOptions => ({
    strictness,
    definitions,
    macros: parseMacroEditorValue(macrosEditorValue)
  });

  const rebuild = async (): Promise<void> => {
    try {
      const built = await session?.build(wantedOptions());

      if (!built) {
        return;
      }

      engineOptions = built.options;
      macroError = built.macroError;
      newMs = built.newMs;
      rerun();
    } catch (error) {
      fail(error);
    }
  };

  const setMaxCandidates = (event: Event): void => {
    const input = event.currentTarget as HTMLInputElement;
    // An empty box means the default; 0 is a number, and clamps to 1.
    const wanted = Math.round(
      input.value === "" ? DEFAULT_MAX_CANDIDATES : Number(input.value)
    );

    maxCandidates = Math.min(Math.max(wanted, 1), MAX_MAX_CANDIDATES);
    input.value = String(maxCandidates);
    rerun();
  };

  const measure = (): void => {
    if (!outcome) {
      return;
    }

    try {
      meanMs = session?.measureComplete(outcome.requests.complete) ?? null;
    } catch (error) {
      fail(error);
    }
  };

  const start = async (): Promise<void> => {
    const current = session;

    status = "loading";
    failure = null;

    try {
      const built = await current?.start(wantedOptions());

      if (!built) {
        return;
      }

      engineOptions = built.options;
      macroError = built.macroError;
      loadMs = built.loadMs;
      newMs = built.newMs;
      status = "ready";
      snippet = null;
      snapshot = read();
      run("edit");
      textareaEl.focus();
    } catch (error) {
      fail(error);
    }
  };

  onMount(() => {
    session = new Session(loadEngine);

    const length = initialSource.length;
    const from = Math.min(initialSelectionStart ?? length, length);

    textareaEl.value = initialSource;
    select({ start: from, end: Math.min(initialSelectionEnd ?? from, length) });
    snapshot = read();

    // jsdom and older browsers fire `selectionchange` on the document only.
    const onSelectionChange = (): void => {
      if (document.activeElement === textareaEl) {
        sync();
      }
    };

    document.addEventListener("selectionchange", onSelectionChange);
    void start();

    return () => {
      document.removeEventListener("selectionchange", onSelectionChange);
      cancelAnimationFrame(previewFrame);
      session?.dispose();
      session = null;
    };
  });
</script>

<main class="shell">
  <header class="topbar">
    <div class="brand">
      <span class="brand-mark" aria-hidden="true">K</span>
      <div>
        <p class="eyebrow">Rust engine in WebAssembly</p>
        <h1>KaTeX Playground</h1>
      </div>
    </div>
    <div class:ready={status === "ready"} class="status" role="status">
      {#if status === "ready"}
        Ready
      {:else if status === "loading"}
        Loading the engine
      {:else if status === "failed"}
        The engine failed
      {:else}
        The engine crashed
      {/if}
    </div>
  </header>

  {#if status === "failed" || status === "crashed"}
    <div class="problem" role="alert">
      <p>{failure}</p>
      {#if status === "failed"}
        <button type="button" onclick={() => void start()}>Retry</button>
      {:else}
        <button type="button" onclick={() => location.reload()}>Reload</button>
      {/if}
    </div>
  {/if}

  <section class="workspace">
    <div class="workspace-head">
      <div>
        <p class="section-number">01 / SOURCE</p>
        <h2>Type KaTeX and inspect the engine.</h2>
      </div>
      <div class="meta">Runs in this page</div>
    </div>

    <section class="controls-grid">
      <section class="panel control-panel">
        <h3>Controls</h3>
        <div class="control-fields">
          <label class="field">
            <span>Preset</span>
            <select
              aria-label="Preset"
              bind:value={selectedPresetId}
              onchange={applyPreset}
            >
              {#each PLAYGROUND_PRESETS as preset}
                <option value={preset.id}>
                  {preset.label} — {preset.description}
                </option>
              {/each}
            </select>
          </label>

          <label class="field">
            <span>Math mode</span>
            <select
              aria-label="Math mode"
              bind:value={mode}
              onchange={() => {
                chosenMode = mode;
                rerun();
              }}
            >
              <option value="inline">Inline</option>
              <option value="display">Display</option>
            </select>
          </label>

          <label class="field">
            <span>Strictness</span>
            <select
              aria-label="Strictness"
              bind:value={strictness}
              disabled={status !== "ready"}
              onchange={() => void rebuild()}
            >
              <option value="default">Default</option>
              <option value="error">Error</option>
            </select>
          </label>

          <label class="field">
            <span>Definitions</span>
            <select
              aria-label="Definitions"
              bind:value={definitions}
              disabled={status !== "ready"}
              onchange={() => void rebuild()}
            >
              <option value="allow">Allow</option>
              <option value="refuse">Refuse</option>
            </select>
          </label>

          <label class="field">
            <span>Candidate count</span>
            <input
              aria-label="Candidate count"
              type="number"
              min="1"
              max={MAX_MAX_CANDIDATES}
              value={maxCandidates}
              onchange={setMaxCandidates}
            />
          </label>
        </div>
      </section>

      <section class="panel control-panel">
        <h3>Macros</h3>
        <p class="helper">One per line, using <code>\name=expansion</code>.</p>
        <textarea
          class="macro-editor"
          aria-label="Macros"
          bind:value={macrosEditorValue}
          disabled={status !== "ready"}
          rows="4"
          spellcheck="false"
          onchange={() => void rebuild()}
        ></textarea>
        {#if macroError}
          <p class="problem" role="alert">invalidMacro: {macroError}</p>
        {/if}
      </section>
    </section>

    <section class="editor-panel">
      <label class="editor-label" for="katex-source">KaTeX source</label>
      <div class="editor-stack">
        <textarea
          id="katex-source"
          bind:this={textareaEl}
          class="editor"
          rows="3"
          spellcheck="false"
          autocapitalize="off"
          autocomplete="off"
          aria-label="KaTeX source"
          oninput={handleInput}
          onkeydown={handleKeydown}
          onkeyup={sync}
          onpointerup={sync}
          onselect={sync}
          oncompositionstart={() => {
            composing = true;
          }}
          oncompositionend={handleCompositionEnd}
        ></textarea>

        {#if list.open && candidates.length}
          <div class="dropdown-frame">
            <CandidateList
              {candidates}
              active={Math.min(list.active, candidates.length - 1)}
              onaccept={(index) => accept(candidates[index])}
            />
          </div>
        {/if}
      </div>
      <p class="helper">
        Tab accepts, then walks the tab stops. Enter accepts a preselected or
        chosen row. Ctrl+Space asks, Ctrl+Enter closes, Escape dismisses.
      </p>

      <div class="timing" role="group" aria-label="Timing">
        <div>
          engine:
          {#if loadMs !== null && newMs !== null}
            load {formatMs(loadMs)} ms, new {formatMs(newMs)} ms
          {:else}
            not loaded
          {/if}
          {#if stats.every((stat) => stat.summary)}
            · last run:
            {stats
              .map((stat) => `${stat.name} ${formatMs(stat.summary?.last ?? 0)}`)
              .join(", ")} ms
          {/if}
          {#if katexMs !== null}
            · KaTeX {formatMs(katexMs)} ms
          {/if}
        </div>
        {#if stats.every((stat) => stat.summary)}
          <div>
            p50/p99 of the last {samples.complete.length}:
            {stats
              .map(
                (stat) =>
                  `${stat.name} ${formatMs(stat.summary?.p50 ?? 0)}/${formatMs(
                    stat.summary?.p99 ?? 0
                  )}`
              )
              .join(", ")} ms
          </div>
        {/if}
        <button type="button" disabled={status !== "ready"} onclick={measure}>
          Measure this input
        </button>
        {#if meanMs !== null}
          complete: mean of 200 calls {meanMs.toFixed(3)} ms
        {/if}
      </div>
    </section>

    <Panels
      {outcome}
      {preview}
      onselect={(span) => {
        select(span);
        sync();
      }}
      onclose={() => accept(outcome?.completion.close)}
    />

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

      {#if showDebugJson && outcome}
        <div class="debug-grid">
          <div>
            <h3>Requests</h3>
            <pre>{JSON.stringify(outcome.requests, null, 2)}</pre>
          </div>
          <div>
            <h3>Responses</h3>
            <pre>{JSON.stringify(
                {
                  complete: outcome.completion,
                  check: outcome.check,
                  analyze: outcome.analysis
                },
                null,
                2
              )}</pre>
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

  .shell :global(button:not(.candidate-button)) {
    font: inherit;
    color: #f0eee8;
    background: #12130f;
    border: 1px solid #30312b;
    border-radius: 8px;
    padding: 4px 10px;
    cursor: pointer;
  }

  .timing {
    color: #98958c;
    font: 12px/1.6 "JetBrains Mono", Consolas, monospace;
  }

  .problem {
    color: #ffb4a8;
    font-size: 12px;
  }

  .controls-grid {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 14px;
    margin-top: 20px;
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

  .shell :global(.panel) {
    min-height: 160px;
    border: 1px solid #30312b;
    border-radius: 14px;
    background: #141510;
    padding: 16px;
  }

  .shell :global(.control-panel) {
    min-height: initial;
  }

  .shell .debug-panel {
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

  @media (max-width: 720px) {
    .controls-grid,
    .debug-grid {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
