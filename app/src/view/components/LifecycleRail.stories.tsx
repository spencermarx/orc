import type { Meta, StoryObj } from "@storybook/react";
import type { LifecyclePhase } from "@orc/protocol";

import { railNodeStates } from "../../domain";
import { LifecycleRail } from "./LifecycleRail";

// Data-driven over `railNodeStates` — the rail renders whatever ordered phases it
// is handed (done/active/pending), never a hard-coded count.
const meta = {
  title: "View/LifecycleRail",
  component: LifecycleRail,
} satisfies Meta<typeof LifecycleRail>;
export default meta;

type Story = StoryObj<typeof meta>;

const FULL: readonly LifecyclePhase[] = [
  "Investigate",
  "Plan",
  "Build",
  "Review",
  "Deliver",
];

export const Building: Story = { args: { nodes: railNodeStates(FULL, "Build") } };
export const Investigating: Story = { args: { nodes: railNodeStates(FULL, "Investigate") } };
export const Delivering: Story = { args: { nodes: railNodeStates(FULL, "Deliver") } };

// A shorter, differently-configured rail — proves it is not a fixed 8-phase count.
export const ShortRail: Story = {
  args: { nodes: railNodeStates(["Plan", "Build", "Deliver"], "Build") },
};
