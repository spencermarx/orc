import type { Meta, StoryObj } from "@storybook/react";

import type { GoalActivityRow } from "../../domain";
import { ActivityFeed } from "./ActivityFeed";

const MIXED: GoalActivityRow[] = [
  { id: "1", text: "Review · Approved (R2)", treatment: "status-reviewing", glyph: "progress" },
  { id: "2", text: "Plan gate released", treatment: "status-done", glyph: "done" },
  { id: "3", text: "Blocked raised", treatment: "cond-needs-you", glyph: "attention" },
  { id: "4", text: "Bead status building", treatment: "status-building", glyph: "progress" },
  { id: "5", text: "Daemon ready", treatment: "ink-tertiary", glyph: "pending" },
];

const meta = {
  title: "View/Project/ActivityFeed",
  component: ActivityFeed,
  parameters: { layout: "padded" },
} satisfies Meta<typeof ActivityFeed>;
export default meta;

type Story = StoryObj;

export const MixedGlyphs: Story = {
  render: () => (
    <div className="w-72">
      <ActivityFeed rows={MIXED} />
    </div>
  ),
};

export const Empty: Story = {
  render: () => (
    <div className="w-72">
      <ActivityFeed rows={[]} />
    </div>
  ),
};
