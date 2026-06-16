import type { Meta, StoryObj } from "@storybook/react";

import { DesktopShell } from "./DesktopShell";
import { makeChrome } from "./__fixtures__/chrome";

// The 3-zone desktop shell (ADR-009): sidebar / top-bar + main / dock slot. Sized to a
// fixed desktop frame so the visual-regression baseline is deterministic.
const meta = {
  title: "View/Shell/DesktopShell",
  component: DesktopShell,
  parameters: { layout: "fullscreen", viewport: { defaultViewport: "desktop" } },
  decorators: [
    (Story) => (
      <div className="h-[640px] w-[1024px] overflow-hidden rounded-panel border border-seam">
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof DesktopShell>;
export default meta;

type Story = StoryObj<typeof meta>;

export const Default: Story = {
  args: makeChrome(),
};

export const CollapsedSidebar: Story = {
  args: makeChrome({ sidebarCollapsed: true }),
};

export const DockClosed: Story = {
  args: makeChrome({ dockOpen: false }),
};
