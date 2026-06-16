// `Surface` — the elevation/seam primitive. The ONLY way to separate panels is
// the `bg → raised → panel → control → terminal` elevation step scale plus an
// optional hairline `seam` (no arbitrary background, no heavy outline, no glow) —
// so "no-box-in-box / no-floating-card-soup" is enforced at the vocabulary level
// (the `surface` cva has no colored/saturated variant). Polymorphic via `as`.

import type { ElementType, ReactNode } from "react";

import { cn } from "../cn";
import { surface, type SurfaceElevation, type SurfaceSeam } from "../variants";

export type SurfaceProps = {
  elevation?: SurfaceElevation;
  seam?: SurfaceSeam;
  as?: ElementType;
  className?: string;
  children?: ReactNode;
};

export function Surface({ elevation, seam, as: As = "div", className, children }: SurfaceProps) {
  return <As className={cn(surface({ elevation, seam }), className)}>{children}</As>;
}
