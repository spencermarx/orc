import type { Meta, StoryObj } from "@storybook/react";

import { LiveNub } from "./LiveNub";

// `LiveNub` is one of the few green role-doors. The pulsing halo is frozen in the
// snapshot run (the `data-snapshot` layer); this is the static baseline.
const meta = {
  title: "View/Atoms/LiveNub",
  component: LiveNub,
} satisfies Meta<typeof LiveNub>;
export default meta;

type Story = StoryObj<typeof meta>;

export const Live: Story = {};

export const InContext: Story = {
  render: () => (
    <span className="flex items-center gap-2 text-meta text-ink-secondary">
      <LiveNub />
      Engineer · live
    </span>
  ),
};
