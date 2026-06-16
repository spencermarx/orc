import type { Meta, StoryObj } from "@storybook/react";

import {
  costFigureLabel,
  mergeStateTag,
  runStateToTreatment,
  statusToChip,
  type BeadMergeState,
} from "../../domain";
import { BeadCard, type BeadCardVM } from "./BeadCard";
import { ATTENTION_LINES, FAILURE_LINES, STREAMING_LINES } from "./__fixtures__/stream-fixtures";

// The first live-data molecule — rendered here from fixture view-models (no gateway).
// The VMs use the real domain maps (statusToChip/runStateToTreatment/costFigureLabel/
// mergeStateTag) so the chips/dot/cost colors match what `useBeadCard` will resolve.
const meta = {
  title: "View/BeadCard",
  component: BeadCard,
  decorators: [(Story) => <div className="w-[26rem]">{Story()}</div>],
} satisfies Meta<typeof BeadCard>;
export default meta;

type Story = StoryObj<typeof meta>;

/** Resolve a merge state into the optional conflict-resolver tag (the domain map). */
function tagOf(state: BeadMergeState): BeadCardVM["mergeTag"] {
  const tag = mergeStateTag(state);
  return tag === null ? null : { label: tag.label, treatment: tag.treatment };
}

const BASE: BeadCardVM = {
  title: "orc/bead/parser-incremental",
  stateTreatment: runStateToTreatment("Working"),
  status: chip(statusToChip({ status: "Building" })),
  lines: STREAMING_LINES,
  cursor: true,
  reconnected: false,
  attention: false,
  worktree: "wt/parser-incremental",
  age: "4m",
  cost: costOf(costFigureLabel({ availability: "Known", cost_usd: 0.42, tokens: 12000n }, "Claude")),
  mergeTag: null,
};

export const Working: Story = { args: BASE };

export const Idle: Story = {
  args: {
    ...BASE,
    stateTreatment: runStateToTreatment("Idle"),
    status: chip(statusToChip({ status: "Paused" })),
    cursor: false,
  },
};

// Reviewing · R2 — the round survives to the chip (round-bearing status).
export const Reviewing: Story = {
  args: { ...BASE, status: chip(statusToChip({ status: "Reviewing", round: 2 })) },
};

// Awaiting a question → the amber attention tint on the mini-terminal.
export const Awaiting: Story = {
  args: {
    ...BASE,
    stateTreatment: runStateToTreatment("Awaiting"),
    status: chip(statusToChip({ status: "Question" })),
    lines: ATTENTION_LINES,
    attention: true,
  },
};

// The honest reconnected seam — ephemeral pre-reconnect bytes are gone.
export const Reconnected: Story = { args: { ...BASE, reconnected: true } };

export const Conflicting: Story = {
  args: {
    ...BASE,
    status: chip(statusToChip({ status: "Blocked" })),
    lines: FAILURE_LINES,
    attention: true,
    stateTreatment: runStateToTreatment("Awaiting"),
    mergeTag: tagOf("Conflicting"),
  },
};

export const Resolving: Story = {
  args: {
    ...BASE,
    status: chip(statusToChip({ status: "Resolving" })),
    mergeTag: tagOf("Resolving"),
  },
};

export const Settled: Story = {
  args: {
    ...BASE,
    status: chip(statusToChip({ status: "Done" })),
    stateTreatment: runStateToTreatment("Idle"),
    cursor: false,
    mergeTag: tagOf("Settled"),
  },
};

// Cost honesty — Estimated (`~$`) and Unavailable ("no telemetry · ‹harness›").
export const CostEstimated: Story = {
  args: {
    ...BASE,
    cost: costOf(costFigureLabel({ availability: "Estimated", cost_usd: 0.18, tokens: 5000n }, "Codex")),
  },
};

export const CostUnavailable: Story = {
  args: { ...BASE, cost: costOf(costFigureLabel({ availability: "Unavailable" }, "Gemini")) },
};

function chip(c: { label: string; treatment: BeadCardVM["status"]["treatment"] }): BeadCardVM["status"] {
  return { label: c.label, treatment: c.treatment };
}

function costOf(c: { label: string; treatment: BeadCardVM["cost"]["treatment"] }): BeadCardVM["cost"] {
  return { label: c.label, treatment: c.treatment };
}
