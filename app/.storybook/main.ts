import { fileURLToPath, URL } from "node:url";

import type { StorybookConfig } from "@storybook/react-vite";

// Storybook 8 (Vite builder). Stories live beside the View primitives. Tailwind v4
// is added in `viteFinal` (the `@tailwindcss/vite` plugin) so `styles.css`'s
// `@import "tailwindcss"` resolves the token utilities; the four-layer path aliases
// mirror `vite.config.ts`. The visual-regression baselines are produced in-repo by
// `@storybook/test-runner` (NOT Chromatic) — see `test-runner.ts`.
const alias = {
  "@domain": fileURLToPath(new URL("../src/domain", import.meta.url)),
  "@gateway": fileURLToPath(new URL("../src/gateway", import.meta.url)),
  "@view": fileURLToPath(new URL("../src/view", import.meta.url)),
  "@hooks": fileURLToPath(new URL("../src/hooks", import.meta.url)),
};

const config: StorybookConfig = {
  stories: ["../src/view/**/*.stories.tsx"],
  addons: ["@storybook/addon-a11y"],
  framework: { name: "@storybook/react-vite", options: {} },
  core: { disableTelemetry: true },
  async viteFinal(viteConfig) {
    const { mergeConfig } = await import("vite");
    const { default: tailwindcss } = await import("@tailwindcss/vite");
    return mergeConfig(viteConfig, {
      plugins: [tailwindcss()],
      resolve: { alias },
    });
  },
};

export default config;
