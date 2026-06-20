import type { Meta, StoryObj } from "@storybook/react";
import { useState } from "react";

import { RadioRow, type RadioRowProps } from "./RadioRow";

const AUTONOMY = [
  { value: "ask", label: "ask" },
  { value: "auto", label: "auto" },
] as const;

function Demo({ initial, ...rest }: Omit<RadioRowProps, "value" | "onChange"> & { initial: string }) {
  const [value, setValue] = useState(initial);
  return <RadioRow {...rest} value={value} onChange={setValue} />;
}

const meta = {
  title: "View/Form/RadioRow",
  component: RadioRow,
  args: { options: AUTONOMY, value: "ask", onChange: () => undefined, ariaLabel: "Autonomy" },
  parameters: { layout: "padded" },
} satisfies Meta<typeof RadioRow>;
export default meta;

type Story = StoryObj<typeof meta>;

export const Ask: Story = { render: () => <Demo ariaLabel="Autonomy" options={AUTONOMY} initial="ask" /> };
export const Auto: Story = { render: () => <Demo ariaLabel="Autonomy" options={AUTONOMY} initial="auto" /> };
export const Disabled: Story = {
  render: () => <Demo ariaLabel="Autonomy" options={AUTONOMY} initial="ask" disabled />,
};
export const Error: Story = {
  render: () => <Demo ariaLabel="Autonomy" options={AUTONOMY} initial="ask" invalid error="pick a posture" />,
};
