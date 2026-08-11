<script lang="ts">
  import { onMount } from "svelte";

  import PlaygroundShell from "$lib/components/PlaygroundShell.svelte";
  import { createPlaygroundSessionStore } from "$lib/stores/playground-session";

  const session = createPlaygroundSessionStore();

  let health = $state<Awaited<ReturnType<typeof session.loadHealth>> | null>(null);
  let result = $state<Awaited<ReturnType<typeof session.inspect>> | null>(null);
  let pending = $state(false);
  let error = $state<string | null>(null);

  onMount(async () => {
    try {
      pending = true;
      health = await session.loadHealth();
      result = await session.inspect({
        text: "\\sq",
        cursor: 3,
        maxCandidates: 5,
        scopeKind: "document",
        scopeId: "initial"
      });
      error = null;
    } catch (caught) {
      error = caught instanceof Error ? caught.message : String(caught);
    } finally {
      pending = false;
    }
  });
</script>

<svelte:head>
  <title>KaTeX Playground</title>
  <meta
    name="description"
    content="Standalone Svelte playground for the non-neural KaTeX completion engine."
  />
</svelte:head>

<PlaygroundShell {health} {result} {pending} {error} />
