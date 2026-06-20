import type { Meta, StoryObj } from "@storybook/react";
import { useState } from "react";

import { TextInput, type TextInputProps } from "./TextInput";

// The FormField family renders validation STATE from props (no logic in the View).
// The matrix commits a VR baseline per state: empty/dirty/error/disabled.
function Demo({ initial = "", ...rest }: Omit<TextInputProps, "value" | "onChange"> & { initial?: string }) {
  const [value, setValue] = useState(initial);
  return <TextInput {...rest} value={value} onChange={setValue} />;
}

const meta = {
  title: "View/Form/TextInput",
  component: TextInput,
  args: { value: "", onChange: () => undefined },
  parameters: { layout: "padded" },
} satisfies Meta<typeof TextInput>;
export default meta;

type Story = StoryObj<typeof meta>;

export const Empty: Story = {
  render: () => <Demo label="Goal title" hint="A short, action-shaped name" placeholder="Add rate limiting" />,
};

export const Dirty: Story = {
  render: () => <Demo label="Goal title" hint="A short, action-shaped name" initial="Add rate limiting middleware" />,
};

export const Error: Story = {
  render: () => <Demo label="Goal title" initial="x" invalid error="must be at least 3 characters" />,
};

export const Disabled: Story = {
  render: () => <Demo label="Goal title" initial="locked" disabled />,
};
