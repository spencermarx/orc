import type { Meta, StoryObj } from "@storybook/react";

import { Text, type TextVariant } from "./Text";

// The typography system in one view — every semantic role and its treatment. This
// is the standardized hierarchy components consume via `<Text variant>`.
const meta = {
  title: "View/Text",
  component: Text,
} satisfies Meta<typeof Text>;
export default meta;

type Story = StoryObj<typeof meta>;

const ROLES: ReadonlyArray<[TextVariant, string]> = [
  ["screenTitle", "Screen title — 13 / 600"],
  ["cardTitle", "Card title — 12 / 550"],
  ["decision", "Inbox decision title — 12.5 / 600"],
  ["metric", "Metric 14 / 550"],
  ["body", "Body / UI text — 11.5 / 400"],
  ["meta", "Subtitle / caption — 10.5 / 400 tertiary"],
  ["eyebrow", "Eyebrow section label"],
  ["phase", "Lifecycle phase label — 9.5"],
  ["chip", "Status chip label — 9.5 / 500"],
  ["term", "terminal / stream mono — 10.75"],
];

export const Scale: Story = {
  args: { children: "The quick brown fox" },
  render: () => (
    <div className="flex flex-col gap-3">
      {ROLES.map(([variant, note]) => (
        <div key={variant} className="flex items-baseline gap-4">
          <span className="w-24 shrink-0 text-meta text-ink-quaternary">{variant}</span>
          <Text variant={variant}>{note}</Text>
        </div>
      ))}
    </div>
  ),
};

export const Body: Story = { args: { variant: "body", children: "Direct the orchestrator from the rail." } };
export const Eyebrow: Story = { args: { variant: "eyebrow", children: "Session cost" } };
export const Metric: Story = { args: { variant: "metric", children: "$1.24" } };
