// @vitest-environment jsdom
//
// The Meter green-discipline guard (P5-R10 / C2): the fill colors ONLY via the
// `roleClasses` role-door (`budget-within` green / `budget-overcap` amber), never
// `treatmentToTone`, never an inline amber class — and the no-telemetry state is
// honest ("no telemetry · ‹harness›", never $0, never a green bar).

import { readFileSync } from "node:fs";
import { join } from "node:path";

import { render, screen } from "@testing-library/react";
import { axe } from "jest-axe";
import { describe, expect, it } from "vitest";

import { Meter } from "./Meter";
import { expectFileImportsNoneOf } from "./__fixtures__/source-audit";

const fill = () => screen.getByRole("meter").querySelector("div");

describe("Meter — role-door fill", () => {
  it("under cap fills green via roleClasses('budget-within')", () => {
    render(<Meter label="spend" cap={400} capLabel="$400" harness="claude" telemetry={{ spend: 96, label: "$96" }} />);
    const cls = fill()!.className;
    expect(cls).toContain("bg-budget-within");
    expect(cls).not.toContain("bg-budget-overcap");
  });

  it("at/over cap fills amber via roleClasses('budget-overcap')", () => {
    render(<Meter label="spend" cap={400} capLabel="$400" harness="claude" telemetry={{ spend: 420, label: "$420" }} />);
    const cls = fill()!.className;
    expect(cls).toContain("bg-budget-overcap");
    expect(cls).not.toContain("bg-budget-within");
  });

  it("never emits an inline amber/raw-color class on the fill", () => {
    render(<Meter label="spend" cap={400} capLabel="$400" harness="claude" telemetry={{ spend: 420, label: "$420" }} />);
    expect(fill()!.className).not.toMatch(/amber|\[#/);
  });
});

describe("Meter — source never routes through the chip-tone path", () => {
  it("Meter.tsx imports/calls no `treatmentToTone` (only the precise `roleClasses` door)", () => {
    expectFileImportsNoneOf("src/view/components/Meter.tsx", ["treatmentToTone"]);
    // ...and it DOES reach the precise role-door.
    const src = readFileSync(join(process.cwd(), "src/view/components/Meter.tsx"), "utf8");
    expect(src).toMatch(/import\s*\{\s*roleClasses\s*\}/);
  });

  it("Text.tsx (the Meter renders into it) also never routes through the chip-tone path", () => {
    // Defense-in-depth (review Topic 10): the Meter colors its labels via
    // `<Text treatment=…>`, which resolves through `roleClasses(...).text` — the
    // precise green-capable path. Audit Text too so the green-door guarantee holds
    // transitively, not just one component deep.
    expectFileImportsNoneOf("src/view/components/Text.tsx", ["treatmentToTone"]);
  });
});

describe("Meter — honest no-telemetry state", () => {
  it("renders 'no telemetry · ‹harness›', never $0 or a meter bar", () => {
    render(<Meter label="spend" cap={400} capLabel="$400" harness="gemini" telemetry={null} />);
    expect(screen.getByText(/no telemetry · gemini/)).toBeDefined();
    expect(screen.queryByText(/\$0/)).toBeNull();
    expect(screen.queryByRole("meter")).toBeNull();
  });
});

describe("Meter — axe", () => {
  it("has no violations (within + over-cap + no-telemetry)", async () => {
    const { container } = render(
      <div className="flex flex-col gap-3">
        <Meter label="a" cap={400} capLabel="$400" harness="claude" telemetry={{ spend: 96, label: "$96" }} />
        <Meter label="b" cap={400} capLabel="$400" harness="claude" telemetry={{ spend: 420, label: "$420" }} />
        <Meter label="c" cap={400} capLabel="$400" harness="gemini" telemetry={null} />
      </div>,
    );
    expect(await axe(container)).toHaveNoViolations();
  });
});
