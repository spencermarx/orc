import type { Meta, StoryObj } from "@storybook/react";

import { Breadcrumb } from "./Breadcrumb";

const noop = () => {};

// The canonical back-stack: quiet clickable ancestors + the inert primary current node.
const meta = {
  title: "View/Shell/Breadcrumb",
  component: Breadcrumb,
} satisfies Meta<typeof Breadcrumb>;
export default meta;

type Story = StoryObj<typeof meta>;

export const DeepNode: Story = {
  args: {
    segments: [
      { label: "Workspace", id: null, isCurrent: false, onSelect: noop },
      { label: "Project", id: "atlas", isCurrent: false, onSelect: noop },
      { label: "Goal", id: "parser", isCurrent: false, onSelect: noop },
      { label: "Bead", id: "lexer", isCurrent: true },
    ],
  },
};

export const HubRoot: Story = {
  args: {
    segments: [{ label: "Workspace", id: null, isCurrent: true }],
  },
};
