import type { Meta, StoryObj } from "@storybook/react";

import { costRollupLabel } from "../../domain";
import { CostRollupPill } from "./CostRollupPill";

// The three §27 availability arms (Known / Estimated / Unavailable) — never `$0`.
const known = costRollupLabel({ availability: "Known", cost_usd: 12, tokens: 640_000n });
const estimated = costRollupLabel({ availability: "Estimated", cost_usd: 3.4, tokens: 48_000n });
const unavailable = costRollupLabel({ availability: "Unavailable" });

const meta = {
  title: "View/Project/CostRollupPill",
  component: CostRollupPill,
  parameters: { layout: "padded" },
} satisfies Meta<typeof CostRollupPill>;
export default meta;

type Story = StoryObj;

export const Availability: Story = {
  render: () => (
    <div className="flex flex-col items-start gap-2">
      <CostRollupPill label={known.label} treatment={known.treatment} label_a11y="Project cost" />
      <CostRollupPill label={estimated.label} treatment={estimated.treatment} label_a11y="Project cost" />
      <CostRollupPill label={unavailable.label} treatment={unavailable.treatment} label_a11y="Project cost" />
    </div>
  ),
};
