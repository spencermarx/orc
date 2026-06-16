// `BeadCard` — the bead mini-terminal card molecule, **props-only** (the first live
// composite). It composes the 3a primitives: `Card` shell + a `Dot` in the run-state
// treatment + a round-bearing `StatusChip` ("Reviewing · R2") + the bead-variant
// `TerminalStream` (parsed lines, attention tint for Question/Blocked, the honest
// reconnect seam) + the conflict-resolver tag + a `MetricCell` footer
// (worktree / age / cost). Typography is `<Text variant>` only (ADR-018).
//
// It is fed a fully-resolved `BeadCardVM` (all treatments already mapped by the domain
// via `useBeadCard`); the only view-owned step is `treatmentToTone` for the chip fill.
// No gateway/hook import here — Storybook renders it from fixture view-models.

import type { Treatment } from "../../domain";
import { cn } from "../cn";
import { treatmentToTone } from "../roles";
import { Card } from "./Card";
import { Dot } from "./Dot";
import { MetricCell } from "./MetricCell";
import { StatusChip } from "./StatusChip";
import { TerminalStream, type StreamLine } from "./TerminalStream";
import { Text } from "./Text";

/** A resolved label + role color (status chip, conflict tag, cost figure). */
export type LabeledTreatment = { label: string; treatment: Treatment };

/** The bead-card view-model — every treatment is pre-resolved by the domain. */
export type BeadCardVM = {
  title: string;
  /** The inhabiting run's liveness treatment (the status dot). */
  stateTreatment: Treatment;
  /** The round-bearing domain status (e.g. "Reviewing · R2"). */
  status: LabeledTreatment;
  /** The parsed mini-terminal lines (bead variant — the last 3–6). */
  lines: readonly StreamLine[];
  cursor: boolean;
  reconnected: boolean;
  /** Question/Blocked → the §17.1 amber attention tint on the stream. */
  attention: boolean;
  worktree: string | null;
  age: string;
  cost: LabeledTreatment;
  /** The conflict-resolver tag — `null` when no merge is in flight. */
  mergeTag: LabeledTreatment | null;
};

export type BeadCardProps = BeadCardVM & { className?: string };

export function BeadCard({
  title,
  stateTreatment,
  status,
  lines,
  cursor,
  reconnected,
  attention,
  worktree,
  age,
  cost,
  mergeTag,
  className,
}: BeadCardProps) {
  return (
    <Card className={cn("flex w-full flex-col gap-2", className)}>
      <header className="flex items-center gap-2">
        <Dot treatment={stateTreatment} />
        <Text variant="cardTitle" truncate className="min-w-0 flex-1">
          {title}
        </Text>
        <StatusChip label={status.label} tone={treatmentToTone(status.treatment)} />
        {mergeTag !== null && (
          <StatusChip label={mergeTag.label} tone={treatmentToTone(mergeTag.treatment)} />
        )}
      </header>

      <TerminalStream
        variant="bead"
        lines={lines}
        cursor={cursor}
        reconnected={reconnected}
        tone={attention ? "attention" : "default"}
        topFade
      />

      <footer className="flex items-center gap-4">
        {worktree !== null && <MetricCell label="worktree" value={worktree} mono />}
        <MetricCell label="age" value={age} mono />
        <MetricCell label="cost" value={cost.label} treatment={cost.treatment} mono />
      </footer>
    </Card>
  );
}
