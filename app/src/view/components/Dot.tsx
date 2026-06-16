// `Dot` — a status nub. Renders the *precise* role color (Stalled ≠ Dead ≠ Idle)
// via `roleClasses(role).dot`; a quiet idle nub is still present (not absent).
// Decorative by default; pass a `label` to name it for the a11y tree. Green is
// NOT reachable here as a status — a live signal uses `LiveNub` (the role-door).

import { roleClasses } from "../roles";
import { cn } from "../cn";
import type { Treatment } from "../../domain";

export type DotProps = {
  /** The treatment color role (named `treatment`, not `role`, to avoid the ARIA collision). */
  treatment: Treatment;
  /** Accessible name; when set the dot is an `img`, else it is hidden. */
  label?: string;
  className?: string;
};

export function Dot({ treatment, label, className }: DotProps) {
  return (
    <span
      className={cn("inline-block size-2 shrink-0 rounded-full", roleClasses(treatment).dot, className)}
      aria-hidden={label ? undefined : true}
      aria-label={label}
      role={label ? "img" : undefined}
    />
  );
}
