import type { Meta, StoryObj } from "@storybook/react";

import { runStateToTreatment } from "../../domain";
import { Dot } from "./Dot";

const meta = {
  title: "View/Atoms/Dot",
  component: Dot,
} satisfies Meta<typeof Dot>;
export default meta;

type Story = StoryObj<typeof meta>;

export const Idle: Story = { args: { treatment: "state-idle", label: "idle" } };
export const Working: Story = { args: { treatment: "state-working", label: "working" } };
export const Awaiting: Story = { args: { treatment: "state-awaiting", label: "awaiting" } };
export const Stalled: Story = { args: { treatment: "state-stalled", label: "stalled" } };
export const Dead: Story = { args: { treatment: "state-dead", label: "dead" } };

// The RunState matrix — proves every liveness role survives distinctly (Stalled ≠ Dead).
export const RunStateMatrix: Story = {
  args: { treatment: "state-idle" },
  render: () => (
    <div className="flex items-center gap-4">
      {(["Idle", "Working", "Awaiting", "Stalled", "Dead"] as const).map((run) => (
        <span key={run} className="flex items-center gap-1.5 text-meta text-ink-secondary">
          <Dot treatment={runStateToTreatment(run)} label={run} />
          {run}
        </span>
      ))}
    </div>
  ),
};
