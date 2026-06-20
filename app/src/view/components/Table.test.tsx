// @vitest-environment jsdom
//
// `Table` carries `table`/`row`/`columnheader`/`cell` roles (a real `<table>`),
// renders an empty state when there are no rows, and is props-only.

import { render, screen } from "@testing-library/react";
import { axe } from "jest-axe";
import { describe, expect, it } from "vitest";

import { Table, type TableColumn } from "./Table";

type Row = { goal: string; cost: string };
const COLUMNS: TableColumn<Row>[] = [
  { key: "goal", header: "Goal", cell: (r) => r.goal },
  { key: "cost", header: "Cost", align: "right", cell: (r) => r.cost },
];
const ROWS: Row[] = [
  { goal: "rate-limiting", cost: "$4.10" },
  { goal: "auth", cost: "$1.90" },
];

describe("Table — seam-separated rows", () => {
  it("renders a table with column headers and one row per datum", () => {
    render(<Table caption="Goals" columns={COLUMNS} rows={ROWS} getRowKey={(r) => r.goal} />);
    expect(screen.getByRole("table", { name: "Goals" })).toBeDefined();
    expect(screen.getAllByRole("columnheader")).toHaveLength(2);
    // 1 header row + 2 body rows.
    expect(screen.getAllByRole("row")).toHaveLength(3);
    expect(screen.getByRole("cell", { name: "rate-limiting" })).toBeDefined();
  });

  it("renders the empty state when there are no rows", () => {
    render(<Table caption="Goals" columns={COLUMNS} rows={[]} getRowKey={(r) => r.goal} empty="No goals yet" />);
    expect(screen.getByText("No goals yet")).toBeDefined();
  });

  it("has no axe violations", async () => {
    const { container } = render(<Table caption="Goals" columns={COLUMNS} rows={ROWS} getRowKey={(r) => r.goal} />);
    expect(await axe(container)).toHaveNoViolations();
  });
});
