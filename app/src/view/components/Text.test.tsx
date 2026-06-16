// @vitest-environment jsdom
//
// The `Text` primitive is the single home for the type roles: it must apply the
// role's size class (and survive merging with a color), render the right element,
// and let `treatment` override the default color.

import { render, screen } from "@testing-library/react";
import { describe, expect, it } from "vitest";

import { Text } from "./Text";

describe("Text", () => {
  it("applies the role's font-size class (and it survives the color in the same merge)", () => {
    render(<Text variant="eyebrow">Session cost</Text>);
    const el = screen.getByText("Session cost");
    // Both the size role and the default color must be present (the cn() guarantee).
    expect(el.className).toContain("text-eyebrow");
    expect(el.className).toContain("uppercase");
    expect(el.className).toContain("text-ink-tertiary");
  });

  it("renders the polymorphic element from `as`", () => {
    render(
      <Text variant="cardTitle" as="h2">
        store: outbox
      </Text>,
    );
    expect(screen.getByRole("heading", { level: 2 })).toBeDefined();
  });

  it("overrides the default color via `treatment` (size class still present)", () => {
    render(
      <Text variant="decision" treatment="ink-secondary">
        Approve the plan
      </Text>,
    );
    const el = screen.getByText("Approve the plan");
    expect(el.className).toContain("text-decision");
    expect(el.className).toContain("text-ink-secondary");
    // The role's default `text-ink` must have been merged out by the override.
    expect(el.className).not.toMatch(/\btext-ink\b(?!-)/);
  });

  it("passes through aria/role attributes", () => {
    render(
      <Text variant="meta" as="p" role="alert">
        Plan is stale
      </Text>,
    );
    expect(screen.getByRole("alert").textContent).toBe("Plan is stale");
  });
});
