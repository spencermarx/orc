// The Lucide `Icon` wrapper — the single place icon sizing/stroke is fixed
// (16px / 1.9 stroke, per the Design Spec). Icons are Lucide line icons only
// (never emoji/unicode-glyph substitutes). Decorative by default (`aria-hidden`);
// pass a `label` to expose it as an `img` to the a11y tree.

import type { LucideIcon } from "lucide-react";

import { cn } from "../cn";

export type IconProps = {
  icon: LucideIcon;
  /** An accessible name — when set, the icon becomes a labelled `img`, else it is hidden. */
  label?: string;
  /** Glyph size in px — 16 in chrome (§4 default); 14 next to compact 9.5–11.5px text. */
  size?: number;
  className?: string;
};

export function Icon({ icon: Glyph, label, size = 16, className }: IconProps) {
  return (
    <Glyph
      size={size}
      strokeWidth={1.9}
      className={cn("shrink-0", className)}
      aria-hidden={label ? undefined : true}
      aria-label={label}
      role={label ? "img" : undefined}
    />
  );
}
