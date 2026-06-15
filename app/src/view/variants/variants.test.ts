// The cva vocabulary admits no saturated pill and no green chip — the
// typed-primitive anti-slop rules (tinted-chip, no-pill-inflation,
// green-discipline) encoded at the vocabulary level, ahead of the change-3
// primitives that wear them.

import { describe, expect, expectTypeOf, it } from "vitest";

import { surface, toneChip, type ChipTone, type SurfaceElevation } from "./index";

const TONES: ChipTone[] = ["info", "attention", "danger", "neutral"];

describe("toneChip vocabulary", () => {
  it("has exactly the green-free status tone codomain", () => {
    // Compile-time: the tone set is closed and contains no success/primary/green.
    expectTypeOf<ChipTone>().toEqualTypeOf<"info" | "attention" | "danger" | "neutral">();
  });

  it("emits only status-color-on-tint — no saturated fill, no green", () => {
    for (const tone of TONES) {
      const cls = toneChip({ tone });
      expect(cls, `${tone} has no green`).not.toMatch(/green/);
      // Every background utility carries an opacity modifier (the 6–15% tint) —
      // i.e. there is no saturated/solid-fill pill.
      for (const bg of cls.match(/\bbg-[\w-]+(?:\/\d+)?/g) ?? []) {
        expect(bg, `${tone} bg must be tinted`).toMatch(/\/\d+$/);
      }
      // And a status-color text utility is always present.
      expect(cls).toMatch(/\btext-[\w-]+/);
    }
  });
});

describe("surface vocabulary", () => {
  it("exposes only the elevation step scale (no arbitrary/colored surface)", () => {
    expectTypeOf<SurfaceElevation>().toEqualTypeOf<
      "bg" | "raised" | "panel" | "control" | "terminal"
    >();
    const cls = surface({ elevation: "panel", seam: "hairline" });
    expect(cls).toContain("bg-surface-panel");
    expect(cls).toMatch(/border-seam/);
    expect(cls).not.toMatch(/green|shadow-/);
  });
});
