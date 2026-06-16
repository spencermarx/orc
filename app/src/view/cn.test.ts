// Regression guard for the `cn()` / tailwind-merge font-size bug.
//
// tailwind-merge does not know the project's `@theme` `--text-*` tokens are
// font-SIZES. Unconfigured, it groups `text-ui` (size) with `text-ink` (color) as
// one conflicting "text" group and DROPS the size — so every element composing a
// size + color through `cn()` silently fell back to the browser's 16px default
// (buttons, the command trigger, inbox titles, rail labels, chips were all 16px).
// `cn()` registers the tokens under the `font-size` group; these tests prove a size
// and a color now coexist, while two genuine sizes still de-conflict.

import { describe, expect, it } from "vitest";

import { cn } from "./cn";

const SIZE_TOKENS = [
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

describe("cn — custom @theme font-size tokens survive merge", () => {
  it.each(SIZE_TOKENS)("text-%s coexists with a text-color (size is NOT dropped)", (size) => {
    const out = cn(`text-${size}`, "text-ink-secondary");
    expect(out, `text-${size} must survive`).toContain(`text-${size}`);
    expect(out).toContain("text-ink-secondary");
  });

  it("still de-conflicts two genuine font sizes (last wins)", () => {
    expect(cn("text-ui", "text-metric")).toBe("text-metric");
  });

  it("still de-conflicts two text colors (last wins)", () => {
    expect(cn("text-ink", "text-ink-secondary")).toBe("text-ink-secondary");
  });
});
