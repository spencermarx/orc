import type { Meta, StoryObj } from "@storybook/react";

import { TerminalStream } from "./TerminalStream";
import { ATTENTION_LINES, FAILURE_LINES, STREAMING_LINES } from "./__fixtures__/stream-fixtures";

// Presentational only — the lines (incl. the semantic glyphs) arrive parsed as
// props; there is NO ANSI parser here (that is 3b). Stories cover the orchestration
// states the block can hit: empty / streaming / attention / reconnected.
const meta = {
  title: "View/TerminalStream",
  component: TerminalStream,
  decorators: [(Story) => <div className="w-[34rem]">{Story()}</div>],
} satisfies Meta<typeof TerminalStream>;
export default meta;

type Story = StoryObj<typeof meta>;

export const Empty: Story = { args: { lines: [] } };

export const Streaming: Story = { args: { lines: STREAMING_LINES, cursor: true, topFade: true } };

// §17.1 amber tint — a bead needs you (a permission glyph in the stream).
export const Attention: Story = { args: { lines: ATTENTION_LINES, tone: "attention", cursor: true } };

export const Failure: Story = { args: { lines: FAILURE_LINES } };

// The honest reconnected seam — the ephemeral pre-reconnect bytes are gone; the
// block shows the seam, it does NOT synthesize a complete scrollback.
export const Reconnected: Story = {
  args: { lines: STREAMING_LINES, reconnected: true, cursor: true },
};

export const BeadVariant: Story = { args: { lines: STREAMING_LINES, variant: "bead", cursor: true } };
