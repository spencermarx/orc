// The surface-elevation variant vocabulary — typed pure cva config (NO React).
//
// Encodes anti-slop #10 (no-box-in-box / no-floating-card-soup) at the vocabulary
// level: surfaces separate ONLY by the bg→raised→panel→control elevation step
// scale plus an optional hairline seam — there is no arbitrary border/background
// and no heavy-outline variant. References the semantic `--color-surface-*` /
// `--color-seam*` role tier only.

import { cva, type VariantProps } from "class-variance-authority";

/**
 * Surface elevation. `elevation` walks the step scale; `seam` adds at most a
 * hairline edge (the design separates panels by elevation + seam, never by a
 * heavy outline). No saturated/colored surface is representable here.
 */
export const surface = cva("", {
  variants: {
    elevation: {
      bg: "bg-surface-bg",
      raised: "bg-surface-raised",
      panel: "bg-surface-panel",
      control: "bg-surface-control",
      terminal: "bg-surface-terminal",
    },
    seam: {
      none: "",
      hairline: "border border-seam",
      strong: "border border-seam-strong",
    },
  },
  defaultVariants: { elevation: "panel", seam: "hairline" },
});

export type SurfaceElevation = NonNullable<VariantProps<typeof surface>["elevation"]>;
export type SurfaceSeam = NonNullable<VariantProps<typeof surface>["seam"]>;
