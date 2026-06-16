// `LiveNub` — the green "live" indicator and one of the few **role-doors** green
// is published through (`--color-live`). Green-discipline is structural: a status
// chip/dot cannot be green; only this nub (and the other role-doors) are.
//
// The halo is a **radial gradient** that goes solid `live` at the core and fades to
// transparent at its edge — a soft, fuzzy dissipation rather than a hard ring (and
// NOT a blur/box-shadow, which the `no-glow` anti-slop rule forbids). `orcpulse`
// breathes its opacity; the snapshot harness freezes it via the `[data-snapshot]`
// layer, and an interaction story asserts the motion.

import { cn } from "../cn";

export type LiveNubProps = {
  /** Accessible name for the live signal (defaults to "live"). */
  label?: string;
  className?: string;
};

export function LiveNub({ label = "live", className }: LiveNubProps) {
  return (
    <span
      role="img"
      aria-label={label}
      className={cn("relative inline-flex size-2.5 shrink-0 items-center justify-center", className)}
    >
      {/* The fuzzy pulsing halo — solid core fading to transparent at the edge.
          Frozen in snapshot runs; motion-asserted separately. */}
      <span
        aria-hidden
        className="absolute left-1/2 top-1/2 size-5 -translate-x-1/2 -translate-y-1/2 rounded-full bg-radial from-live from-0% to-transparent to-70% opacity-70 motion-safe:animate-pulse-nub"
      />
      <span aria-hidden className="relative inline-flex size-1.5 rounded-full bg-live" />
    </span>
  );
}
