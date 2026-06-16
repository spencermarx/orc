import type { Meta, StoryObj } from "@storybook/react";
import type { DomainStatus } from "@orc/protocol";

import { statusToChip } from "../../domain";
import { treatmentToTone } from "../roles";
import { StatusChip } from "./StatusChip";

// The story buckets a domain `Treatment` → `ChipTone` via `treatmentToTone` (a
// domain/view value call legal in a story); the primitive itself only ever sees
// the green-free `tone`. No saturated pill is representable.
const meta = {
  title: "View/Atoms/StatusChip",
  component: StatusChip,
} satisfies Meta<typeof StatusChip>;
export default meta;

type Story = StoryObj<typeof meta>;

function chip(status: DomainStatus) {
  const { label, treatment } = statusToChip(status);
  return { label, tone: treatmentToTone(treatment) };
}

export const Info: Story = { args: chip({ status: "Reviewing", round: 2 }) };
export const Attention: Story = { args: chip({ status: "Question" }) };
export const Danger: Story = { args: chip({ status: "Blocked" }) };
export const Neutral: Story = { args: chip({ status: "Pending" }) };

// Every DomainStatus chip — incl. the round-bearing "REVIEWING · R2".
const STATUSES: readonly DomainStatus[] = [
  { status: "Building" },
  { status: "Reviewing", round: 2 },
  { status: "Question" },
  { status: "Blocked" },
  { status: "Resolving" },
  { status: "Pending" },
  { status: "Paused" },
  { status: "Done" },
];

export const StatusMatrix: Story = {
  args: chip({ status: "Building" }),
  render: () => (
    <div className="flex flex-wrap gap-2">
      {STATUSES.map((s) => {
        const c = chip(s);
        return <StatusChip key={c.label} label={c.label} tone={c.tone} />;
      })}
    </div>
  ),
};
