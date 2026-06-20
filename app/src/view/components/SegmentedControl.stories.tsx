import type { Meta, StoryObj } from "@storybook/react";
import { expect, userEvent, within } from "@storybook/test";
import { useState } from "react";

import { SegmentedControl, type SegmentedControlProps } from "./SegmentedControl";

// `SegmentedControl` swaps a VALUE (a `radiogroup`) — distinct from `Tabs`, which
// swaps a panel. The story-state matrix covers default/selected/keyboard-focus/
// disabled + both sizes, each a committed VR baseline.
const SESSION = [
  { value: "engineer", label: "Engineer" },
  { value: "reviewer", label: "Reviewer" },
  { value: "split", label: "Split" },
] as const;

/** Controlled harness — Storybook owns the value so selection is interactive. */
function Demo({ initial, ...rest }: Omit<SegmentedControlProps, "value" | "onChange"> & { initial: string }) {
  const [value, setValue] = useState(initial);
  return <SegmentedControl {...rest} value={value} onChange={setValue} />;
}

const meta = {
  title: "View/Controls/SegmentedControl",
  component: SegmentedControl,
  // Defaults satisfy the required-prop types; the stateful stories `render` their own.
  args: { options: SESSION, value: "engineer", onChange: () => undefined, label: "Session mode" },
  parameters: { layout: "padded" },
} satisfies Meta<typeof SegmentedControl>;
export default meta;

type Story = StoryObj<typeof meta>;

export const Default: Story = {
  render: () => <Demo label="Session mode" options={SESSION} initial="engineer" />,
};

export const Selected: Story = {
  render: () => <Demo label="Session mode" options={SESSION} initial="split" />,
};

export const Disabled: Story = {
  render: () => <Demo label="Session mode" options={SESSION} initial="reviewer" disabled />,
};

export const SmallSize: Story = {
  render: () => (
    <Demo
      label="Plan face"
      size="sm"
      options={[
        { value: "bento", label: "Bento" },
        { value: "graph", label: "Graph" },
      ]}
      initial="bento"
    />
  ),
};

// Keyboard focus — Tab into the group so the React-Aria focus ring renders for the
// VR baseline (`isFocusVisible` is keyboard-only, so a `play` Tab is required).
export const KeyboardFocus: Story = {
  render: () => <Demo label="Session mode" options={SESSION} initial="engineer" />,
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.tab();
    await expect(canvas.getByRole("radiogroup")).toBeInTheDocument();
  },
};
