// Shared Vitest setup — extends `expect` with `jest-axe`'s `toHaveNoViolations`
// so the RTL component tests can assert accessibility (the axe leg of the change-3
// gate, alongside the Storybook test-runner a11y hook). Harmless under the Node
// env the foundation tests use; the component tests opt into jsdom per-file.

import { expect } from "vitest";
import { toHaveNoViolations } from "jest-axe";

expect.extend(toHaveNoViolations);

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
