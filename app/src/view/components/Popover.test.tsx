// @vitest-environment jsdom
//
// `Popover` is non-modal + dismiss-on-outside. It mounts its content only when
// open, opens from the trigger, and closes on an outside click / Esc. Props-only.

import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { axe } from "jest-axe";
import { describe, expect, it } from "vitest";

import { Popover } from "./Popover";

function setup() {
  return render(
    <div>
      <Popover label="Autonomy menu" trigger={<span>Autonomy</span>}>
        <button type="button">Ask first</button>
      </Popover>
      <button type="button">outside</button>
    </div>,
  );
}

describe("Popover — non-modal, dismiss-on-outside", () => {
  it("renders no content until opened", () => {
    setup();
    expect(screen.queryByRole("button", { name: "Ask first" })).toBeNull();
  });

  it("opens from the trigger and closes on Esc from within", async () => {
    setup();
    await userEvent.click(screen.getByRole("button", { name: "Autonomy menu" }));
    const item = screen.getByRole("button", { name: "Ask first" });
    expect(item).toBeDefined();
    // A non-modal popover does not auto-trap focus; once focus is inside, the
    // overlay's Esc handler dismisses it. Drive it through `userEvent.keyboard` (same
    // dismiss path as Modal.test) — outside-pointer dismissal is exercised in the
    // Chromium Storybook lane, where pointer events fire faithfully.
    item.focus();
    await userEvent.keyboard("{Escape}");
    expect(screen.queryByRole("button", { name: "Ask first" })).toBeNull();
  });

  it("never traps focus — the rest of the page stays reachable (non-modal)", async () => {
    setup();
    await userEvent.click(screen.getByRole("button", { name: "Autonomy menu" }));
    // The sibling outside the popover is not hidden/inert behind a modal scrim.
    const outside = screen.getByRole("button", { name: "outside" });
    expect(outside.closest("[aria-hidden='true']")).toBeNull();
    expect(outside.closest("[inert]")).toBeNull();
  });

  it("has no axe violations when open", async () => {
    setup();
    await userEvent.click(screen.getByRole("button", { name: "Autonomy menu" }));
    expect(await axe(document.body)).toHaveNoViolations();
  });
});
