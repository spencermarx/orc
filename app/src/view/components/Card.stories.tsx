import type { Meta, StoryObj } from "@storybook/react";

import { Card } from "./Card";
import { StatusChip } from "./StatusChip";

const meta = {
  title: "View/Atoms/Card",
  component: Card,
} satisfies Meta<typeof Card>;
export default meta;

type Story = StoryObj<typeof meta>;

export const Default: Story = {
  args: {
    children: (
      <div className="flex flex-col gap-2">
        <span className="text-card-title text-ink">auth: add token handshake</span>
        <span className="text-meta text-ink-tertiary">feat/auth-handshake</span>
      </div>
    ),
  },
};

export const WithChip: Story = {
  args: {
    children: (
      <div className="flex items-center justify-between gap-2">
        <span className="text-card-title text-ink">store: outbox projection</span>
        <StatusChip label="Reviewing · R2" tone="info" />
      </div>
    ),
  },
};
