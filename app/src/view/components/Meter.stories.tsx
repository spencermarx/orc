import type { Meta, StoryObj } from "@storybook/react";

import { Meter } from "./Meter";

// The Meter is the single audited green-discipline exception. The matrix commits
// within/near/over-cap (green→amber via the role-door) + the honest no-telemetry
// state. The at-cap amber is a committed VR baseline.
const meta = {
  title: "View/Data/Meter",
  component: Meter,
  args: { cap: 400, capLabel: "$400", harness: "claude", label: "spend", telemetry: { spend: 96, label: "$96" } },
  parameters: { layout: "padded" },
} satisfies Meta<typeof Meter>;
export default meta;

type Story = StoryObj<typeof meta>;

export const Within: Story = {
  render: () => <Meter label="wrkbelt spend" cap={400} capLabel="$400" harness="claude" telemetry={{ spend: 96, label: "$96" }} />,
};

export const Near: Story = {
  render: () => <Meter label="wrkbelt spend" cap={400} capLabel="$400" harness="claude" telemetry={{ spend: 320, label: "$320" }} />,
};

// At/over cap — the amber state via `roleClasses("budget-overcap")` (committed VR baseline).
export const OverCap: Story = {
  render: () => <Meter label="wrkbelt spend" cap={400} capLabel="$400" harness="claude" telemetry={{ spend: 420, label: "$420" }} />,
};

// No telemetry — honest muted state (never $0, never a green bar).
export const NoTelemetry: Story = {
  render: () => <Meter label="gemini spend" cap={400} capLabel="$400" harness="gemini" telemetry={null} />,
};
