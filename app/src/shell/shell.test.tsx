// @vitest-environment jsdom
//
// The shell-seam RTL + axe pass: the ⌘K keybinding opens the focus-trapped palette
// stub (the keybinding + focus-trap seam — content is Phase 5), Escape dismisses it,
// and the rendered shell (with the palette open) has zero accessibility violations.

import { act } from "react";
import { afterEach, beforeEach, describe, expect, it } from "vitest";
import { cleanup, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { axe } from "jest-axe";

import { installMatchMedia, renderApp } from "./__fixtures__/render-app";

beforeEach(() => installMatchMedia(true));
afterEach(cleanup);

describe("the shell seam", () => {
  it("⌘K opens the focus-trapped palette stub; Escape dismisses it", async () => {
    renderApp(["/"]);
    await waitFor(() => expect(screen.getByTestId("main-hub")).toBeTruthy());
    expect(screen.queryByRole("dialog", { name: "Command palette" })).toBeNull();

    await act(async () => {
      await userEvent.keyboard("{Meta>}k{/Meta}");
    });

    const dialog = await screen.findByRole("dialog", { name: "Command palette" });
    // The focus trap moved focus inside the dialog (react-aria FocusScope autoFocus).
    expect(dialog.contains(document.activeElement)).toBe(true);

    await act(async () => {
      await userEvent.keyboard("{Escape}");
    });
    await waitFor(() =>
      expect(screen.queryByRole("dialog", { name: "Command palette" })).toBeNull(),
    );
  });

  it("the ⌘K top-bar trigger also opens the palette", async () => {
    renderApp(["/"]);
    await waitFor(() => expect(screen.getByTestId("main-hub")).toBeTruthy());

    await act(async () => {
      await userEvent.click(screen.getByRole("button", { name: /Search or command/ }));
    });
    expect(await screen.findByRole("dialog", { name: "Command palette" })).toBeTruthy();
  });

  it("the desktop shell (with the palette open) has no accessibility violations", async () => {
    renderApp(["/p/X/g/Y/b/Z"]);
    await waitFor(() => expect(screen.getByTestId("main-session")).toBeTruthy());
    await act(async () => {
      await userEvent.keyboard("{Meta>}k{/Meta}");
    });
    await screen.findByRole("dialog", { name: "Command palette" });
    expect(await axe(document.body)).toHaveNoViolations();
  });
});
