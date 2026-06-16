import { fileURLToPath, URL } from "node:url";

import { defineConfig } from "vitest/config";

// The foundation tests are pure Node (parse styles.css, run dependency-cruiser,
// type-check cva config). The change-3 RTL+axe component tests (`*.test.tsx`) opt
// into jsdom per-file via a `// @vitest-environment jsdom` docblock, and extend
// `expect` with `jest-axe` via the shared setup file.
export default defineConfig({
  resolve: {
    alias: {
      "@domain": fileURLToPath(new URL("./src/domain", import.meta.url)),
      "@gateway": fileURLToPath(new URL("./src/gateway", import.meta.url)),
      "@view": fileURLToPath(new URL("./src/view", import.meta.url)),
      "@hooks": fileURLToPath(new URL("./src/hooks", import.meta.url)),
    },
  },
  test: {
    globals: true,
    environment: "node",
    include: ["src/**/*.test.ts", "src/**/*.test.tsx", "tests/**/*.test.ts"],
    setupFiles: ["./vitest.setup.ts"],
  },
});
