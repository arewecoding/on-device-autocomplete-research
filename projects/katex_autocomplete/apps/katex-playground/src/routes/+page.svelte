<script lang="ts">
  import PlaygroundShell from "$lib/components/PlaygroundShell.svelte";
  import { createPlaygroundClient } from "$lib/services/playground-client";

  const client = createPlaygroundClient();
</script>

<svelte:head>
  <title>KaTeX Playground</title>
  <meta
    name="description"
    content="Standalone Svelte playground for the non-neural KaTeX completion engine."
  />
</svelte:head>

<PlaygroundShell {client} />
