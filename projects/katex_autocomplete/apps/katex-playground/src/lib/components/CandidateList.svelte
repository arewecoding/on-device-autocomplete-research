<script lang="ts">
  import type { Candidate } from "@arewecoding/katex-complete-wasm";

  type Props = {
    candidates: readonly Candidate[];
    active: number;
    onaccept: (index: number) => void;
  };

  let { candidates, active, onaccept }: Props = $props();

  let listEl = $state<HTMLUListElement | null>(null);

  $effect(() => {
    // jsdom has no scrollIntoView.
    listEl?.children[active]?.scrollIntoView?.({ block: "nearest" });
  });
</script>

<ul
  bind:this={listEl}
  class="dropdown"
  role="listbox"
  aria-label="Completion suggestions"
>
  {#each candidates as candidate, index}
    <li role="option" aria-selected={index === active ? "true" : "false"}>
      <!-- preventDefault on mousedown keeps the focus in the editor. -->
      <button
        type="button"
        class="candidate-button"
        class:active={index === active}
        tabindex="-1"
        onmousedown={(event) => event.preventDefault()}
        onclick={() => onaccept(index)}
      >
        <span>{candidate.label}</span>
        <span class="meta">{candidate.kind} • {candidate.source}</span>
      </button>
    </li>
  {/each}
</ul>

<style>
  .dropdown {
    margin: 0;
    padding: 8px;
    max-height: 320px;
    overflow-y: auto;
    list-style: none;
    border-radius: 14px;
    border: 1px solid #30312b;
    background: #141510;
    box-shadow: 0 12px 30px rgb(0 0 0 / 35%);
  }

  .candidate-button {
    display: flex;
    justify-content: space-between;
    gap: 12px;
    width: 100%;
    border: 0;
    background: transparent;
    color: inherit;
    text-align: left;
    padding: 10px 12px;
    border-radius: 10px;
    cursor: pointer;
  }

  .candidate-button.active,
  .candidate-button:hover {
    background: #22241d;
  }

  .meta {
    color: #98958c;
    font-size: 12px;
  }
</style>
