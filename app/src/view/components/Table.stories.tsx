import type { Meta, StoryObj } from "@storybook/react";

import { Table, type TableColumn } from "./Table";
import { Text } from "./Text";

// Seam-separated rows (no hard dividers). The matrix commits empty/with-header/dense
// + a center-aligned column (the full `ColumnAlign` axis: left/right/center).
type GoalRow = { goal: string; status: string; cost: string };

const COLUMNS: TableColumn<GoalRow>[] = [
  { key: "goal", header: "Goal", cell: (r) => <Text variant="body" className="font-mono">{r.goal}</Text> },
  { key: "status", header: "Status", align: "center", cell: (r) => r.status },
  { key: "cost", header: "Cost", align: "right", cell: (r) => <span className="font-mono">{r.cost}</span> },
];

const ROWS: GoalRow[] = [
  { goal: "rate-limiting", status: "Done", cost: "$4.10" },
  { goal: "auth-refactor", status: "Building", cost: "$1.90" },
  { goal: "telemetry", status: "Review", cost: "$0.80" },
];

const meta = {
  title: "View/Data/Table",
  component: Table,
  parameters: { layout: "padded" },
} satisfies Meta<typeof Table>;
export default meta;

// `Table` is generic, so the typed-args path infers `unknown`; the stories are
// render-only over typed fixtures, so a loose StoryObj is correct here.
type Story = StoryObj;

export const WithHeader: Story = {
  render: () => (
    <Table caption="Goal history" columns={COLUMNS} rows={ROWS.slice(0, 2)} getRowKey={(r) => r.goal} />
  ),
};

export const Dense: Story = {
  render: () => (
    <Table
      caption="Goal history"
      columns={COLUMNS}
      rows={[...ROWS, ...ROWS.map((r) => ({ ...r, goal: `${r.goal}-2` }))]}
      getRowKey={(r) => r.goal}
    />
  ),
};

export const Empty: Story = {
  render: () => (
    <Table caption="Goal history" columns={COLUMNS} rows={[]} getRowKey={(r) => r.goal} empty="No goals yet" />
  ),
};
