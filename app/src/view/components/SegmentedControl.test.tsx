// @vitest-environment jsdom
//
// `SegmentedControl` carries `radiogroup`/`radio` semantics (it selects a VALUE,
// not a panel — the P5-R11 distinction from `Tabs`) and fires `onChange` with the
// typed value. Props-only: no hooks/gateway import.

import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { axe } from "jest-axe";
import { describe, expect, it, vi } from "vitest";

import { SegmentedControl } from "./SegmentedControl";

const OPTIONS = [
  { value: "engineer", label: "Engineer" },
  { value: "reviewer", label: "Reviewer" },
  { value: "split", label: "Split" },
] as const;

describe("SegmentedControl — radiogroup value-swap", () => {
  it("exposes a radiogroup with one radio per option and marks the selected one", () => {
    render(<SegmentedControl label="Session mode" options={OPTIONS} value="reviewer" onChange={() => undefined} />);
    expect(screen.getByRole("radiogroup", { name: "Session mode" })).toBeDefined();
    const radios = screen.getAllByRole("radio");
    expect(radios).toHaveLength(3);
    expect((screen.getByRole("radio", { name: "Reviewer" }) as HTMLInputElement).checked).toBe(true);
  });

  it("fires onChange with the typed value when a segment is picked", async () => {
    const onChange = vi.fn();
    render(<SegmentedControl label="Session mode" options={OPTIONS} value="engineer" onChange={onChange} />);
    await userEvent.click(screen.getByRole("radio", { name: "Split" }));
    expect(onChange).toHaveBeenCalledWith("split");
  });

  it("does not fire when disabled", async () => {
    const onChange = vi.fn();
    render(<SegmentedControl label="Session mode" options={OPTIONS} value="engineer" onChange={onChange} disabled />);
    await userEvent.click(screen.getByRole("radio", { name: "Split" }));
    expect(onChange).not.toHaveBeenCalled();
  });

  it("has no axe violations", async () => {
    const { container } = render(
      <SegmentedControl label="Session mode" options={OPTIONS} value="engineer" onChange={() => undefined} />,
    );
    expect(await axe(container)).toHaveNoViolations();
  });
});
