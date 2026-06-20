import type { Meta, StoryObj } from "@storybook/react";
import { expect, userEvent, within } from "@storybook/test";

import { buttonVariants } from "./Button";
import { Popover } from "./Popover";
import { Text } from "./Text";

// `Popover` is non-modal + dismiss-on-outside. The matrix commits a closed baseline
// and open baselines per placement (the open ones use a `play` to click the
// trigger, since the popover mounts only when open).
const meta = {
  title: "View/Overlays/Popover",
  component: Popover,
  args: { label: "Autonomy menu", trigger: null, children: null },
  parameters: { layout: "padded" },
} satisfies Meta<typeof Popover>;
export default meta;

type Story = StoryObj<typeof meta>;

const body = (
  <div className="flex flex-col gap-1">
    <Text variant="body" treatment="ink-secondary">
      Ask before each action
    </Text>
    <Text variant="body" treatment="ink-secondary">
      Auto until done
    </Text>
  </div>
);

// Style the FOCUSABLE trigger button via `triggerClassName` (not by decorating the
// `trigger` content) so the focus ring lands on the right element — the contract the
// `Popover` JSDoc documents. These stories are the discoverable usage example.
const triggerClassName = buttonVariants({ tone: "neutral" });

export const Closed: Story = {
  render: () => (
    <Popover label="Autonomy menu" trigger="Autonomy" triggerClassName={triggerClassName}>
      {body}
    </Popover>
  ),
};

export const OpenBottom: Story = {
  render: () => (
    <Popover label="Autonomy menu" placement="bottom" trigger="Autonomy" triggerClassName={triggerClassName}>
      {body}
    </Popover>
  ),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.click(canvas.getByRole("button", { name: "Autonomy menu" }));
    await expect(await within(document.body).findByText("Auto until done")).toBeInTheDocument();
  },
};

export const OpenTop: Story = {
  render: () => (
    <div className="pt-40">
      <Popover label="Autonomy menu" placement="top" trigger="Autonomy" triggerClassName={triggerClassName}>
        {body}
      </Popover>
    </div>
  ),
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.click(canvas.getByRole("button", { name: "Autonomy menu" }));
    await expect(await within(document.body).findByText("Auto until done")).toBeInTheDocument();
  },
};
