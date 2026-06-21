// `GoalHistoryTable` — the §13 completed-goal history, built on the change-(1) `Table`
// primitive (seam-separated rows). Columns: **Type** (the goal outcome — Delivered /
// Abandoned) · **Goal** (name) · **Result** (`merged · PR#412` in success tone /
// `abandoned` muted) · **Cost** (the snapshot spend) · **When**. Desktop only (the
// mobile Project surface omits it, per §29.9) — the route main decides placement.
//
// Props-only: it is fed pre-resolved `GoalHistoryRowVM`s (the domain resolved every
// label + treatment); the cell renderers only place them.

import type { Treatment } from "../../domain";
import type { TableColumn } from "./Table";
import { Table } from "./Table";
import { Text } from "./Text";

export type GoalHistoryRowVM = {
  readonly goalId: string;
  /** The outcome discriminant (Delivered / Abandoned). */
  readonly type: string;
  readonly name: string;
  /** "merged · PR#412" (success) or "abandoned" (muted) — pre-resolved. */
  readonly result: { readonly label: string; readonly treatment: Treatment };
  /** The completion-snapshot spend (honest availability union). */
  readonly cost: { readonly label: string; readonly treatment: Treatment };
  /** A compact relative completion time. */
  readonly when: string;
};

const COLUMNS: readonly TableColumn<GoalHistoryRowVM>[] = [
  { key: "type", header: "Type", cell: (r) => <Text variant="body">{r.type}</Text> },
  {
    key: "goal",
    header: "Goal",
    cell: (r) => (
      <Text variant="body" truncate className="font-mono">
        {r.name}
      </Text>
    ),
  },
  {
    key: "result",
    header: "Result",
    cell: (r) => (
      <Text variant="body" treatment={r.result.treatment}>
        {r.result.label}
      </Text>
    ),
  },
  {
    key: "cost",
    header: "Cost",
    align: "right",
    cell: (r) => (
      <Text variant="body" treatment={r.cost.treatment} className="font-mono">
        {r.cost.label}
      </Text>
    ),
  },
  {
    key: "when",
    header: "When",
    align: "right",
    cell: (r) => (
      <Text variant="body" className="font-mono">
        {r.when}
      </Text>
    ),
  },
];

export type GoalHistoryTableProps = {
  readonly rows: readonly GoalHistoryRowVM[];
  readonly className?: string;
};

export function GoalHistoryTable({ rows, className }: GoalHistoryTableProps) {
  return (
    <Table
      caption="Goal history"
      columns={COLUMNS}
      rows={rows}
      getRowKey={(r) => r.goalId}
      empty="No completed goals yet"
      className={className}
    />
  );
}
