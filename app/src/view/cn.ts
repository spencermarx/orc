// `cn()` — the className composition helper (deferred from change 1, landed here
// with the first real components). `clsx` resolves conditional/array class inputs;
// `tailwind-merge` then de-conflicts overlapping Tailwind utilities so a later
// utility wins (e.g. `cn("p-2", "p-4")` → `"p-4"`).
//
// CRITICAL: tailwind-merge must be taught the project's `@theme` font-size tokens.
// Otherwise it cannot tell `text-ui`/`text-chip`/… (font-SIZES) apart from
// `text-{color}`, so when a size class meets a color class in the same `cn()` it
// treats them as one conflicting group and DROPS the size — the element then falls
// back to the browser's 16px default. Registering the tokens under the `font-size`
// group keeps size and color in separate groups so both survive.

import { clsx, type ClassValue } from "clsx";
import { extendTailwindMerge } from "tailwind-merge";

/** The `@theme` `--text-*` role tokens (the `text-<role>` font-size utilities). */
const FONT_SIZE_TOKENS = [
  "eyebrow",
  "meta",
  "term",
  "ui",
  "card-title",
  "goal-title",
  "decision",
  "screen-title",
  "metric",
  "phase",
  "chip",
] as const;

const twMerge = extendTailwindMerge({
  extend: {
    classGroups: {
      "font-size": [{ text: [...FONT_SIZE_TOKENS] }],
    },
  },
});

export function cn(...inputs: ClassValue[]): string {
  return twMerge(clsx(inputs));
}
