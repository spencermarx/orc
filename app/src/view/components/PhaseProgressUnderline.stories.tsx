import type { Meta, StoryObj } from "@storybook/react";

import { PhaseProgressUnderline } from "./PhaseProgressUnderline";

// The matrix: 0 / partial / full done × the goal-state colors (building / reviewing /
// blocked / paused). 8 bars (the lifecycle length).
const meta = {
  title: "View/Project/PhaseProgressUnderline",
  component: PhaseProgressUnderline,
  parameters: { layout: "padded" },
} satisfies Meta<typeof PhaseProgressUnderline>;
export default meta;

type Story = StoryObj;

export const Matrix: Story = {
  render: () => (
    <div className="flex w-64 flex-col gap-3">
      <PhaseProgressUnderline total={8} done={0} treatment="status-building" />
      <PhaseProgressUnderline total={8} done={3} treatment="status-building" />
      <PhaseProgressUnderline total={8} done={6} treatment="status-reviewing" />
      <PhaseProgressUnderline total={8} done={8} treatment="status-done" />
      <PhaseProgressUnderline total={8} done={4} treatment="status-blocked" />
      <PhaseProgressUnderline total={8} done={2} treatment="status-paused" />
    </div>
  ),
};
