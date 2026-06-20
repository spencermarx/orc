// The shared segmented-track visual vocabulary — typed pure cva config (NO React).
//
// `SegmentedControl` (a `radiogroup`, value-swap) and `Tabs` (a `tablist`,
// panel-swap) are TWO DISTINCT primitives (P5-R11) with DIFFERENT React-Aria bases
// and a11y roles — but the prototype draws them with the SAME pixels (`.seg`: a
// low-radius control-surface track; the selected segment lifts to the raised
// surface). That shared *appearance* lives here, once, so neither component
// re-mints it and they stay visually identical while semantically separate.
//
// References the semantic `--color-surface-*`/`--color-seam-*` role tier only (the
// seams-not-borders track + the raised selected pill); no saturated fill.

import { cva, type VariantProps } from "class-variance-authority";

/**
 * The track wrapper — a hairline-seamed control surface holding the segments. The
 * `size` axis scales padding/type; both consumers (`SegmentedControl`/`Tabs`) share
 * it so a `sm` track is identical across them.
 */
export const segmentedTrack = cva(
  "inline-flex items-center gap-0.5 rounded-control border border-seam-strong bg-surface-control",
  {
    variants: {
      size: {
        sm: "p-0.5",
        md: "p-0.5",
      },
    },
    defaultVariants: { size: "md" },
  },
);

/**
 * A single segment. Unselected segments are quiet ink that warms on hover; the
 * selected one lifts to the raised surface with full ink (the prototype `.seg b.on`).
 * `disabled` dims and removes the affordance. The selected/hover treatment is the
 * neutral surface step scale — never a saturated/colored fill (anti-slop #1/#2).
 */
// NB: the focus ring is NOT a `:focus-visible` pseudo here — in both consumers the
// focusable element is a visually-hidden `<input>`, so the pseudo would never fire
// on this styled element. The consumers add the ring from the React-Aria
// `isFocusVisible` state via the exported `segmentedFocusRing`.
export const segmentedItem = cva(
  "inline-flex select-none items-center justify-center rounded-[5px] font-medium leading-none " +
    "outline-none transition-colors",
  {
    variants: {
      size: {
        sm: "px-2 py-0.5 text-meta",
        md: "px-2.5 py-1 text-ui",
      },
      selected: {
        true: "bg-surface-raised text-ink",
        false: "text-ink-tertiary",
      },
      disabled: {
        true: "cursor-not-allowed opacity-40",
        false: "cursor-pointer",
      },
    },
    compoundVariants: [
      // Only the interactive, unselected segments warm on hover.
      { selected: false, disabled: false, class: "hover:text-ink-secondary" },
    ],
    defaultVariants: { size: "md", selected: false, disabled: false },
  },
);

/** The keyboard-focus ring both consumers apply from React-Aria's `isFocusVisible`. */
export const segmentedFocusRing = "ring-2 ring-ring-focus";

export type SegmentedSize = NonNullable<VariantProps<typeof segmentedTrack>["size"]>;
