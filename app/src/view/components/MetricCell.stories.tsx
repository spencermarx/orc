import type { Meta, StoryObj } from "@storybook/react";
import type { CostFigure, Harness } from "@orc/protocol";

import { costFigureLabel } from "../../domain";
import { MetricCell } from "./MetricCell";

const meta = {
  title: "View/Atoms/MetricCell",
  component: MetricCell,
} satisfies Meta<typeof MetricCell>;
export default meta;

type Story = StoryObj<typeof meta>;

function cost(figure: CostFigure, harness: Harness) {
  const { label, treatment } = costFigureLabel(figure, harness);
  return { label: "session cost", value: label, treatment, mono: true };
}

// A true Hub stat number — the one place the 14px hero size is warranted.
export const Count: Story = { args: { label: "agents", value: "3", mono: true, hero: true } };

// Cost honesty — Known / Estimated / Unavailable (the last names the harness, never $0).
export const CostKnown: Story = { args: cost({ availability: "Known", cost_usd: 1.24, tokens: 100n }, "Claude") };
export const CostEstimated: Story = {
  args: cost({ availability: "Estimated", cost_usd: 0.5, tokens: 50n }, "OpenCode"),
};
export const CostUnavailable: Story = { args: cost({ availability: "Unavailable" }, "Fake") };

export const CostHonestyMatrix: Story = {
  args: { label: "x", value: "y" },
  render: () => (
    <div className="flex gap-8">
      <MetricCell {...cost({ availability: "Known", cost_usd: 1.24, tokens: 100n }, "Claude")} />
      <MetricCell {...cost({ availability: "Estimated", cost_usd: 0.5, tokens: 50n }, "OpenCode")} />
      <MetricCell {...cost({ availability: "Unavailable" }, "Fake")} />
    </div>
  ),
};
