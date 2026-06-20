import type { Meta, StoryObj } from "@storybook/react";
import { useState } from "react";

import { MoneyInput, type MoneyInputProps } from "./MoneyInput";

function Demo({ initial = 0, ...rest }: Omit<MoneyInputProps, "value" | "onChange"> & { initial?: number }) {
  const [value, setValue] = useState(initial);
  return <MoneyInput {...rest} value={value} onChange={setValue} />;
}

const meta = {
  title: "View/Form/MoneyInput",
  component: MoneyInput,
  args: { value: 0, onChange: () => undefined },
  parameters: { layout: "padded" },
} satisfies Meta<typeof MoneyInput>;
export default meta;

type Story = StoryObj<typeof meta>;

export const Default: Story = {
  render: () => <Demo label="Workspace monthly cap" hint="Agents pause & escalate at 100%" initial={800} />,
};

export const Empty: Story = {
  render: () => <Demo label="Project cap" hint="Optional per-project ceiling" initial={0} />,
};

export const Error: Story = {
  render: () => <Demo label="Workspace monthly cap" initial={0} invalid error="cap must be greater than 0" />,
};

export const Disabled: Story = {
  render: () => <Demo label="Workspace monthly cap" initial={800} disabled />,
};
