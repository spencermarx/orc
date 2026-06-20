# Add the Phase-5 cross-surface control primitives

## Why

Phase 5 (the operator surfaces) is decomposed into 11 changes
(`v2-specs/_planning/phase-5-surfaces-plan.md`). Per board resolution **P5-R2**, the genuinely cross-surface
**generic control primitives** — the ones the prototype demonstrably repeats across 2+ separate surface
changes — are built **once, Storybook-first, props-only, with every state**, before any surface wires them.
This is the direct analogue of Phase-4's `add-frontend-view-primitives` (3a), which built the primitive set
before the shell composed it; it prevents N parallel surface changes from each minting a divergent
`SegmentedControl`/`Field`/`Modal` (the duplicate-primitive anti-pattern the layered architecture exists to
prevent). It is the foundation the Phase-5 surfaces compose on.

The line (P5-R2): a **low-requirements-variance generic control with a known second consumer = foundation
(here)**; a **data-shaped organism with one consumer = per-consumer** (grown in its surface's change —
the plan-doc renderer, board roster, bead picker, ⌘K result rows, Settings page scaffolds, and the
`MenuOptionList` Composer arm are explicitly **NOT** built here).

The set + their cross-surface consumers (each used by 2+ later changes):

- **`SegmentedControl`** — New-goal (Draft/Extend/Critique), Session (Engineer|Reviewer|Split), Goal
  build-face (Bento⇄Graph), Settings·Agent-CLI (harness), Inbox-mobile (Active/History).
- **`Modal`/`Sheet`** (one component, two presentations) — New-goal, ⌘K palette, the conversation sheet,
  Settings popovers/dialogs.
- **`Tabs`** — Inbox (Active/History), co-planning (Document/Decisions). **Distinct from `SegmentedControl`**
  (P5-R11): Tabs swap *panels* (`tablist`), SegmentedControl swaps a *value* (`radiogroup`).
- **`Table`** — Project (Goal History), Settings·Usage (per-project caps). Seam-separated rows (no hard
  dividers — the anti-slop "seams not borders").
- **`Popover`** — the bead picker, Appearance label-map, project-card autonomy menus, Inbox scope filter.
  Non-modal, dismiss-on-outside, **never sits open obscuring content**.
- **The `FormField` family** — `Field` (label + hint + error wrapper) · `TextInput` · `TextArea` · `Toggle`
  · `RadioRow` (ask/auto) · `MoneyInput` · `Slider` — New-goal + all four Settings pages.
- **`Meter`** (spend-vs-cap) — Settings·Usage + the Hub/Project cost rollups. Its green→amber transition is
  the **single audited green-discipline exception** (P5-R10).

## What Changes

A new capability **`frontend-control-primitives`** (a sibling to `frontend-view-primitives`) — props-only
`view/` components, **React Aria hooks** for behavior (the unstyled `use*` hooks, matching the deployed
`useButton`/`FocusScope` convention — never the `react-aria-components` JSX surface, never a styling-opinionated
library), styled in Tailwind v4 (`@theme` tokens + utilities + `cva`; no raw CSS), each matching the prototype
pixels
(`v2-specs/_design-workspace-orc-ui-v2/project/`) but re-architected as a reusable library component. **Zero
surface wiring** — these import only `domain` *types* + the `cva`/`roleClasses` vocabulary, exactly like the
deployed primitives (dep-cruiser-enforced; `*.stories.tsx` excluded from the view-boundary scan).

- **`SegmentedControl` and `Tabs` are two primitives** with shared `cva` visuals but distinct React-Aria
  bases (`radiogroup` value-swap vs `tablist` panel-swap) and a11y roles (P5-R11).
- **`Modal`/`Sheet` is one component, two presentations** — a `presentation: "dialog" | "sheet"` prop
  selects the desktop centered dialog (dimmed/blurred scrim) vs the mobile pull-up sheet (grabber), both built
  on the React-Aria **overlay hooks** (`useModalOverlay` + `useDialog` + `useOverlay`/`Overlay` +
  `DismissButton` — all exported by the deployed `react-aria`) with focus-trap + `Esc`/scrim dismiss. The
  *viewport selection* is the consuming surface's concern (`useViewport`); the primitive renders what it's told.
- **The `FormField` family carries validation state as props** — the `Field` renders a label/hint/error from
  props; the controls render valid/invalid/disabled/dirty/focus from props. The validation *logic* and form
  *state* live in `domain/` (pure validators) + `hooks/` (the `useForm` pattern, born in the New-goal change
  P5-R9) — **never in `view/`**. These primitives are the props-only controls that `useForm` will drive.
- **The `Meter`'s green→amber goes through the `roleClasses` role-door** (P5-R10): the over/at-cap amber
  reuses the **already-deployed** `--color-budget-overcap` role; the within-cap **green** needs **one new
  role `--color-budget-within`** (the only token this change adds — `--color-budget-alert`/`-overcap` already
  exist in `styles.css`). The `Meter` resolves its fill **only via `roleClasses(...)`** (the precise path),
  **never `treatmentToTone`** (whose codomain is deliberately green-free for chip-fill — it cannot and must
  not carry the within-cap green) and **never an inline amber class**. This is the one audited place cost
  touches status color (§27); green-discipline holds structurally.
- **Every control ships a fixed Storybook story-state matrix proven by visual-regression** (the deployed
  view-primitives gate): default/focus/error/disabled/dirty/empty, the `Meter` within/near/over-cap +
  "no telemetry", the `Modal`/`Sheet` both presentations, the `SegmentedControl`/`Tabs` selected states.

### Out of scope (homed)

- **All surface wiring** — these are unwired primitives; the surfaces (changes 2-11) compose them.
- **The data-shaped organisms** (plan-doc/`MarkdownDoc` renderer, board roster, dependency-aware bead picker,
  ⌘K result rows, the Settings page scaffold compound, the `MenuOptionList` Composer arm) — grown in their
  consuming change per R13/P5-R2 (`MarkdownDoc`→co-planning (6); `MenuOptionList`→Session (8); bead
  picker→Session (8); ⌘K rows→⌘K (9); Settings scaffold→Settings (11)).
- **The `useForm` hook** (P5-R9) — a `hooks/` view-model, born with its first consumer (New-goal, change 4),
  not here (this change ships the props-only controls it will drive).

## Impact

- **New spec:** `frontend-control-primitives`.
- **Affected code:** `app/src/view/components/**` (the new control components + their `*.stories.tsx` +
  `*.test.tsx`), `app/src/view/variants/**` (shared `cva` vocabulary for SegmentedControl/Tabs), `app/src/
  view/roles.ts` (+ the single new `budget-within` row in `ROLE_CLASSES` and the total `TREATMENT_TONE` map),
  `app/src/styles.css` (the single new `--color-budget-within` role — `--color-budget-alert`/`-overcap`
  already exist), `app/src/domain/color-roles.generated.ts` (regenerated to add `budget-within`), the
  Storybook VR baselines.
- **New dep:** **`react-stately`** (the state counterpart to the deployed `react-aria` — the umbrella does
  **not** re-export the `use*State` hooks `useRadioGroupState`/`useTabListState`/`useSliderState`/
  `useToggleState` that `SegmentedControl`/`Tabs`/`Slider`/`Toggle`/`RadioRow` require; verified against the
  installed `react-aria@3.49`). React Aria's overlay + behavior hooks (`useModalOverlay`/`useDialog`/
  `usePopover`/`useButton`/…) + `cva` + `clsx` + `tailwind-merge` are already deployed.
- **Gates:** dep-cruiser clean (props-only; no `gateway`/`hooks`/`@tanstack`/`zustand`; `view ⊀ domain-values`
  with stories excluded); the Storybook visual-regression matrix per control; axe (each control's a11y roles
  — `radiogroup`/`tablist`/`dialog`/`slider`); `tsc --noEmit`; `pnpm -r build` + `pnpm -r lint`; the
  color-role drift/token-existence gate (the new `budget-within` role regenerated into
  `color-roles.generated.ts`); `no-v1-survivors`.
