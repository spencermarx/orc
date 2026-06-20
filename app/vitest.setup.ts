// Shared Vitest setup — extends `expect` with `jest-axe`'s `toHaveNoViolations`
// so the RTL component tests can assert accessibility (the axe leg of the change-3
// gate, alongside the Storybook test-runner a11y hook). Harmless under the Node
// env the foundation tests use; the component tests opt into jsdom per-file.

import { expect } from "vitest";
import { toHaveNoViolations } from "jest-axe";
import cssEscape from "css.escape";

expect.extend(toHaveNoViolations);

// jsdom ships no `CSS` global, but React-Aria's selection/collection focus
// management (the `tablist`/`listbox` keyboard delegate) calls `CSS.escape` to
// resolve item elements by id. A real browser (and the Storybook test-runner's
// Chromium) has it; polyfill it here with the W3C/MDN reference implementation
// (`css.escape`) so the jsdom component lane exercises tab/arrow navigation against
// a spec-correct escaper rather than a hand-rolled approximation.
if (typeof globalThis.CSS === "undefined") {
  (globalThis as { CSS?: { escape(value: string): string } }).CSS = { escape: cssEscape };
}

interface AxeMatchers<R = unknown> {
  toHaveNoViolations(): R;
}

declare module "vitest" {
  // Type params must match Vitest's own `Assertion<T = any>` declaration exactly.
  /* eslint-disable @typescript-eslint/no-explicit-any, @typescript-eslint/no-empty-object-type */
  interface Assertion<T = any> extends AxeMatchers<T> {}
  interface AsymmetricMatchersContaining extends AxeMatchers {}
  /* eslint-enable @typescript-eslint/no-explicit-any, @typescript-eslint/no-empty-object-type */
}
