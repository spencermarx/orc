import type { Meta, StoryObj } from "@storybook/react";

import { TurnEntry } from "./TurnEntry";

// A transcript turn as a terminal entry — never a chat bubble/avatar. "You · took
// over" is a derived tag (not a Composer arm).
const meta = {
  title: "View/TurnEntry",
  component: TurnEntry,
  decorators: [(Story) => <div className="w-[34rem]">{Story()}</div>],
} satisfies Meta<typeof TurnEntry>;
export default meta;

type Story = StoryObj<typeof meta>;

export const You: Story = { args: { author: "you", text: "Add a token handshake to the gateway." } };
export const Agent: Story = {
  args: { author: "agent", label: "Engineer", text: "Reading gateway/transport.ts — proposing a nonce check." },
};
export const System: Story = { args: { author: "system", text: "Run relaunched after a stall." } };
export const TookOver: Story = {
  args: { author: "you", tookOver: true, text: "Stopping here — I'll finish this by hand." },
};

export const Transcript: Story = {
  args: { author: "you", text: "" },
  render: () => (
    <div className="flex flex-col divide-y divide-seam">
      <TurnEntry author="you" text="Add a token handshake to the gateway." />
      <TurnEntry author="agent" label="Engineer" text="Proposing a nonce check in transport.ts." />
      <TurnEntry author="you" tookOver text="Stopping here — I'll finish this by hand." />
    </div>
  ),
};
