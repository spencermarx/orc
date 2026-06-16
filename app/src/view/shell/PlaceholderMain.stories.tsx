import type { Meta, StoryObj } from "@storybook/react";

import { PlaceholderMain } from "./PlaceholderMain";

// The route-main skeleton every node renders in 4a (the Phase-5 screens fill it).
const meta = {
  title: "View/Shell/PlaceholderMain",
  component: PlaceholderMain,
  decorators: [
    (Story) => (
      <div className="h-[280px] w-[640px]">
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof PlaceholderMain>;
export default meta;

type Story = StoryObj<typeof meta>;

export const Session: Story = {
  args: {
    title: "Session",
    id: "lexer",
    detail: "The bead's live agent session — transcript + Composer (live in change 4b).",
  },
};

export const Hub: Story = {
  args: {
    title: "Hub",
    detail: "The workspace overview — fleet vitals, live agents, and what needs you.",
  },
};
