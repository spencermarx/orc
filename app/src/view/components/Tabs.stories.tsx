import type { Meta, StoryObj } from "@storybook/react";
import { expect, userEvent, within } from "@storybook/test";
import { useState } from "react";

import { Tabs, type TabsProps } from "./Tabs";

// `Tabs` swaps a PANEL (a `tablist`) — distinct from `SegmentedControl`, which
// swaps a value. The matrix covers default/selected/keyboard-focus, each a VR
// baseline; the panel body changes with the selected tab.
const INBOX = [
  { id: "active", label: "Active", content: <p className="text-ui text-ink-secondary">3 items awaiting you.</p> },
  { id: "history", label: "History", content: <p className="text-ui text-ink-secondary">128 resolved.</p> },
] as const;

/** Controlled harness — Storybook owns the selected tab. */
function Demo({ initial, ...rest }: Omit<TabsProps, "selected" | "onSelect"> & { initial: string }) {
  const [selected, setSelected] = useState(initial);
  return <Tabs {...rest} selected={selected} onSelect={setSelected} />;
}

const meta = {
  title: "View/Controls/Tabs",
  component: Tabs,
  args: { tabs: INBOX, selected: "active", onSelect: () => undefined, label: "Inbox view" },
  parameters: { layout: "padded" },
} satisfies Meta<typeof Tabs>;
export default meta;

type Story = StoryObj<typeof meta>;

export const Default: Story = {
  render: () => <Demo label="Inbox view" tabs={INBOX} initial="active" />,
};

export const SecondPanel: Story = {
  render: () => <Demo label="Inbox view" tabs={INBOX} initial="history" />,
};

export const SmallSize: Story = {
  render: () => (
    <Demo
      label="Plan view"
      size="sm"
      initial="document"
      tabs={[
        { id: "document", label: "Document", content: <p className="text-ui text-ink-secondary">plan.md</p> },
        { id: "decisions", label: "Decisions ·1", content: <p className="text-ui text-ink-secondary">1 open decision</p> },
      ]}
    />
  ),
};

// Keyboard focus — Tab into the tablist so the focus ring renders for the baseline.
export const KeyboardFocus: Story = {
  render: () => <Demo label="Inbox view" tabs={INBOX} initial="active" />,
  play: async ({ canvasElement }) => {
    const canvas = within(canvasElement);
    await userEvent.tab();
    await expect(canvas.getByRole("tablist")).toBeInTheDocument();
  },
};
