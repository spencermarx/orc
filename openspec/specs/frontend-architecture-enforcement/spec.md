# frontend-architecture-enforcement Specification

## Purpose
The enforcement constitution for the Orc frontend: the canonical numbered anti-slop register (with a
per-rule enforcement-tier table), the lint-tier rules that fail CI (no-raw-color, green-discipline, no-glow,
no-oversized-type, no-mono-everything, no-emoji + the React `react-hooks`/`jsx-a11y` baseline), the
four-layer dependency-cruiser boundaries proven by negative fixtures (`view`/`hooks`/`domain`/`gateway`), and
the green-free `cva` variant vocabulary. It makes the anti-slop rules mechanical and the layer boundaries
un-crossable, so later changes are written against an enforced base.
## Requirements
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

### Requirement: Lint makes the lintable anti-slop rules mechanical
The change SHALL ship an eslint (flat-config) baseline (the repo has none) with rules that **fail CI** on:
**no raw color** — any hex/`rgb()`/`hsl()` literal or arbitrary color utility (`bg-[#…]`, `text-[…]`,
`border-[…]`) anywhere outside the `@theme` block (color comes only from a semantic token); **no glow** — any
`shadow-*` utility except an allowlisted halo/overlay token set; **no oversized type** — arbitrary `text-[…px]`
or off-scale font-size utilities (only the `@theme` type steps); **no-mono-everything** — `font-mono` outside
an allowlisted machine-truth path; and **green-discipline** — any `green`/`#5bd06b`/`#82e592`/`rgba(91,208,107,
…)` reference outside the four green role-door token definitions; **no emoji / no unicode-glyph icon
substitutes** (Design Spec §4 — icons are Lucide line icons; the existing skeleton's `●` glyph is removed).
No hand-rolled CSS class definitions (Tailwind-v4-only). The eslint baseline SHALL also include the
**table-stakes React rules** — `eslint-plugin-react-hooks` (rules-of-hooks + exhaustive-deps, load-bearing
for the view/hooks separation) and `eslint-plugin-jsx-a11y` (lint-tier accessibility; the heavier axe/RTL
gate arrives with components in change 3). The **Lucide icon dependency + the no-emoji rule** land here; the
icon *wrapper component* (16px / 1.9 stroke) is deferred to change (3) with the other primitives.

#### Scenario: A raw color, stray green, emoji, or hooks violation fails the build
- **WHEN** code introduces a hex literal, an arbitrary color utility, a `shadow-*` glow, an off-scale
  `text-[..]`, green on a non-role-door element, an emoji/unicode-glyph icon, or a rules-of-hooks violation
- **THEN** lint fails CI — the wrong thing is not merely discouraged, it does not pass the gate

### Requirement: Four-layer architecture boundaries enforced by dependency-cruiser, proven by negative fixtures
The change SHALL scaffold the **four-layer folder skeleton** (`view/`, `hooks/`, `domain/`, `gateway/`) and
enforce the layer boundaries with **`dependency-cruiser`** (and/or `eslint-plugin-boundaries`): `domain/**`
SHALL NOT import `react`, `@tanstack/*`, or `gateway/**`; `view/**` SHALL import only domain *types* (not
domain logic, not the gateway, not `@tanstack/*`); `gateway/**` SHALL be the **sole importer of `@orc/protocol`
values**. Because the layers are near-empty until later changes, the gate SHALL be made non-vacuous by
**negative-fixture tests** that assert it FAILS on a forbidden import (e.g. a `domain/` module importing
`react`, a `view/` module importing the gateway). The boundaries are coarse and stable — independent of the
layers' internal shape — so changes (2)–(3) populate them without re-authoring the rules.

#### Scenario: A forbidden cross-layer import is rejected
- **WHEN** the negative fixtures run
- **THEN** dependency-cruiser flags the `domain/`→`react` and `view/`→`gateway` imports as violations (the gate
  is demonstrably live), while the legal seed imports pass

### Requirement: The cva variant vocabulary makes the typed-primitive rules un-representable at the seed
The change SHALL ship the **`cva` variant vocabulary** as typed pure config (no React rendering) — the design
vocabulary the change-(3) primitives consume: a **status/tone variant map** whose codomain maps each tone to a
**tinted** treatment only (status-color text + ~6–15% tint background — no saturated-fill variant, **no green
tone**), and a **surface-elevation** variant exposing only the bg→raised→panel→control step scale + seam
variants (no arbitrary border/background). This encodes tinted-chip, no-pill-inflation, and green-discipline
as **type-level** constraints at the vocabulary level, ahead of the components that will wear them.

#### Scenario: The vocabulary admits no saturated pill and no green chip
- **WHEN** the tone/elevation variant config is type-checked
- **THEN** there is no variant value producing a saturated-filled pill, and no `green` tone for a status/chip —
  the only chip treatments are status-color-on-tint, and the only surface treatments are the elevation steps

