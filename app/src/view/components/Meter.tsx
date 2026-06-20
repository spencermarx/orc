// `Meter` — the spend-vs-cap bar, and the SINGLE audited green-discipline exception
// (§27 / P5-R10). Cost is otherwise never colored; here green→amber at the cap is
// semantically required. The fill resolves its color ONLY through the
// `roleClasses(...)` ROLE-DOOR — `roleClasses("budget-within")` (green) under cap,
// `roleClasses("budget-overcap")` (amber) at/over cap. It NEVER routes through
// `treatmentToTone` (whose `ChipTone` codomain is deliberately green-free and so
// cannot carry the within-cap green) and NEVER uses an inline amber class. A
// raw-class regression is caught by the VR baseline + the token gate.
//
// Cost honesty: when the harness emits no telemetry the Meter renders an honest
// "no telemetry · ‹harness›" — never `$0`, never a green bar.

import { cn } from "../cn";
import { roleClasses } from "../roles";
import { Text } from "./Text";

/** Spend telemetry — `null` when the harness emits none (never fabricate `$0`). */
export type MeterTelemetry = {
  /** Spend in the cap's units. */
  readonly spend: number;
  /** Formatted spend, e.g. `"$320"`. */
  readonly label: string;
};

export type MeterProps = {
  /** The cap value (the bar's 100%). */
  readonly cap: number;
  /** Formatted cap, e.g. `"$400"`. */
  readonly capLabel: string;
  /** Spend telemetry, or `null` when unavailable for this harness. */
  readonly telemetry: MeterTelemetry | null;
  /** The harness name, shown in the no-telemetry state. */
  readonly harness: string;
  /** Accessible name for the meter. */
  readonly label: string;
  readonly className?: string;
};

export function Meter({ cap, capLabel, telemetry, harness, label, className }: MeterProps) {
  // No telemetry: the honest muted state — no bar, no $0, no green.
  if (telemetry === null) {
    return (
      <div className={cn("flex items-center gap-2", className)}>
        <Text variant="meta" treatment="cost-unavailable" className="font-mono">
          no telemetry · {harness}
        </Text>
      </div>
    );
  }

  const overCap = telemetry.spend >= cap;
  const pct = Math.min(Math.max(telemetry.spend / cap, 0), 1) * 100;
  // The role-door — the ONLY place the fill color is decided.
  const fill = overCap ? roleClasses("budget-overcap") : roleClasses("budget-within");

  return (
    <div className={cn("flex items-center gap-2.5", className)}>
      <div
        role="meter"
        aria-label={label}
        aria-valuenow={Math.round(telemetry.spend)}
        aria-valuemin={0}
        aria-valuemax={Math.round(cap)}
        aria-valuetext={`${telemetry.label} of ${capLabel}`}
        className="relative h-[5px] flex-1 overflow-hidden rounded-full bg-seam-strong"
      >
        <div className={cn("absolute inset-y-0 left-0 rounded-full", fill.bg)} style={{ width: `${pct}%` }} />
      </div>
      <Text variant="meta" treatment={overCap ? "budget-overcap" : "cost-known"} className="font-mono">
        {telemetry.label}
      </Text>
    </div>
  );
}
