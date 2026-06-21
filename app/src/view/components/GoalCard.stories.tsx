// Every story below is axe-checked: the Storybook test-runner's `postVisit` runs
// `checkA11y` per story (the VR+axe gate), so all arms — incl. `ReviewingR1` and
// `LongContent` (S2-8) — are covered, not just the jsdom lane's representative subset.

import type { Meta, StoryObj } from "@storybook/react";

import type { GoalActivityRow } from "../../domain";
import { GoalCard, type GoalCardVM } from "./GoalCard";

const ACTIVITY: GoalActivityRow[] = [
  { id: "1", text: "Bead status building", treatment: "status-building", glyph: "progress" },
  { id: "2", text: "Plan gate released", treatment: "status-done", glyph: "done" },
];

const base: GoalCardVM = {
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
};

const meta = {
  title: "View/Project/GoalCard",
  component: GoalCard,
  parameters: { layout: "padded" },
} satisfies Meta<typeof GoalCard>;
export default meta;

type Story = StoryObj<typeof meta>;

export const Active: Story = { args: base };

export const Reviewing: Story = {
  args: {
    ...base,
    status: { label: "Reviewing · R2", treatment: "status-reviewing" },
    phase: { total: 8, done: 6, treatment: "status-reviewing" },
    dotTreatment: "state-awaiting",
  },
};

// S-9: the smallest review round (R1) — the round-bearing label at its floor.
export const ReviewingR1: Story = {
  args: {
    ...base,
    status: { label: "Reviewing · R1", treatment: "status-reviewing" },
    phase: { total: 8, done: 6, treatment: "status-reviewing" },
    dotTreatment: "state-awaiting",
  },
};

export const Blocked: Story = {
  args: {
    ...base,
    variant: "blocked",
    edgeTreatment: "status-blocked",
    status: { label: "Blocked", treatment: "status-blocked" },
    dotTreatment: "state-stalled",
    phase: { total: 8, done: 3, treatment: "status-blocked" },
  },
};

export const Paused: Story = {
  args: {
    ...base,
    variant: "paused",
    status: { label: "Paused", treatment: "status-paused" },
    dotTreatment: "state-idle",
    phase: { total: 8, done: 2, treatment: "status-paused" },
    footer: { beads: 2, live: 0, cost: { label: "cost unavailable", treatment: "cost-unavailable" }, age: "1d" },
  },
};

export const ColdFeed: Story = { args: { ...base, activity: [] } };

// S-9: long name + long branch at a narrow width — proves the header/branch truncate
// and the footer wraps rather than overflowing.
export const LongContent: Story = {
  args: {
    ...base,
    name: "Incremental ANSI parser with alt-screen repaint and bracketed-paste handling",
    branch: "feat/parser-incremental-alt-screen-repaint-bracketed-paste-and-more",
  },
  decorators: [
    (Story) => (
      <div className="w-72">
        <Story />
      </div>
    ),
  ],
};
