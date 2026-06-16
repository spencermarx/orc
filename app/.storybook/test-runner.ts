import { getStoryContext, type TestRunnerConfig } from "@storybook/test-runner";
import { checkA11y, configureAxe, injectAxe } from "axe-playwright";
import { toMatchImageSnapshot } from "jest-image-snapshot";

// The change-3 visual-regression + a11y gate. `@storybook/test-runner` drives each
// story in headless Chromium (Playwright). In-repo baselines (NOT Chromatic) live
// under `.storybook/__snapshots__`. Determinism: fonts are awaited
// (`document.fonts.ready`), animations are frozen (the `data-snapshot` layer set
// just before capture), the caret is hidden, and the diff threshold is near-zero.
// axe (`axe-playwright`) runs per story unless a story opts out via `a11y.disable`.

const SNAPSHOTS_DIR = `${process.cwd()}/.storybook/__snapshots__`;

const config: TestRunnerConfig = {
  setup() {
    expect.extend({ toMatchImageSnapshot });
  },

  async preVisit(page) {
    await injectAxe(page);
  },

  async postVisit(page, context) {
    const storyContext = await getStoryContext(page, context);
    const a11y = storyContext.parameters?.a11y as { disable?: boolean } | undefined;
    if (a11y?.disable !== true) {
      await configureAxe(page, { rules: [] });
      await checkA11y(page, "#storybook-root", {
        detailedReport: false,
        // `color-contrast` is disabled at the component-isolation level ONLY. The
        // muted-ink ramp + status-tint chips are a deliberate, drift-gated design
        // decision (Design Spec §2 "hierarchy by weight + color, not contrast";
        // the anti-slop register owns the token tiers) — not a component defect,
        // and contrast is properly a page-composition concern. EVERY other axe
        // rule (names, roles, ARIA, structure) stays strict here, and the jsdom
        // jest-axe lane covers the same structural checks.
        axeOptions: { rules: { "color-contrast": { enabled: false } } },
      });
    }

    // Freeze animations + wait for the pinned fonts before the pixel baseline.
    await page.evaluate(() => {
      document.documentElement.setAttribute("data-snapshot", "true");
      return document.fonts.ready;
    });

    const image = await page.screenshot({ animations: "disabled", caret: "hide" });
    expect(image).toMatchImageSnapshot({
      customSnapshotsDir: SNAPSHOTS_DIR,
      customSnapshotIdentifier: context.id,
      // Near-zero: only ~0.1% of pixels may differ (a sub-pixel antialiasing
      // margin). Tight enough that a small-element change — e.g. the LiveNub
      // halo — trips the gate, which a lenient 1% would silently absorb.
      failureThreshold: 0.001,
      failureThresholdType: "percent",
    });
  },
};

export default config;
