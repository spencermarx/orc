import type { Preview } from "@storybook/react";

// Self-hosted, pinned fonts (no CDN) — the same vendored @fontsource packages the
// app entry uses, so Storybook renders type identically and the test-runner can
// gate snapshots on `document.fonts.ready`. Then the product tokens (`styles.css`)
// and the Storybook-only snapshot-freeze layer.
import "@fontsource-variable/inter";
import "@fontsource-variable/jetbrains-mono";
import "../src/styles.css";
import "./snapshot-freeze.css";

import type { ReactNode } from "react";
import { I18nProvider } from "react-aria";

// Pin the locale so React-Aria's `useNumberField`/`useSlider` number formatting
// (MoneyInput, Slider) is deterministic across machines — otherwise it falls back to
// the runtime's default locale and a fractional fixture could flake the VR baseline
// between jsdom (`en-US`) and the Storybook Chromium environment.
const withCanvas = (Story: () => ReactNode): ReactNode => (
  <I18nProvider locale="en-US">
    <div className="bg-surface-bg text-ink p-6">{Story()}</div>
  </I18nProvider>
);

const preview: Preview = {
  parameters: {
    layout: "padded",
    // The product canvas is dark-only; disable Storybook's own backgrounds so the
    // token surface shows through deterministically.
    backgrounds: { disable: true },
    controls: { expanded: false },
    // Mirror the test-runner: `color-contrast` is owned by the drift-gated design
    // tokens (deliberate muted-ink ramp), so the addon-a11y panel matches the gate.
    a11y: { config: { rules: [{ id: "color-contrast", enabled: false }] } },
    // Fixed default + mobile viewports for the visual-regression matrix.
    viewport: {
      viewports: {
        desktop: { name: "desktop", styles: { width: "1024px", height: "768px" } },
        mobile: { name: "mobile", styles: { width: "390px", height: "844px" } },
      },
      defaultViewport: "desktop",
    },
  },
  decorators: [withCanvas],
};

export default preview;
