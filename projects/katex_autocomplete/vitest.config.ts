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
    alias: {
      "$lib": fromRoot("./apps/katex-playground/src/lib"),
      "@arewecoding/katex-language-profile": fromRoot(
        "./packages/katex-language-profile/src/index.ts"
      ),
      "@arewecoding/katex-completion-core": fromRoot(
        "./packages/katex-completion-core/src/index.ts"
      ),
      "@arewecoding/katex-memory-sqlite": fromRoot(
        "./packages/katex-memory-sqlite/src/index.ts"
      )
    }
  },
  test: {
    include: ["packages/**/*.test.ts", "apps/**/*.test.ts"],
    exclude: ["**/dist/**", "**/node_modules/**"],
    environmentMatchGlobs: [["**/*.svelte.test.ts", "jsdom"]]
  }
});
