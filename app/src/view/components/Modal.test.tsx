// @vitest-environment jsdom
//
// `Modal` — one component, two presentations (P5-R8). Both render `role="dialog"`
// and enforce modal isolation the way React-Aria does — by hiding the rest of the
// tree (`ariaHideOutside` → `aria-hidden` on every outside subtree) + focus
// containment, NOT a manual `aria-modal` (deliberately omitted to dodge a VoiceOver
// bug). They dismiss on Esc and hold no viewport/matchMedia logic. Closed → nothing.

import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { axe } from "jest-axe";
import { afterEach, describe, expect, it, vi } from "vitest";

import { Modal } from "./Modal";

// One isolation test mounts an outside subtree directly on `document.body` (outside
// RTL's render container) to exercise `ariaHideOutside`; scrub it so it is never a
// Mystery Guest leaking into a later test.
afterEach(() => {
  document.body.querySelectorAll("[data-outside-fixture]").forEach((el) => el.remove());
});

describe("Modal — one component, two presentations", () => {
  it.each(["dialog", "sheet"] as const)("renders %s as role=dialog with a labelled heading", (presentation) => {
    render(
      <Modal isOpen presentation={presentation} title="New goal" onClose={() => undefined}>
        <p>body</p>
      </Modal>,
    );
    expect(screen.getByRole("dialog")).toBeDefined();
    expect(screen.getByRole("heading", { name: "New goal" })).toBeDefined();
  });

  it.each(["dialog", "sheet"] as const)(
    "isolates the rest of the tree as a modal — outside content is aria-hidden (%s)",
    (presentation) => {
      // Render an outside subtree at body level, then open the Modal. React-Aria's
      // `ariaHideOutside` is the modal guarantee (in place of `aria-modal`): every
      // outside subtree becomes `aria-hidden`, leaving only the dialog reachable.
      const outsideHost = document.body.appendChild(document.createElement("div"));
      outsideHost.setAttribute("data-outside-fixture", "");
      render(<div data-testid="outside">outside content</div>, { container: outsideHost });
      render(
        <Modal isOpen presentation={presentation} title="New goal" onClose={() => undefined}>
          <p>body</p>
        </Modal>,
      );
      const outside = screen.getByTestId("outside");
      expect(outside.closest("[aria-hidden='true']")).not.toBeNull();
      // The dialog itself is NOT hidden and carries no `aria-modal` (by design).
      const dialog = screen.getByRole("dialog");
      expect(dialog.closest("[aria-hidden='true']")).toBeNull();
      expect(dialog.getAttribute("aria-modal")).toBeNull();
    },
  );

  it("renders nothing when closed", () => {
    render(
      <Modal isOpen={false} presentation="dialog" title="New goal" onClose={() => undefined}>
        <p>body</p>
      </Modal>,
    );
    expect(screen.queryByRole("dialog")).toBeNull();
  });

  it("dismisses on Esc", async () => {
    const onClose = vi.fn();
    render(
      <Modal isOpen presentation="dialog" title="New goal" onClose={onClose}>
        <p>body</p>
      </Modal>,
    );
    await userEvent.keyboard("{Escape}");
    expect(onClose).toHaveBeenCalledOnce();
  });

  it("round-trips the React-Aria DismissButton to onClose", async () => {
    const onClose = vi.fn();
    render(
      <Modal isOpen presentation="dialog" title="New goal" onClose={onClose}>
        <p>body</p>
      </Modal>,
    );
    // React-Aria renders visually-hidden "Dismiss" sentinel buttons that call the
    // overlay state's close — clicking one must reach our onClose.
    const dismiss = screen.getAllByRole("button", { name: /dismiss/i })[0];
    await userEvent.click(dismiss!);
    expect(onClose).toHaveBeenCalled();
  });

  it("has no axe violations in either presentation", async () => {
    const { container, rerender } = render(
      <Modal isOpen presentation="dialog" title="New goal" onClose={() => undefined}>
        <p>body</p>
      </Modal>,
    );
    expect(await axe(document.body)).toHaveNoViolations();
    rerender(
      <Modal isOpen presentation="sheet" title="New goal" onClose={() => undefined}>
        <p>body</p>
      </Modal>,
    );
    expect(await axe(document.body)).toHaveNoViolations();
    void container;
  });
});
