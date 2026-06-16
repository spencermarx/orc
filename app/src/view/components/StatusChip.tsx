// `StatusChip` — a status pill is **un-typeable here by construction**: it consumes
// the `tone` cva (codomain `{info,attention,danger,neutral}` — no green, no
// saturated fill, so it is status-color text on a ~10% tint, never a solid pill).
// The container/story buckets a domain `Treatment` → `ChipTone` via
// `treatmentToTone`; the primitive only renders the bucketed tone + label
// (e.g. "REVIEWING · R2"). Low radius (`rounded-control`), not pill-shaped.

import { cn } from "../cn";
import { toneChip, type ChipTone } from "../variants";
import { Text } from "./Text";

export type StatusChipProps = {
  label: string;
  tone: ChipTone;
  className?: string;
};

export function StatusChip({ label, tone, className }: StatusChipProps) {
  // The `chip` type role supplies the size/weight (mixed-case, quiet 500); the tone
  // cva supplies the color + tint. Color-first, low x-height → subordinate to a title.
  return (
    <Text
      variant="chip"
      className={cn(
        "inline-flex items-center rounded-control px-1.5 py-0.5",
        toneChip({ tone }),
        className,
      )}
    >
      {label}
    </Text>
  );
}
