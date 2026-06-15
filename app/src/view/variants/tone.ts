// The status/tone variant vocabulary — typed pure cva config (NO React).
//
// Encodes the anti-slop rules #1 (tinted-chip), #2 (green-discipline), #3
// (no-pill-inflation) as TYPE-LEVEL constraints, ahead of the change-3 primitives
// that wear them:
//   • Every tone's treatment is status-color text on a ~6–15% tint of the same
//     color — there is NO saturated-fill / solid-pill variant in the codomain.
//   • There is NO `green` tone. Green is reachable only via the role-doors
//     (`--color-live` etc.); a "needs you" / status chip literally cannot be green.
//
// All classes reference the semantic `--color-*` role tier only (never a raw
// palette token, never a literal color), so the no-raw-color / green-discipline
// lint passes by construction.

import { cva, type VariantProps } from "class-variance-authority";

/**
 * Tinted-chip tones. The codomain is the harmonized status family + neutral —
 * deliberately green-free. `Permission`/`Menu` await-modality maps onto `info`;
 * free-text `Question` and "needs you" map onto `attention`; `Blocked`/`Stalled`
 * onto `danger`; idle/pending/paused/done onto `neutral`. The change-2 Domain
 * maps choose a tone per wire enum; this config bounds what a tone can render.
 */
export const toneChip = cva("", {
  variants: {
    tone: {
      // Blue — review / plan / in-flight neutral process / typed choice.
      info: "text-status-reviewing bg-status-reviewing/10",
      // Amber — question / needs-you / attention / await (free-text).
      attention: "text-cond-needs-you bg-cond-needs-you/10",
      // Red — blocked / stalled / escalation / failure.
      danger: "text-status-blocked bg-status-blocked/10",
      // Gray — idle / pending / paused / done-neutral / cost.
      neutral: "text-ink-tertiary bg-ink-tertiary/10",
    },
  },
  defaultVariants: { tone: "neutral" },
});

/** The closed set of chip tones — no `green`/`success`/`primary` member exists. */
export type ChipTone = NonNullable<VariantProps<typeof toneChip>["tone"]>;
