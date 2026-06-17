import type { Meta, StoryObj } from "@storybook/react";

import { Dock } from "./Dock";
import {
  AGENT_RUN_AWAITING,
  AGENT_RUN_DEAD,
  AGENT_RUN_IDLE,
  AGENT_RUN_LIVE,
  AGENT_RUN_STALLED,
  DISABLED,
  ORCHESTRATOR,
  ORCHESTRATOR_EMPTY,
  REACH,
} from "./__fixtures__/dock";

// The live Dock container (props-only). One view-model, two presentations: the desktop
// right-edge column + the §29 mobile conversation bar. Sized to a fixed frame so the VR
// baseline is deterministic.
const meta = {
  title: "View/Shell/Dock",
  component: Dock,
  parameters: { layout: "fullscreen" },
  decorators: [
    (Story) => (
      <div className="flex h-[560px] w-[340px] overflow-hidden rounded-panel border border-seam bg-surface-bg">
        <Story />
      </div>
    ),
  ],
} satisfies Meta<typeof Dock>;
export default meta;

type Story = StoryObj<typeof meta>;

export const AgentRunLive: Story = { args: AGENT_RUN_LIVE };
export const AgentRunIdle: Story = { args: AGENT_RUN_IDLE };
export const AgentRunAwaitingPermission: Story = { args: AGENT_RUN_AWAITING };
export const AgentRunStalled: Story = { args: AGENT_RUN_STALLED };
export const AgentRunDead: Story = { args: AGENT_RUN_DEAD };
export const OrchestratorSurface: Story = { args: ORCHESTRATOR };
export const OrchestratorEmpty: Story = { args: ORCHESTRATOR_EMPTY };
export const ReachHeader: Story = { args: REACH };
export const DisconnectedDisabled: Story = { args: DISABLED };

// The mobile conversation-bar presentation (the same VM, the `bar` variant).
export const ConversationBar: Story = {
  args: { ...AGENT_RUN_LIVE, variant: "bar" },
  decorators: [
    (Story) => (
      <div className="flex h-[200px] w-[380px] flex-col justify-end overflow-hidden rounded-panel border border-seam bg-surface-bg">
        <Story />
      </div>
    ),
  ],
};
