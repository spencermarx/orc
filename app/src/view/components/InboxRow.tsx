// `InboxRow` — a single inbox entry: the lead Lucide glyph (from the exhaustive
// `conditionGlyph` map), the KIND label, the entry title, and the severity color
// (`needs-you` / `FYI` / `ack`). The domain decides the severity + its color role
// (`inboxSeverity` / `inboxSeverityTreatment`); the row is told them as props —
// it never derives them. A `needs-you` row carries a lead nub; an `ack` row is
// muted. Interactive (a real `<button>`) only when `onSelect` is given.

import type { ConditionKind } from "@orc/protocol";

import { cn } from "../cn";
import { conditionGlyph } from "../glyphs";
import { roleClasses } from "../roles";
import type { InboxSeverity, Treatment } from "../../domain";
import { Dot } from "./Dot";
import { Icon } from "./Icon";
import { Text } from "./Text";

export type InboxRowProps = {
  kind: ConditionKind;
  title: string;
  severity: InboxSeverity;
  /** The severity color role (from `inboxSeverityTreatment`). */
  treatment: Treatment;
  selected?: boolean;
  onSelect?: () => void;
  className?: string;
};

/** "PlanReview" → "Plan Review" — the KIND label (the eyebrow role upper-cases it). */
function kindLabel(kind: ConditionKind): string {
  return kind.replace(/([a-z])([A-Z])/g, "$1 $2");
}

export function InboxRow({
  kind,
  title,
  severity,
  treatment,
  selected,
  onSelect,
  className,
}: InboxRowProps) {
  const role = roleClasses(treatment);
  const content = (
    <>
      <Icon icon={conditionGlyph(kind)} className={role.text} />
      <span className="flex min-w-0 flex-col gap-0.5 text-left">
        <Text variant="eyebrow">{kindLabel(kind)}</Text>
        <Text variant="decision" treatment={severity === "Ack" ? "ink-secondary" : "ink"} truncate>
          {title}
        </Text>
      </span>
      {severity === "NeedsYou" && <Dot treatment={treatment} className="ml-auto" label="needs you" />}
    </>
  );

  const shell = cn(
    "flex w-full items-center gap-3 rounded-input px-2.5 py-2.5",
    selected && "bg-surface-raised",
    className,
  );

  if (onSelect) {
    return (
      <button
        type="button"
        onClick={onSelect}
        aria-current={selected ? "true" : undefined}
        className={cn(
          shell,
          "text-left transition-colors hover:bg-surface-raised outline-none focus-visible:ring-2 focus-visible:ring-ring-focus",
        )}
      >
        {content}
      </button>
    );
  }
  return <div className={shell}>{content}</div>;
}
