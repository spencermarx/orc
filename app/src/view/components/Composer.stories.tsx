import type { Meta, StoryObj } from "@storybook/react";
import { fn } from "@storybook/test";

import { composerStateFor } from "../../domain";
import { Composer } from "./Composer";

// THE keystone — one committed snapshot per arm, so the union's exhaustiveness is
// proven visually. The arms are derived through the domain `composerStateFor` (the
// same total derivation the container uses), never hand-built.
const meta = {
  title: "View/Composer",
  component: Composer,
  args: { onSend: fn(), onQueue: fn(), onHalt: fn(), onAnswer: fn(), onRelaunch: fn() },
  decorators: [(Story) => <div className="w-96">{Story()}</div>],
} satisfies Meta<typeof Composer>;
export default meta;

type Story = StoryObj<typeof meta>;

// 1 — Hub/Project (no inhabiting run): affordances only, no input, no Stop.
export const OrchestratorDirective: Story = {
  args: { state: composerStateFor("Idle", null, "Engineer", false) },
};

// 2 — Working: Queue a follow-up, Stop SHOWN.
export const WorkerLive: Story = {
  args: { state: composerStateFor("Working", null, "Engineer", true) },
};

// 3 — Idle: free-text Send.
export const WorkerIdle: Story = {
  args: { state: composerStateFor("Idle", null, "Engineer", true) },
};

// 4 — Question await: free-text Send (an answer to the question).
export const AwaitingText: Story = {
  args: { state: composerStateFor("Awaiting", "Question", "Engineer", true) },
};

// 5 — Permission await: typed Approve/Deny buttons, NEVER a free-text box.
export const AwaitingChoicePermission: Story = {
  args: { state: composerStateFor("Awaiting", "Permission", "Engineer", true) },
};

// 6 — Menu await: options are NOT on the wire (BF-1) → honest "pending" notice,
// no fabricated choices, no degrade to free text.
export const AwaitingChoiceMenu: Story = {
  args: { state: composerStateFor("Awaiting", "Menu", "Engineer", true) },
};

// 7a — Unknown await → the AwaitingText safe default (never synthesize a menu).
export const AwaitingUnknown: Story = {
  args: { state: composerStateFor("Awaiting", "Unknown", "Engineer", true) },
};

// 7b — null await (the kind hasn't landed yet) → the same safe default.
export const AwaitingNullGap: Story = {
  args: { state: composerStateFor("Awaiting", null, "Engineer", true) },
};

// 8 — Stalled: send removed, Stop remains (auto-respawning).
export const Stalled: Story = {
  args: { state: composerStateFor("Stalled", null, "Engineer", true) },
};

// 9 — Dead: relaunch only (no Stop — nothing to stop).
export const Dead: Story = {
  args: { state: composerStateFor("Dead", null, "Engineer", true) },
};
