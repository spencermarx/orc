import type { Meta, StoryObj } from "@storybook/react";
import { fn } from "@storybook/test";
import type { CommandOutcome } from "@orc/protocol";

import { commandOutcomeTreatment } from "../../domain";
import { CommandTrigger } from "./CommandTrigger";

// ⌘K is a `<button>`, not a fake input. The Rejected story proves
// `commandOutcomeTreatment`'s inline-error surface (Applied/Duplicate are silent).
const meta = {
  title: "View/CommandTrigger",
  component: CommandTrigger,
  args: { onPress: fn() },
  decorators: [(Story) => <div className="w-80">{Story()}</div>],
} satisfies Meta<typeof CommandTrigger>;
export default meta;

type Story = StoryObj<typeof meta>;

export const Default: Story = { args: { label: "Search or run a command" } };

export const Applied: Story = {
  args: { label: "Approve plan", outcome: outcomeOf({ outcome: "Applied" }) },
};

// Rejected → an inline error carrying the reason (the only non-silent arm).
export const Rejected: Story = {
  args: {
    label: "Approve plan",
    outcome: outcomeOf({ outcome: "Rejected", reason: "Plan version is stale — refresh and retry" }),
  },
};

function outcomeOf(outcome: CommandOutcome) {
  return commandOutcomeTreatment(outcome);
}
