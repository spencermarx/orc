import type { Meta, StoryObj } from "@storybook/react";
import type { ConditionCause, ConditionKind } from "@orc/protocol";

import { inboxSeverity, inboxSeverityTreatment } from "../../domain";
import { InboxRow } from "./InboxRow";

const meta = {
  title: "View/InboxRow",
  component: InboxRow,
} satisfies Meta<typeof InboxRow>;
export default meta;

type Story = StoryObj<typeof meta>;

function row(kind: ConditionKind, title: string, cause: ConditionCause | null = null) {
  const severity = inboxSeverity(kind, cause);
  return { kind, title, severity, treatment: inboxSeverityTreatment(severity) };
}

export const NeedsYou: Story = { args: row("PlanReview", "Approve the plan for auth-handshake") };
export const Fyi: Story = { args: row("BudgetAlert", "Project is at 80% of its budget cap") };
export const Ack: Story = { args: row("GoalComplete", "Goal delivered: token handshake") };
export const Selected: Story = { args: { ...row("Question", "Which DB driver?"), selected: true } };

// The full glyph matrix — one Lucide lead glyph per ConditionKind.
const KINDS: ReadonlyArray<[ConditionKind, string]> = [
  ["PlanReview", "Approve the plan"],
  ["Question", "Which DB driver?"],
  ["Blocked", "Build blocked on a conflict"],
  ["GoalReview", "Review the delivered goal"],
  ["Delivery", "Ready to merge"],
  ["Escalation", "Reviewer escalated after max rounds"],
  ["PlanInvalidated", "The plan was invalidated"],
  ["Capacity", "Fleet at capacity"],
  ["GoalComplete", "Goal complete"],
  ["BudgetAlert", "Budget at 80%"],
];

export const GlyphMatrix: Story = {
  args: row("PlanReview", "Approve the plan"),
  render: () => (
    <ul className="flex w-96 flex-col gap-0.5">
      {KINDS.map(([kind, title]) => (
        <li key={kind}>
          <InboxRow {...row(kind, title)} />
        </li>
      ))}
    </ul>
  ),
};
