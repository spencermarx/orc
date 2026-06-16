// @vitest-environment jsdom
//
// The axe leg of the change-3 a11y gate (the Storybook test-runner runs axe in a
// real browser too; this RTL pass keeps it in the unit lane). Renders a
// representative slice of the primitives and asserts zero accessibility violations.

import { render } from "@testing-library/react";
import { axe } from "jest-axe";
import { describe, expect, it } from "vitest";

import { composerStateFor, inboxSeverity, inboxSeverityTreatment, railNodeStates, statusToChip } from "../../domain";
import { treatmentToTone } from "../roles";
import { Composer } from "./Composer";
import { CommandTrigger } from "./CommandTrigger";
import { Dot } from "./Dot";
import { InboxRow } from "./InboxRow";
import { LifecycleRail } from "./LifecycleRail";
import { LiveNub } from "./LiveNub";
import { StatusChip } from "./StatusChip";
import { TurnEntry } from "./TurnEntry";

describe("axe — no accessibility violations", () => {
  it("status atoms + chips", async () => {
    const chip = statusToChip({ status: "Reviewing", round: 2 });
    const { container } = render(
      <div>
        <Dot treatment="state-stalled" label="stalled" />
        <LiveNub />
        <StatusChip label={chip.label} tone={treatmentToTone(chip.treatment)} />
      </div>,
    );
    expect(await axe(container)).toHaveNoViolations();
  });

  it("the Composer permission arm", async () => {
    const { container } = render(
      <Composer state={composerStateFor("Awaiting", "Permission", "Engineer", true)} />,
    );
    expect(await axe(container)).toHaveNoViolations();
  });

  it("the inbox row + lifecycle rail + command trigger + turn", async () => {
    const severity = inboxSeverity("PlanReview", null);
    const { container } = render(
      <div>
        <InboxRow
          kind="PlanReview"
          title="Approve the plan"
          severity={severity}
          treatment={inboxSeverityTreatment(severity)}
          onSelect={() => undefined}
        />
        <LifecycleRail nodes={railNodeStates(["Plan", "Build", "Review"], "Build")} />
        <CommandTrigger label="Run a command" />
        <TurnEntry author="agent" label="Engineer" text="Reading transport.ts" />
      </div>,
    );
    expect(await axe(container)).toHaveNoViolations();
  });
});
