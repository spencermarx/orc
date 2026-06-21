import type { Meta, StoryObj } from "@storybook/react";

import { GoalHistoryTable, type GoalHistoryRowVM } from "./GoalHistoryTable";

const ROWS: GoalHistoryRowVM[] = [
  {
    goalId: "g1",
    type: "Delivered",
    name: "rate-limiting",
    result: { label: "merged · PR-412", treatment: "status-done" },
    cost: { label: "$4.10 · 60k tok", treatment: "cost-known" },
    when: "3d",
  },
  {
    goalId: "g2",
    type: "Abandoned",
    name: "auth-refactor",
    result: { label: "abandoned", treatment: "ink-tertiary" },
    cost: { label: "$1.90 · 22k tok", treatment: "cost-known" },
    when: "6d",
  },
  {
    goalId: "g3",
    type: "Delivered",
    name: "telemetry",
    result: { label: "merged · PR-418", treatment: "status-done" },
    cost: { label: "cost unavailable", treatment: "cost-unavailable" },
    when: "8d",
  },
];

const meta = {
  title: "View/Project/GoalHistoryTable",
  component: GoalHistoryTable,
  parameters: { layout: "padded" },
} satisfies Meta<typeof GoalHistoryTable>;
export default meta;

type Story = StoryObj;

export const WithRows: Story = { render: () => <GoalHistoryTable rows={ROWS} /> };
export const Empty: Story = { render: () => <GoalHistoryTable rows={[]} /> };
