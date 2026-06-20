import type { Meta, StoryObj } from "@storybook/react";
import { useState } from "react";

import { TextArea, type TextAreaProps } from "./TextArea";

function Demo({ initial = "", ...rest }: Omit<TextAreaProps, "value" | "onChange"> & { initial?: string }) {
  const [value, setValue] = useState(initial);
  return <TextArea {...rest} value={value} onChange={setValue} />;
}

const meta = {
  title: "View/Form/TextArea",
  component: TextArea,
  args: { value: "", onChange: () => undefined },
  parameters: { layout: "padded" },
} satisfies Meta<typeof TextArea>;
export default meta;

type Story = StoryObj<typeof meta>;

export const Empty: Story = {
  render: () => <Demo label="What should the board build?" placeholder="Describe the goal…" />,
};

export const Dirty: Story = {
  render: () => (
    <Demo
      label="What should the board build?"
      initial="Add a token-bucket rate limiter to the middleware, with headers and tests."
    />
  ),
};

export const Error: Story = {
  render: () => <Demo label="What should the board build?" initial="" invalid error="a description is required" />,
};

export const Disabled: Story = {
  render: () => <Demo label="What should the board build?" initial="locked" disabled />,
};
