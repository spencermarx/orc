// `GoalCard` — the Active & Paused Goals bento card, **props-only**. It composes the
// deployed `.card` family (shared with `BeadCard`, its own component — different
// content) with the §13 affordances: a status `Dot` + the goal name + a colored
// `StatusChip` (the M2 `goalStatusFrom` state) + the mono branch + the
// `PhaseProgressUnderline` + an embedded `ActivityFeed` (the M1 goal-filtered War-Log
// feed) + a mono footer ("N beads · M live · $X · age" — the M3 per-goal datums).
//
// Variants: **blocked** (a red state edge), **paused** (receded), **active**. An
// `empty` bento state ("No active goals") is the list-level concern, rendered by the
// route main, not this card.
//
// Props-only: every treatment/figure is pre-resolved by the domain + `useGoals`; the
// only view-owned steps are `treatmentToTone` (chip fill) + the edge role-door.

import type { Treatment } from "../../domain";
import type { GoalActivityRow } from "../../domain";
import { cn } from "../cn";
import { roleClasses, treatmentToTone } from "../roles";
import { ActivityFeed } from "./ActivityFeed";
import { Card } from "./Card";
import { Dot } from "./Dot";
import { PhaseProgressUnderline } from "./PhaseProgressUnderline";
import { StatusChip } from "./StatusChip";
import { Text } from "./Text";

/** The visual treatment of a card in the bento (its data source is `goalStatusFrom`). */
export type GoalCardVariant = "active" | "blocked" | "paused";

/** A resolved cost figure (label + role color) — shared by the card footer + the header pill. */
export type CostRollupVM = { readonly label: string; readonly treatment: Treatment };

export type GoalCardFooterVM = {
  readonly beads: number;
  readonly live: number;
  readonly cost: CostRollupVM;
  readonly age: string;
};

export type GoalCardVM = {
  readonly goalId: string;
  readonly name: string;
  /** The goal branch (mono). */
  readonly branch: string;
  readonly variant: GoalCardVariant;
  /**
   * The left-edge role color (the blocked card's red edge), or `null` for no edge. The
   * domain (`goalStatusFrom`) chooses the token at the CALL SITE — the molecule renders
   * whatever it is given through the role-door, holding no domain-language literal (S-5).
   */
  readonly edgeTreatment: Treatment | null;
  /** The status `Dot` color (the goal's state). */
  readonly dotTreatment: Treatment;
  /** The colored state label ("Reviewing · R2" / "Blocked" / "Paused" / "Building"). */
  readonly status: { readonly label: string; readonly treatment: Treatment };
  /** The phase-progress underline (8 bars, filled in the state color). */
  readonly phase: { readonly total: number; readonly done: number; readonly treatment: Treatment };
  /** The embedded goal-filtered activity feed rows. */
  readonly activity: readonly GoalActivityRow[];
  readonly footer: GoalCardFooterVM;
};

export type GoalCardProps = GoalCardVM & { readonly className?: string };

const Sep = () => (
  <span aria-hidden className="text-ink-quaternary">
    ·
  </span>
);

export function GoalCard({
  name,
  branch,
  variant,
  edgeTreatment,
  dotTreatment,
  status,
  phase,
  activity,
  footer,
  className,
}: GoalCardProps) {
  // The edge color is the role-door over the token the domain chose (no literal here);
  // a paused card recedes (quiet, still present).
  const edge = edgeTreatment !== null ? cn("border-l-2 pl-[10px]", roleClasses(edgeTreatment).border) : "";
  const recede = variant === "paused" ? "opacity-60" : "";
  return (
    <Card className={cn("flex w-full flex-col gap-2", edge, recede, className)}>
      <header className="flex items-center gap-2">
        <Dot treatment={dotTreatment} />
        <Text variant="cardTitle" truncate className="min-w-0 flex-1">
          {name}
        </Text>
        <StatusChip label={status.label} tone={treatmentToTone(status.treatment)} />
      </header>

      <Text variant="goalTitle" truncate className="text-ink-secondary">
        {branch}
      </Text>

      <PhaseProgressUnderline total={phase.total} done={phase.done} treatment={phase.treatment} />

      <ActivityFeed rows={activity} />

      <footer className="flex items-center gap-1.5 font-mono">
        <Text variant="meta">{footer.beads} beads</Text>
        <Sep />
        <Text variant="meta">{footer.live} live</Text>
        <Sep />
        <Text variant="meta" treatment={footer.cost.treatment}>
          {footer.cost.label}
        </Text>
        <Sep />
        <Text variant="meta">{footer.age}</Text>
      </footer>
    </Card>
  );
}
