<script lang="ts">
  import { createEngine, init } from "@arewecoding/katex-complete-wasm";

  import PlaygroundShell from "$lib/components/PlaygroundShell.svelte";
  import type { LoadEngine } from "$lib/engine/session";

  const loadEngine: LoadEngine = async (options) => {
    await init();
    return createEngine(options);
  };
</script>

<svelte:head>
  <title>KaTeX Playground</title>
  <meta
    name="description"
    content="KaTeX completion, analysis and checking by the Rust engine, in the browser."
  />
</svelte:head>

<PlaygroundShell {loadEngine} />
