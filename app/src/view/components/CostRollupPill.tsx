// `CostRollupPill` — the header cost-rollup pill: the neutral mono spend figure
// ("$12 · 640k tok") or the muted honest "cost unavailable" (§27 availability union —
// **never a fabricated `$0`**, never a green figure; cost is otherwise un-colored).
// The domain resolves the label + treatment via `costRollupLabel` over the server-
// rolled `Cost{scope}` figure; this primitive only renders the resolved pill.
//
// Props-only: it takes the pre-resolved `{ label, treatment }` (the three availability
// arms map to three labels), so the §27 honesty is pinned in the domain, not here.

import type { Treatment } from "../../domain";
import { cn } from "../cn";
import { Text } from "./Text";

export type CostRollupPillProps = {
  readonly label: string;
  readonly treatment: Treatment;
  /**
   * An optional visually-hidden prefix that names the figure for screen readers (e.g.
   * "Project cost"). Rendered as an `sr-only` text node before the visible label — NOT an
   * `aria-label` on this non-interactive `<span>` (which some readers double-announce, and
   * which would be the pill's only accessible name when absent). When omitted, the visible
   * mono figure is the accessible name (S-10).
   */
  readonly label_a11y?: string;
  readonly className?: string;
};

export function CostRollupPill({ label, treatment, label_a11y, className }: CostRollupPillProps) {
  return (
    <span
      className={cn(
        "inline-flex items-center rounded-control bg-surface-control px-2 py-0.5",
        className,
      )}
    >
      {label_a11y != null && <span className="sr-only">{label_a11y}: </span>}
      <Text variant="meta" treatment={treatment} className="font-mono">
        {label}
      </Text>
    </span>
  );
}
