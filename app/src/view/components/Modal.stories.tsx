import type { Meta, StoryObj } from "@storybook/react";

import { Button } from "./Button";
import { Modal } from "./Modal";
import { Text } from "./Text";

// `Modal` is ONE component with TWO presentations. The matrix commits a VR baseline
// for each (`dialog` centered scrim, `sheet` pull-up). Stories render it open so the
// overlay surface is captured; a closed Modal renders nothing.
const meta = {
  title: "View/Overlays/Modal",
  component: Modal,
  args: { isOpen: false, onClose: () => undefined, presentation: "dialog", children: null },
  parameters: { layout: "fullscreen" },
} satisfies Meta<typeof Modal>;
export default meta;

type Story = StoryObj<typeof meta>;

const body = (
  <Text variant="body" treatment="ink-secondary">
    Start a new goal on the wrkbelt project. The board will draft a plan before any agent runs.
  </Text>
);

const footer = (
  <>
    <Button tone="quiet">Cancel</Button>
    <Button tone="primary">Create goal</Button>
  </>
);

export const Dialog: Story = {
  render: () => (
    <Modal isOpen presentation="dialog" title="New goal · wrkbelt" onClose={() => undefined} footer={footer}>
      {body}
    </Modal>
  ),
};

export const Sheet: Story = {
  render: () => (
    <Modal isOpen presentation="sheet" title="Conversation" onClose={() => undefined} footer={footer}>
      {body}
    </Modal>
  ),
};

export const DialogNoFooter: Story = {
  render: () => (
    <Modal isOpen presentation="dialog" title="Details" onClose={() => undefined}>
      {body}
    </Modal>
  ),
};

export const SheetNoFooter: Story = {
  render: () => (
    <Modal isOpen presentation="sheet" title="Details" onClose={() => undefined}>
      {body}
    </Modal>
  ),
};
