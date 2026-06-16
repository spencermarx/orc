// @vitest-environment jsdom
//
// CommandTrigger is a button (not an input), and surfaces a Rejected command
// outcome as an inline error while Applied/Duplicate stay silent.

import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { commandOutcomeTreatment } from "../../domain";
import { CommandTrigger } from "./CommandTrigger";

describe("CommandTrigger", () => {
  it("is a button, not a text input", async () => {
    const onPress = vi.fn();
    render(<CommandTrigger label="Run a command" onPress={onPress} />);
    expect(screen.queryByRole("textbox")).toBeNull();
    await userEvent.click(screen.getByRole("button"));
    expect(onPress).toHaveBeenCalledOnce();
  });

  it("surfaces a Rejected outcome as an inline error carrying the reason", () => {
    render(
      <CommandTrigger
        label="Approve plan"
        outcome={commandOutcomeTreatment({ outcome: "Rejected", reason: "Plan version is stale" })}
      />,
    );
    expect(screen.getByRole("alert").textContent).toContain("Plan version is stale");
  });

  it("is silent on an Applied outcome (no inline error)", () => {
    render(
      <CommandTrigger label="Approve plan" outcome={commandOutcomeTreatment({ outcome: "Applied" })} />,
    );
    expect(screen.queryByRole("alert")).toBeNull();
  });
});
