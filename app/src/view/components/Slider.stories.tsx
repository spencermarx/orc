import type { Meta, StoryObj } from "@storybook/react";
import { useState } from "react";

import { Slider, type SliderProps } from "./Slider";

// The filled portion is green via the `primary-action` role-door. The matrix
// commits low/high/disabled positions.
function Demo({ initial, ...rest }: Omit<SliderProps, "value" | "onChange"> & { initial: number }) {
  const [value, setValue] = useState(initial);
  return <Slider {...rest} value={value} onChange={setValue} />;
}

const meta = {
  title: "View/Form/Slider",
  component: Slider,
  args: { value: 80, onChange: () => undefined, ariaLabel: "Alert threshold" },
  parameters: { layout: "padded" },
} satisfies Meta<typeof Slider>;
export default meta;

type Story = StoryObj<typeof meta>;

export const Default: Story = { render: () => <Demo ariaLabel="Alert threshold" initial={80} suffix="%" /> };
export const Low: Story = { render: () => <Demo ariaLabel="Alert threshold" initial={20} suffix="%" /> };
export const Disabled: Story = { render: () => <Demo ariaLabel="Alert threshold" initial={80} suffix="%" disabled /> };
