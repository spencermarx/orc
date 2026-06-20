import type { Meta, StoryObj } from "@storybook/react";
import { useState } from "react";

import { Toggle, type ToggleProps } from "./Toggle";

// The "on" track/thumb is green via the `primary-action` role-door (the single
// green door, same as Button primary). The matrix commits off/on/disabled.
function Demo({ initial = false, ...rest }: Omit<ToggleProps, "checked" | "onChange"> & { initial?: boolean }) {
  const [checked, setChecked] = useState(initial);
  return <Toggle {...rest} checked={checked} onChange={setChecked} />;
}

const meta = {
  title: "View/Form/Toggle",
  component: Toggle,
  args: { checked: false, onChange: () => undefined, ariaLabel: "Co-plan with me" },
  parameters: { layout: "padded" },
} satisfies Meta<typeof Toggle>;
export default meta;

type Story = StoryObj<typeof meta>;

export const Off: Story = { render: () => <Demo ariaLabel="Co-plan with me" initial={false} /> };
export const On: Story = { render: () => <Demo ariaLabel="Co-plan with me" initial /> };
export const DisabledOff: Story = { render: () => <Demo ariaLabel="Co-plan with me" initial={false} disabled /> };
export const DisabledOn: Story = { render: () => <Demo ariaLabel="Co-plan with me" initial disabled /> };
