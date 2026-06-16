import type { Meta, StoryObj } from "@storybook/react";

import { CommandPalette } from "./CommandPalette";

// The ⌘K palette STUB — a real focus-trapped modal; the content is Phase 5. The
// overlay is fixed-position, so the story is sized to give the backdrop a frame.
const meta = {
  title: "View/Shell/CommandPalette",
  component: CommandPalette,
  parameters: { layout: "fullscreen" },
  decorators: [
    (Story) => (
      <div className="relative h-[520px] w-[720px] overflow-hidden rounded-panel border border-seam bg-surface-bg">
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof CommandPalette>;
export default meta;

type Story = StoryObj<typeof meta>;

export const Open: Story = {
  args: { onClose: () => {} },
};
