// @vitest-environment jsdom
//
// The Project §13 molecules are props-only: given a resolved VM each renders its
// content with no gateway/hook import. This is the jsdom render + axe lane (the
// Storybook test-runner runs the pixel VR + axe in a real browser too).

import { render, screen } from "@testing-library/react";
import { axe } from "jest-axe";
import { describe, expect, it } from "vitest";

import { costRollupLabel, type GoalActivityRow } from "../../domain";
import { ActivityFeed } from "./ActivityFeed";
import { CostRollupPill } from "./CostRollupPill";
import { GoalCard, type GoalCardVM } from "./GoalCard";
import { GoalHistoryTable, type GoalHistoryRowVM } from "./GoalHistoryTable";
import { PhaseProgressUnderline } from "./PhaseProgressUnderline";

const ACTIVITY: GoalActivityRow[] = [
  { id: "1", text: "Bead status building", treatment: "status-building", glyph: "progress" },
  { id: "2", text: "Plan gate released", treatment: "status-done", glyph: "done" },
];

const goalVM = (over: Partial<GoalCardVM> = {}): GoalCardVM => ({
  goalId: "g1",
  name: "Incremental ANSI parser",
  branch: "feat/parser-incremental",
  variant: "active",
  edgeTreatment: null,
  dotTreatment: "state-working",
  status: { label: "Building", treatment: "status-building" },
  phase: { total: 8, done: 4, treatment: "status-building" },
  activity: ACTIVITY,
  footer: { beads: 4, live: 1, cost: { label: "$5.20 · 84k tok", treatment: "cost-known" }, age: "2h" },
  ...over,
});

const HISTORY: GoalHistoryRowVM[] = [
  {
    goalId: "g1",
    type: "Delivered",
    name: "rate-limiting",
    result: { label: "merged · PR-412", treatment: "status-done" },
    cost: { label: "$4.10 · 60k tok", treatment: "cost-known" },
    when: "3d",
  },
];

describe("PhaseProgressUnderline", () => {
  it("describes its progress for the a11y tree", () => {
    render(<PhaseProgressUnderline total={8} done={3} treatment="status-building" />);
    expect(screen.getByRole("img", { name: "3 of 8 phases" })).toBeDefined();
  });
});

describe("ActivityFeed", () => {
  it("renders rows, and the honest empty copy when cold", () => {
    const { rerender, container } = render(<ActivityFeed rows={ACTIVITY} />);
    expect(screen.getByText("Bead status building")).toBeDefined();
    rerender(<ActivityFeed rows={[]} />);
    expect(screen.getByText("No recent activity yet")).toBeDefined();
    return expect(axe(container)).resolves.toHaveNoViolations();
  });
});

describe("CostRollupPill", () => {
  it("renders 'cost unavailable' muted, never $0", () => {
    const u = costRollupLabel({ availability: "Unavailable" });
    render(<CostRollupPill label={u.label} treatment={u.treatment} label_a11y="Project cost" />);
    expect(screen.getByText("cost unavailable")).toBeDefined();
    expect(screen.queryByText("$0")).toBeNull();
    expect(screen.queryByText("$0.00")).toBeNull();
  });
});

describe("GoalCard", () => {
  it("renders the name, branch, colored state, feed, and footer", () => {
    render(<GoalCard {...goalVM()} />);
    expect(screen.getByText("Incremental ANSI parser")).toBeDefined();
    expect(screen.getByText("feat/parser-incremental")).toBeDefined();
    expect(screen.getByText("Building")).toBeDefined();
    expect(screen.getByText("4 beads")).toBeDefined();
    expect(screen.getByText("$5.20 · 84k tok")).toBeDefined();
  });

  it("renders the paused variant with its honest unavailable cost", () => {
    render(
      <GoalCard
        {...goalVM({
          variant: "paused",
          status: { label: "Paused", treatment: "status-paused" },
          footer: { beads: 2, live: 0, cost: { label: "cost unavailable", treatment: "cost-unavailable" }, age: "1d" },
        })}
      />,
    );
    expect(screen.getByText("Paused")).toBeDefined();
    expect(screen.getByText("cost unavailable")).toBeDefined();
  });

  it("has no axe violations", async () => {
    const { container } = render(<GoalCard {...goalVM()} />);
    expect(await axe(container)).toHaveNoViolations();
  });
});

describe("GoalHistoryTable", () => {
  it("renders rows via the Table primitive and an honest empty state", () => {
    const { rerender } = render(<GoalHistoryTable rows={HISTORY} />);
    expect(screen.getByText("rate-limiting")).toBeDefined();
    expect(screen.getByText("merged · PR-412")).toBeDefined();
    rerender(<GoalHistoryTable rows={[]} />);
    expect(screen.getByText("No completed goals yet")).toBeDefined();
  });

  it("has no axe violations", async () => {
    const { container } = render(<GoalHistoryTable rows={HISTORY} />);
    expect(await axe(container)).toHaveNoViolations();
  });
});
