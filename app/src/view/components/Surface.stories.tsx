import type { Meta, StoryObj } from "@storybook/react";

import { Surface } from "./Surface";

// The elevation step scale proves "no-box-in-box": surfaces separate by elevation
// + a hairline seam, never by a heavy outline or arbitrary background.
const meta = {
  title: "View/Atoms/Surface",
  component: Surface,
} satisfies Meta<typeof Surface>;
export default meta;

type Story = StoryObj<typeof meta>;

export const Panel: Story = {
  args: {
    elevation: "panel",
    seam: "hairline",
    className: "rounded-panel p-4 text-ui text-ink",
    children: "panel",
  },
};

export const ElevationScale: Story = {
  args: { children: null },
  render: () => (
    <div className="flex flex-col gap-3">
      {(["bg", "raised", "panel", "control", "terminal"] as const).map((elevation) => (
        <Surface
          key={elevation}
          elevation={elevation}
          seam="hairline"
          className="rounded-panel p-3 text-ui text-ink-secondary"
        >
          {elevation}
        </Surface>
      ))}
    </div>
  ),
};
