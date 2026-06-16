// `MetricCell` — an eyebrow label over a metric value. Hierarchy is weight + color,
// not size. Used for Hub metrics and **cost honesty**: a `Known`/`Estimated`/
// `Unavailable` figure is rendered with its precise role color (cost is muted ink,
// never a status color), the value in mono (machine-truth), and `Unavailable`
// shows "no telemetry · ‹harness›" — never a fabricated $0. The container/story
// supplies the already-resolved `{label, value, treatment}` from the domain.

import { cn } from "../cn";
import type { Treatment } from "../../domain";
import { Text } from "./Text";

export type MetricCellProps = {
  label: string;
  value: string;
  /** The value's color role (e.g. a cost figure's `cost-known`/`cost-unavailable`). */
  treatment?: Treatment;
  /** Machine-truth values (cost, counts, ids) render in mono. */
  mono?: boolean;
  /** The hero (Hub stat) treatment — 14px. Default is the compact 12px value used
   *  for costs/metadata, so a fallback sentence never renders at hero size. */
  hero?: boolean;
  className?: string;
};

export function MetricCell({ label, value, treatment, mono, hero, className }: MetricCellProps) {
  return (
    <div className={cn("flex flex-col gap-1", className)}>
      <Text variant="eyebrow">{label}</Text>
      {/* Hero (Hub number) = 14px; default = the compact 12px title size. */}
      <Text variant={hero ? "metric" : "cardTitle"} treatment={treatment} className={cn(mono && "font-mono tabular-nums")}>
        {value}
      </Text>
    </div>
  );
}
