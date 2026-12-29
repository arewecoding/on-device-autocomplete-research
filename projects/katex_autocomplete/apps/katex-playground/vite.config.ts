import { sveltekit } from "@sveltejs/kit/vite";
import { defineConfig } from "vite";

export default defineConfig({
  plugins: [sveltekit()],
  server: {
    fs: {
      // The .wasm of the linked package; without this, vite dev answers 403.
      allow: ["../../packages/katex-complete-wasm/wasm"]
    }
  }
});
