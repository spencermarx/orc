// `PhaseProgressUnderline` — the goal-card progress underline: `total` thin bars, the
// first `done` filled in the goal's state color (the rest a quiet seam). It is the
// §13 goal-card affordance, **distinct** from the deployed 8-phase `LifecycleRail`
// (which labels each phase node) — a compact, label-less progress hint. A new `view/`
// molecule, **single-consumer now**; promote it to a shared primitive on the Goal
// screen's 2nd use (change 5), per R13/ADR-025 — not retrofitted into change (1).
//
// Props-only: the fill `treatment` is resolved by the domain (the goal's state color);
// the only view-owned step is the role-door (`roleClasses(treatment).bg`).

import type { Treatment } from "../../domain";
import { cn } from "../cn";
import { roleClasses } from "../roles";

export type PhaseProgressUnderlineProps = {
  /** Total phases (8 for the lifecycle). */
  readonly total: number;
  /** Completed phases (filled bars). */
  readonly done: number;
  /** The goal's state color (the filled-bar role). */
  readonly treatment: Treatment;
  /** Accessible name; defaults to a "{done} of {total}" description. */
  readonly label?: string;
  readonly className?: string;
};

export function PhaseProgressUnderline({
  total,
  done,
  treatment,
  label,
  className,
}: PhaseProgressUnderlineProps) {
  const fill = roleClasses(treatment).bg;
  // `role="img"` (not `role="progressbar"`): this is a non-live affordance, so one
  // announcement of "{done} of {total} phases" is right — `progressbar` would imply a
  // live region a screen reader re-announces on every fill change (S-11).
  return (
    <div
      role="img"
      aria-label={label ?? `${done} of ${total} phases`}
      className={cn("flex gap-0.5", className)}
    >
      {Array.from({ length: total }, (_, i) => (
        <span
          key={i}
          aria-hidden
          className={cn("h-1 flex-1 rounded-full", i < done ? fill : "bg-seam-strong")}
        />
      ))}
    </div>
  );
}
