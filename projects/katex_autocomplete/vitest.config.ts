import { fileURLToPath } from "node:url";

import { svelte } from "@sveltejs/vite-plugin-svelte";
import { svelteTesting } from "@testing-library/svelte/vite";
import { defineConfig } from "vitest/config";

const fromRoot = (relativePath: string): string =>
  fileURLToPath(new URL(relativePath, import.meta.url));

export default defineConfig({
  plugins: [
    svelte({
      configFile: fromRoot("./apps/katex-playground/svelte.config.js")
    }),
    svelteTesting()
  ],
  resolve: {
    alias: [
      { find: "$lib", replacement: fromRoot("./apps/katex-playground/src/lib") },
      {
        find: "@arewecoding/katex-language-profile",
        replacement: fromRoot(
          "./packages/katex-language-profile/src/index.ts"
        )
      },
      {
        find: "@arewecoding/katex-completion-core",
        replacement: fromRoot("./packages/katex-completion-core/src/index.ts")
      },
      {
        find: "@arewecoding/katex-memory-sqlite",
        replacement: fromRoot("./packages/katex-memory-sqlite/src/index.ts")
      },
      // Anchored at both ends, so that neither rewrites the other or "/wasm".
      {
        find: /^@arewecoding\/katex-complete-wasm\/node$/,
        replacement: fromRoot("./packages/katex-complete-wasm/src/node.ts")
      },
      {
        find: /^@arewecoding\/katex-complete-wasm$/,
        replacement: fromRoot("./packages/katex-complete-wasm/src/index.ts")
      }
    ]
  },
  test: {
    include: ["packages/**/*.test.ts", "apps/**/*.test.ts"],
    exclude: ["**/dist/**", "**/node_modules/**"],
    environmentMatchGlobs: [["**/*.svelte.test.ts", "jsdom"]]
  }
});
