import type { Meta, StoryObj } from "@storybook/react";
import { fn } from "@storybook/test";

import { Button } from "./Button";

// Buttons separate by elevation + seam (no saturated fill, no glow). `primary` is
// the single green role-door action; everything else is token-neutral.
const meta = {
  title: "View/Atoms/Button",
  component: Button,
  args: { onPress: fn(), children: "Send" },
} satisfies Meta<typeof Button>;
export default meta;

type Story = StoryObj<typeof meta>;

export const Neutral: Story = { args: { tone: "neutral", children: "Send" } };
export const Quiet: Story = { args: { tone: "quiet", children: "Cancel" } };
export const Danger: Story = { args: { tone: "danger", children: "Stop" } };
export const Primary: Story = { args: { tone: "primary", children: "Approve" } };

export const ToneMatrix: Story = {
  render: () => (
    <div className="flex gap-2">
      <Button tone="neutral">Send</Button>
      <Button tone="quiet">Cancel</Button>
      <Button tone="danger">Stop</Button>
      <Button tone="primary">Approve</Button>
    </div>
  ),
};
