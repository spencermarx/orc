// @vitest-environment jsdom
//
// The FormField family (P5-R9): each control renders its validation STATE from
// props (the `Field` shows the error message only when `invalid`), holds no
// validation logic, and carries the React-Aria field/switch/radiogroup/slider
// roles. Drivable by `{value, onChange, invalid, error, disabled}`.

import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { axe } from "jest-axe";
import { describe, expect, it, vi } from "vitest";

import { MoneyInput } from "./MoneyInput";
import { RadioRow } from "./RadioRow";
import { Slider } from "./Slider";
import { TextArea } from "./TextArea";
import { TextInput } from "./TextInput";
import { Toggle } from "./Toggle";

describe("Field — renders an error from props, holds no logic", () => {
  it("shows the error treatment + message only when invalid (a MoneyInput)", () => {
    const { rerender } = render(
      <MoneyInput label="Cap" value={0} onChange={() => undefined} invalid error="must be ≥ 0" />,
    );
    expect(screen.getByText("must be ≥ 0")).toBeDefined();
    // Same bad value, but `invalid=false` → no error rendered: the control does no
    // validation itself, it only renders the state it is given.
    rerender(<MoneyInput label="Cap" value={0} onChange={() => undefined} invalid={false} error="must be ≥ 0" />);
    expect(screen.queryByText("must be ≥ 0")).toBeNull();
  });
});

describe("TextInput / TextArea — text field semantics", () => {
  it("TextInput is a textbox that fires onChange", async () => {
    const onChange = vi.fn();
    render(<TextInput label="Title" value="" onChange={onChange} />);
    await userEvent.type(screen.getByRole("textbox", { name: "Title" }), "a");
    expect(onChange).toHaveBeenCalledWith("a");
  });

  it("TextArea is a textbox driven by props", () => {
    render(<TextArea label="Body" value="hello" onChange={() => undefined} />);
    expect((screen.getByRole("textbox", { name: "Body" }) as HTMLTextAreaElement).value).toBe("hello");
  });
});

describe("Toggle — switch semantics", () => {
  it("exposes a switch reflecting checked and fires onChange", async () => {
    const onChange = vi.fn();
    render(<Toggle ariaLabel="Co-plan" checked={false} onChange={onChange} />);
    const sw = screen.getByRole("switch", { name: "Co-plan" });
    expect((sw as HTMLInputElement).checked).toBe(false);
    await userEvent.click(sw);
    expect(onChange).toHaveBeenCalledWith(true);
  });
});

describe("RadioRow — radiogroup semantics", () => {
  it("exposes a radiogroup and fires onChange with the value", async () => {
    const onChange = vi.fn();
    render(
      <RadioRow
        ariaLabel="Autonomy"
        options={[
          { value: "ask", label: "ask" },
          { value: "auto", label: "auto" },
        ]}
        value="ask"
        onChange={onChange}
      />,
    );
    expect(screen.getByRole("radiogroup", { name: "Autonomy" })).toBeDefined();
    await userEvent.click(screen.getByRole("radio", { name: "auto" }));
    expect(onChange).toHaveBeenCalledWith("auto");
  });
});

describe("Slider — slider semantics", () => {
  it("exposes a slider reflecting the value", () => {
    render(<Slider ariaLabel="Alert threshold" value={80} onChange={() => undefined} suffix="%" />);
    const slider = screen.getByRole("slider", { name: "Alert threshold" });
    expect((slider as HTMLInputElement).value).toBe("80");
  });

  it("fires onChange when stepped via the keyboard", async () => {
    const onChange = vi.fn();
    render(<Slider ariaLabel="Alert threshold" value={80} onChange={onChange} suffix="%" />);
    const slider = screen.getByRole("slider", { name: "Alert threshold" });
    slider.focus();
    await userEvent.keyboard("{ArrowRight}");
    expect(onChange).toHaveBeenCalledWith(81);
  });

  it("renders NO inline error even when surface validation would flag it (form-level contract)", () => {
    // Slider extends `FieldValueProps<number>` — it has no `invalid`/`error` props by
    // design (the type can't even express them). Range validation surfaces at the
    // form level, never inline. Lock that contract as behavior, not just a comment.
    render(<Slider ariaLabel="Alert threshold" value={150} onChange={() => undefined} min={0} max={100} suffix="%" />);
    expect(screen.queryByText(/must be|invalid|error/i)).toBeNull();
    // `@ts-expect-error` proves the type rejects an error prop — the honest-type guarantee.
    // @ts-expect-error Slider does not accept `error` (FieldValueProps, not FieldControlProps).
    render(<Slider ariaLabel="x" value={0} onChange={() => undefined} error="nope" />);
  });
});

describe("FormField family — axe", () => {
  it("has no violations across the family", async () => {
    const { container } = render(
      <div className="flex flex-col gap-4">
        <TextInput label="Title" value="x" onChange={() => undefined} hint="short name" />
        <TextArea label="Body" value="y" onChange={() => undefined} />
        <Toggle ariaLabel="Co-plan" checked onChange={() => undefined} />
        <RadioRow
          ariaLabel="Autonomy"
          options={[
            { value: "ask", label: "ask" },
            { value: "auto", label: "auto" },
          ]}
          value="ask"
          onChange={() => undefined}
        />
        <MoneyInput label="Cap" value={800} onChange={() => undefined} />
        <Slider ariaLabel="Alert threshold" value={80} onChange={() => undefined} suffix="%" />
      </div>,
    );
    expect(await axe(container)).toHaveNoViolations();
  });
});
