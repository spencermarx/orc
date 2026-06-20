// @vitest-environment jsdom
//
// `Tabs` carries `tablist`/`tab`/`tabpanel` semantics (it swaps a PANEL — the
// P5-R11 distinction from `SegmentedControl`, which swaps a value). Selecting a tab
// swaps the visible panel and fires `onSelect`. Props-only.

import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { axe } from "jest-axe";
import { describe, expect, it, vi } from "vitest";

import { Tabs } from "./Tabs";

const TABS = [
  { id: "active", label: "Active", content: <p>3 awaiting you</p> },
  { id: "history", label: "History", content: <p>128 resolved</p> },
] as const;

describe("Tabs — tablist panel-swap", () => {
  it("exposes a tablist with a tab per spec and one visible tabpanel", () => {
    render(<Tabs label="Inbox view" tabs={TABS} selected="active" onSelect={() => undefined} />);
    expect(screen.getByRole("tablist", { name: "Inbox view" })).toBeDefined();
    expect(screen.getAllByRole("tab")).toHaveLength(2);
    expect(screen.getByRole("tabpanel").textContent).toContain("3 awaiting you");
  });

  it("swaps the panel body and fires onSelect when a tab is chosen", async () => {
    const onSelect = vi.fn();
    render(<Tabs label="Inbox view" tabs={TABS} selected="active" onSelect={onSelect} />);
    await userEvent.click(screen.getByRole("tab", { name: "History" }));
    expect(onSelect).toHaveBeenCalledWith("history");
  });

  it("renders the selected tab's panel (controlled)", () => {
    render(<Tabs label="Inbox view" tabs={TABS} selected="history" onSelect={() => undefined} />);
    expect(screen.getByRole("tabpanel").textContent).toContain("128 resolved");
  });

  it("has no axe violations", async () => {
    const { container } = render(
      <Tabs label="Inbox view" tabs={TABS} selected="active" onSelect={() => undefined} />,
    );
    expect(await axe(container)).toHaveNoViolations();
  });
});
