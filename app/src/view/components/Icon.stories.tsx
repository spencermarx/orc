import type { Meta, StoryObj } from "@storybook/react";
import { GitBranch, Play, Square } from "lucide-react";

import { Icon } from "./Icon";

const meta = {
  title: "View/Atoms/Icon",
  component: Icon,
} satisfies Meta<typeof Icon>;
export default meta;

type Story = StoryObj<typeof meta>;

export const Labelled: Story = { args: { icon: GitBranch, label: "branch" } };
export const Decorative: Story = { args: { icon: Play } };

export const Sizing: Story = {
  args: { icon: Play },
  render: () => (
    <div className="flex items-center gap-3 text-ink">
      <Icon icon={Play} label="play" />
      <Icon icon={Square} label="stop" />
      <Icon icon={GitBranch} label="branch" />
    </div>
  ),
};
