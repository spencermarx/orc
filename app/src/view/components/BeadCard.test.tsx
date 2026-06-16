// @vitest-environment jsdom
//
// The bead-card molecule is props-only: given a `BeadCardVM` it renders the status
// dot + round-bearing status word + 3–6-line mini-terminal + footer + the conflict-
// resolver tag — no gateway/hook import in the component.

import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { costFigureLabel, mergeStateTag, runStateToTreatment, statusToChip } from "../../domain";
import { BeadCard, type BeadCardVM } from "./BeadCard";
import { STREAMING_LINES } from "./__fixtures__/stream-fixtures";

function vm(overrides: Partial<BeadCardVM> = {}): BeadCardVM {
  const chip = statusToChip({ status: "Reviewing", round: 2 });
  const cost = costFigureLabel({ availability: "Known", cost_usd: 0.42, tokens: 1000n }, "Claude");
  return {
    title: "orc/bead/parser-incremental",
    stateTreatment: runStateToTreatment("Working"),
    status: { label: chip.label, treatment: chip.treatment },
    lines: STREAMING_LINES,
    cursor: true,
    reconnected: false,
    attention: false,
    worktree: "wt/parser",
    age: "4m",
    cost: { label: cost.label, treatment: cost.treatment },
    mergeTag: null,
    ...overrides,
  };
}

describe("BeadCard", () => {
  it("renders the title, the round-bearing status word, the stream, and the footer", () => {
    render(<BeadCard {...vm()} />);
    expect(screen.getByText("orc/bead/parser-incremental")).toBeDefined();
    expect(screen.getByText("Reviewing · R2")).toBeDefined(); // the round survives
    expect(screen.getByText(/cargo test --workspace/)).toBeDefined();
    expect(screen.getByText("wt/parser")).toBeDefined();
    expect(screen.getByText("$0.42")).toBeDefined();
  });

  it("shows the conflict-resolver tag only when a merge is in flight", () => {
    const tag = mergeStateTag("Resolving");
    const { rerender } = render(<BeadCard {...vm()} />);
    expect(screen.queryByText("Resolving")).toBeNull();
    rerender(
      <BeadCard {...vm({ mergeTag: tag === null ? null : { label: tag.label, treatment: tag.treatment } })} />,
    );
    expect(screen.getByText("Resolving")).toBeDefined();
  });

  it("renders the honest reconnect seam when the stream reconnected", () => {
    render(<BeadCard {...vm({ reconnected: true })} />);
    expect(screen.getByText(/earlier output not retained/i)).toBeDefined();
  });

  it("shows the blinking cursor when live and hides it when quiet", () => {
    const { rerender } = render(<BeadCard {...vm({ cursor: true })} />);
    expect(screen.getByTestId("cursor")).toBeDefined();
    rerender(<BeadCard {...vm({ cursor: false })} />);
    expect(screen.queryByTestId("cursor")).toBeNull();
  });
});
