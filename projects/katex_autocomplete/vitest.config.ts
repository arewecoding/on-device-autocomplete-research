import { fileURLToPath } from "node:url";

import { defineConfig } from "vitest/config";

const fromRoot = (relativePath: string): string =>
  fileURLToPath(new URL(relativePath, import.meta.url));

export default defineConfig({
  resolve: {
    alias: {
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
    include: ["packages/**/*.test.ts"],
    exclude: ["**/dist/**", "**/node_modules/**"]
  }
});
