// @vitest-environment jsdom
//
// InboxRow renders the KIND label (camelCase → spaced upper), the title, and a
// needs-you lead nub; it is a real button when interactive.

import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { inboxSeverity, inboxSeverityTreatment } from "../../domain";
import { InboxRow } from "./InboxRow";

function props(kind: Parameters<typeof inboxSeverity>[0], title: string) {
  const severity = inboxSeverity(kind, null);
  return { kind, title, severity, treatment: inboxSeverityTreatment(severity) };
}

describe("InboxRow", () => {
  it("formats the KIND label and shows the title", () => {
    render(<InboxRow {...props("PlanReview", "Approve the plan")} />);
    expect(screen.getByText("Plan Review")).toBeDefined();
    expect(screen.getByText("Approve the plan")).toBeDefined();
  });

  it("carries a needs-you nub for a needs-you severity", () => {
    render(<InboxRow {...props("Blocked", "Build blocked")} />);
    expect(screen.getByLabelText("needs you")).toBeDefined();
  });

  it("is a button only when interactive", async () => {
    const onSelect = vi.fn();
    const { rerender } = render(<InboxRow {...props("Question", "Which driver?")} onSelect={onSelect} />);
    await userEvent.click(screen.getByRole("button"));
    expect(onSelect).toHaveBeenCalledOnce();
    rerender(<InboxRow {...props("Question", "Which driver?")} />);
    expect(screen.queryByRole("button")).toBeNull();
  });
});
