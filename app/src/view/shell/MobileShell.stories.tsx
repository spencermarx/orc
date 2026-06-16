import type { Meta, StoryObj } from "@storybook/react";

import { MobileShell } from "./MobileShell";
import { makeChrome } from "./__fixtures__/chrome";

// The §29 mobile shell (ADR-009, day-one): top app bar / scroll region / conversation
// bar / bottom tabs. Sized to a fixed phone frame for a deterministic VR baseline.
const meta = {
  title: "View/Shell/MobileShell",
  component: MobileShell,
  parameters: { layout: "fullscreen", viewport: { defaultViewport: "mobile" } },
  decorators: [
    (Story) => (
      <div className="h-[740px] w-[360px] overflow-hidden rounded-panel border border-seam">
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof MobileShell>;
export default meta;

type Story = StoryObj<typeof meta>;

export const Default: Story = {
  args: makeChrome(),
};

export const DockClosed: Story = {
  args: makeChrome({ dockOpen: false }),
};
