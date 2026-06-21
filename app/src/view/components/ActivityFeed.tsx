// `ActivityFeed` — the goal-card's embedded mono left-rail feed: a few recent
// activity lines, each led by a semantic Lucide glyph in the row's role color (a
// done tick, an in-flight chevron, an attention triangle, a faint pending dot —
// never a unicode glyph/emoji, per the anti-slop register). Cold copy is the honest
// "No recent activity yet" (matching the deployed dock's empty), because the feed
// reads the bounded, FOLDED War-Log (M1) — sparseness is a real limitation, never a
// fabricated backfill.
//
// Props-only: it is fed pre-parsed `GoalActivityRow`s (the domain resolved the label,
// treatment, and glyph); the only view-owned step is glyph→icon + the role-door.

import { CircleCheckBig, CircleDot, ChevronRight, TriangleAlert, type LucideIcon } from "lucide-react";

import type { FeedGlyph, GoalActivityRow } from "../../domain";
import { cn } from "../cn";
import { roleClasses } from "../roles";
import { Text } from "./Text";

const FEED_ICON = {
  done: CircleCheckBig,
  progress: ChevronRight,
  attention: TriangleAlert,
  pending: CircleDot,
} as const satisfies Record<FeedGlyph, LucideIcon>;

export type ActivityFeedProps = {
  readonly rows: readonly GoalActivityRow[];
  readonly className?: string;
};

export function ActivityFeed({ rows, className }: ActivityFeedProps) {
  if (rows.length === 0) {
    return (
      <Text variant="meta" treatment="ink-tertiary" className={cn("font-mono", className)}>
        No recent activity yet
      </Text>
    );
  }
  return (
    <ul className={cn("flex flex-col gap-0.5", className)}>
      {rows.map((row) => {
        const Glyph = FEED_ICON[row.glyph];
        return (
          <li key={row.id} className="flex items-center gap-1.5">
            <Glyph aria-hidden className={cn("size-3 shrink-0", roleClasses(row.treatment).text)} />
            <Text variant="meta" treatment={row.treatment} truncate className="min-w-0 flex-1 font-mono">
              {row.text}
            </Text>
          </li>
        );
      })}
    </ul>
  );
}
