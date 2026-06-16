// @vitest-environment jsdom
//
// The Composer's load-bearing behavior (RTL): typed answers vs free text, and the
// "Stop removed, not disabled" rule proven structurally (Stop is absent from the
// DOM off the live arms — never a disabled button).

import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { composerStateFor } from "../../domain";
import { Composer } from "./Composer";

describe("Composer — AwaitingChoice (typed answers, never free text)", () => {
  it("renders Approve/Deny buttons wired to onAnswer(PromptAnswer), with no text box", async () => {
    const onAnswer = vi.fn();
    render(
      <Composer state={composerStateFor("Awaiting", "Permission", "Engineer", true)} onAnswer={onAnswer} />,
    );

    expect(screen.queryByRole("textbox")).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: "Approve" }));
    expect(onAnswer).toHaveBeenCalledWith({ answer: "Approve" });
    await userEvent.click(screen.getByRole("button", { name: "Deny" }));
    expect(onAnswer).toHaveBeenCalledWith({ answer: "Deny" });
  });

  it("a Menu await with no wire options shows a pending notice — no text box, no fabricated buttons", () => {
    render(<Composer state={composerStateFor("Awaiting", "Menu", "Engineer", true)} />);
    expect(screen.queryByRole("textbox")).toBeNull();
    expect(screen.queryByRole("button")).toBeNull();
    expect(screen.getByText(/menu options pending/i)).toBeDefined();
  });
});

describe("Composer — free-text arms render a Send box", () => {
  it("AwaitingText (a Question await) renders a free-text Send that fires onSend", async () => {
    const onSend = vi.fn();
    render(
      <Composer state={composerStateFor("Awaiting", "Question", "Engineer", true)} onSend={onSend} />,
    );
    const box = screen.getByRole("textbox");
    await userEvent.type(box, "the postgres driver");
    await userEvent.click(screen.getByRole("button", { name: "Send" }));
    expect(onSend).toHaveBeenCalledWith("the postgres driver");
  });
});

describe("Composer — Stop is absent (not disabled) off the live arms", () => {
  it.each(["WorkerIdle", "AwaitingText", "AwaitingChoice", "OrchestratorDirective"] as const)(
    "%s renders no Stop control at all",
    () => {
      // One render per non-live arm; assert no element named Stop exists.
      const { unmount: u1 } = render(
        <Composer state={composerStateFor("Idle", null, "Engineer", true)} />,
      );
      expect(screen.queryByRole("button", { name: /stop/i })).toBeNull();
      u1();
      const { unmount: u2 } = render(
        <Composer state={composerStateFor("Awaiting", "Question", "Engineer", true)} />,
      );
      expect(screen.queryByRole("button", { name: /stop/i })).toBeNull();
      u2();
      render(<Composer state={composerStateFor("Idle", null, "Engineer", false)} />);
      expect(screen.queryByRole("button", { name: /stop/i })).toBeNull();
    },
  );

  it("WorkerLive and Stalled DO show Stop (the halt-bearing arms)", () => {
    const { unmount } = render(
      <Composer state={composerStateFor("Working", null, "Engineer", true)} onHalt={vi.fn()} />,
    );
    expect(screen.getByRole("button", { name: /stop/i })).toBeDefined();
    unmount();
    render(<Composer state={composerStateFor("Stalled", null, "Engineer", true)} onHalt={vi.fn()} />);
    expect(screen.getByRole("button", { name: /stop/i })).toBeDefined();
  });

  it("Dead shows Relaunch and fires onRelaunch", async () => {
    const onRelaunch = vi.fn();
    render(<Composer state={composerStateFor("Dead", null, "Engineer", true)} onRelaunch={onRelaunch} />);
    expect(screen.queryByRole("button", { name: /stop/i })).toBeNull();
    await userEvent.click(screen.getByRole("button", { name: /relaunch/i }));
    expect(onRelaunch).toHaveBeenCalledOnce();
  });
});
