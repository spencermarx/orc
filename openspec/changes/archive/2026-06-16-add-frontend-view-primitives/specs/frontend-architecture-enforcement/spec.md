## MODIFIED Requirements

### Requirement: The canonical anti-slop register with a per-rule enforcement-tier table
There SHALL remain one canonical, numbered anti-slop rule set with each rule declaring its enforcement tier
(`typed-primitive | lint | visual-regression | review`) and the change it lands in. The **lint tier** shipped
in change 1. **This change lands the typed-primitive and visual-regression tiers** (which change 1 deferred
pending rendered subjects):
- **Typed-primitive tier** — the View primitives make the wrong thing un-representable: `StatusChip` consumes
  the `tone` cva (codomain `{info,attention,danger,neutral}` — no green, no saturated-fill → a pill is a type
  error); green is reachable only through `LiveNub`/the role-doors (green-discipline structural); `Surface`
  exposes only the elevation/seam steps (no-box-in-box); `CommandTrigger` is a `<button>` (no input shape);
  `TurnEntry` is a terminal entry (no bubble/avatar props).
- **Visual-regression tier** — the layout-composition rules (no-box-in-box, no-floating-card-soup,
  no-dead-vertical-space) are proven by **committed Storybook pixel baselines** via `@storybook/test-runner`
  (Playwright/Chromium, in-repo baselines — NOT a hosted SaaS), with fonts pinned and animations frozen in
  snapshot runs for determinism; plus **axe + RTL** for accessibility and behavior. These were the
  visual-regression/typed-primitive entries the change-1 register marked "lands in change 3."

#### Scenario: A saturated pill or a stray green is un-typeable; a layout regression fails the snapshot
- **WHEN** code tries to render a saturated-fill status pill or put green on a non-live element
- **THEN** it does not type-check (no such cva variant / no green token in the codomain)
- **AND WHEN** a card-nesting or dead-space layout regresses
- **THEN** the Storybook visual-regression baseline diff fails CI

#### Scenario: Every anti-slop rule still has a declared, sequenced enforcement
- **WHEN** the register is inspected after this change
- **THEN** each rule names its tier and lands in change 1 (lint) or change 3a (typed-primitive / visual-
  regression) — none unclassified, none silently deferred
