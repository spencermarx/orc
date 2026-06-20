# frontend-control-primitives Specification

## Purpose
TBD - created by archiving change add-phase5-control-primitives. Update Purpose after archive.
## Requirements
### Requirement: Presentational, props-only control primitives (React-Aria-backed, zero hooks/gateway)

The control-primitive set SHALL live in the View layer (`app/src/view/**`) as **presentational, props-only**
components — each a pure function of its props with no data fetching and no business logic, importing **no
`gateway/**`, `hooks/**`, `@tanstack/*`, or `zustand`** (dep-cruiser-enforced; it may import `domain` *types*
and the `cva`/`roleClasses` vocabulary only). Behavior/affordances (focus management, dialog, listbox,
radiogroup, slider, dismiss) SHALL use the **React Aria `use*` hooks** (the deployed `useButton`/`FocusScope`
style) paired with the **`react-stately` state hooks** they require (`useRadioGroupState`/`useTabListState`/
`useSliderState`/`useToggleState` — the `react-aria` umbrella does not re-export these, so `react-stately` is
added as a dep) — never the `react-aria-components` JSX surface, never a styling-opinionated library;
styling SHALL be Tailwind v4 (`@theme` tokens + utilities + `cva`; no raw CSS). The set SHALL be exactly the
**cross-surface generic controls**: `SegmentedControl`, `Modal`/`Sheet`, `Tabs`, `Table`, `Popover`, the
`FormField` family (`Field`, `TextInput`, `TextArea`, `Toggle`, `RadioRow`, `MoneyInput`, `Slider`), and
`Meter`.

**Admission criterion (P5-R2, clarified — see ADR-025).** A control belongs in this foundation when its shape
is **externally pinned** (a WAI-ARIA pattern / standard input) and its variance is **low** — recurrence is
then *presumed* and a second named consumer need NOT exist yet. A control that shares an admitted control
**family**'s contract (the `FormField` family — `FieldValueProps`/`FieldControlProps`/`Field`/`useForm` seam)
is admitted **with the family** on the same basis. A **data-shaped organism** — one whose API is still being
discovered against a *specific* data model or screen — stays per-consumer (grown in its consuming change):
the plan-doc/`MarkdownDoc` renderer, board roster, dependency-aware bead picker, ⌘K result rows, the Settings
page scaffold, the `MenuOptionList` Composer arm. **A named "2nd consumer" is EVIDENCE of genericness, not the
test** — so a zero-variance family member is admitted at one named surface (e.g. `Slider`, named only by
Settings·Usage's alert-threshold), while a single-consumer data-shaped organism is NOT. There SHALL be **no
surface wiring** — these are unwired primitives. A `*.stories.tsx` is dev/test scaffolding excluded from the
`view ⊀ domain-values` dep-cruiser scan; it MAY call domain *values* to build fixtures while the component
stays props-only.

#### Scenario: A control is fully specified by props on a fixture

- **WHEN** any control primitive is rendered in Storybook from a fixture (no gateway, no hooks present)
- **THEN** it renders its complete state from props alone, and dep-cruiser confirms it imports no
  `gateway/`/`hooks/`/`@tanstack/`/`zustand` and no domain *value* (only domain types + the cva/role vocabulary)

#### Scenario: Only the cross-surface generic controls are built; organisms are not

- **WHEN** the change's components are enumerated
- **THEN** they are exactly the generic control set (SegmentedControl, Modal/Sheet, Tabs, Table, Popover, the
  FormField family, Meter) — and no single-consumer organism (MarkdownDoc, bead picker, ⌘K rows, Settings
  scaffold, MenuOptionList) appears

### Requirement: SegmentedControl and Tabs are distinct primitives with distinct semantics

`SegmentedControl` and `Tabs` SHALL be **two separate primitives** — a shared `cva` visual vocabulary is
permitted, but `SegmentedControl` swaps a **value** (React-Aria `radiogroup` semantics) while `Tabs` swap a
**panel** (React-Aria `tablist`/`tab`/`tabpanel` semantics). They SHALL NOT be merged into one component to
match prototype pixels (doing so breaks keyboard semantics and a11y roles).

#### Scenario: The two carry distinct a11y roles

- **WHEN** a `SegmentedControl` and a `Tabs` are rendered and inspected by the a11y test
- **THEN** the `SegmentedControl` exposes `radiogroup`/`radio` roles (selecting a value) and the `Tabs`
  exposes `tablist`/`tab`/`tabpanel` roles (selecting a panel) — keyboard navigation matches each role

### Requirement: Modal/Sheet is one component with two presentations

The `Modal` SHALL be a single component taking a **`presentation: "dialog" | "sheet"`** prop: `dialog`
renders a centered desktop modal over a dimmed/blurred scrim; `sheet` renders a mobile pull-up sheet with a
grabber. Both SHALL be built on the React-Aria **overlay hooks** (`useModalOverlay` + `useDialog` +
`Overlay`/`useOverlay` + `DismissButton`, all exported by the deployed `react-aria`) — giving `role="dialog"`,
focus-trap, `Esc`/scrim dismiss, and **modal isolation via `ariaHideOutside`** (the rest of the tree is set
`aria-hidden`). The Modal SHALL NOT hand-set `aria-modal="true"`: React-Aria deliberately omits it (the
`aria-hidden`-the-outside-tree approach is the robust path; `aria-modal` triggers a known VoiceOver
content-suppression bug), and the primitive trusts the hook rather than re-adding the attribute it removed on
purpose. The component SHALL render the presentation it is given; **selecting which presentation is the
consuming surface's concern** (`useViewport`), not the primitive's — the primitive holds no breakpoint logic.

#### Scenario: One component renders either presentation from a prop

- **WHEN** the `Modal` is rendered with `presentation="dialog"` and again with `presentation="sheet"`
- **THEN** the same component renders the centered-scrim dialog and the pull-up sheet respectively, both
  `role="dialog"` with focus-trap + dismiss and the rest of the tree `aria-hidden` (modal isolation via
  `ariaHideOutside`, no manual `aria-modal`), and neither variant reads a viewport/matchMedia value itself

### Requirement: The FormField family carries validation state as props; logic stays out of the View

Each control in the `FormField` family SHALL render its valid/invalid/disabled/dirty/focus appearance and its
error message **from props**, holding **no validation logic and no form state in `view/`**. The family is the
`Field` label/hint/error wrapper plus `TextInput`, `TextArea`, `Toggle`, `RadioRow`, `MoneyInput`, and
`Slider`. The validators SHALL be pure `domain/` functions and the form state + submit orchestration SHALL be
the `hooks/` `useForm` pattern (built with its first consumer, the New-goal surface) — never in `view/`.

The shared contract is a typed base, not a per-control re-declaration: `FieldValueProps<T>` =
`{value, onChange, disabled?}` (the value/edit half) and `FieldControlProps<T>` extends it with
`{invalid?, error?}` (the inline-error half). Controls that render an inline error (`TextInput`, `TextArea`,
`MoneyInput`, `RadioRow`) SHALL extend `FieldControlProps<T>`; a control that surfaces validation at the form
level rather than inline (`Slider` — values clamp, never reject) SHALL extend only `FieldValueProps<T>` so its
type makes **no error claim it would ignore** (honest typing); `Toggle` (a boolean switch with no error state)
is the documented exception that extends neither. **Labelling SHALL be legible in the prop name**: a control
whose accessible name is a *visible* `<label>` (Mode A — `TextInput`/`TextArea`/`MoneyInput`) takes `label`;
a control whose accessible name is *announced only* (Mode B — `RadioRow`/`Toggle`/`Slider`, named via the
React-Aria hook's `aria-label`) takes `ariaLabel`. The base SHALL be re-exported from the `view/` barrel so
the later `useForm` consumes it without a deep import.

#### Scenario: A field renders an error from props, holding no logic

- **WHEN** a `Field`-wrapped `MoneyInput` is given `invalid=true` + `error="must be ≥ 0"` via props
- **THEN** it renders the error treatment and message from those props alone — it performs no validation
  itself, and dep-cruiser confirms no `hooks/`/`gateway/` import

### Requirement: The Meter's green→amber resolves only through a role-door

The `Meter` (spend-vs-cap) SHALL resolve its green→amber fill **only through the `roleClasses(...)` role-door**
(the precise per-role utility path), **never through `treatmentToTone`** (whose `ChipTone` codomain is
deliberately green-free and therefore cannot carry the within-cap green) and **never an inline amber utility
class** — it is the single audited exception to green-discipline (cost is otherwise never colored). The
over/at-cap amber SHALL reuse the **already-deployed** `--color-budget-overcap` role; the within-cap **green**
SHALL be the **one new role `--color-budget-within`** (→ green) added to the `@theme` tier + `ROLE_CLASSES`
and regenerated into `color-roles.generated.ts` (the token-existence/drift gate covers it; `budget-within`
also takes a non-green `TREATMENT_TONE` entry to keep that map total, harmless since no chip uses it). The
`Meter` SHALL also render an honest **"no telemetry · ‹harness›"** state (never `$0`, never a green bar)
where cost is unavailable.

#### Scenario: The at-cap meter colors via roleClasses, not an inline class or the chip-tone path

- **WHEN** the `Meter` crosses its cap and renders amber
- **THEN** the amber comes from `roleClasses("budget-overcap")` (a committed VR baseline on the at-cap state),
  the within-cap green from `roleClasses("budget-within")`, neither via `treatmentToTone`, and no inline amber
  class appears in the `Meter` source — while a non-telemetry harness renders "no telemetry · ‹harness›", not
  `$0`

### Requirement: Every control ships a visual-regression story-state matrix

Each control primitive SHALL ship a fixed Storybook **story-state matrix** covering the generic
default/focus/error/disabled/dirty/empty states plus its control-specific states — the `Meter`
within/near/over-cap + no-telemetry; the `Modal`/`Sheet` both presentations; the `SegmentedControl`/`Tabs`
selected + keyboard-focus; the `Table` empty/dense/with-header; the `Popover` open/closed/placement — so the
visual-regression gate proves each state renders and a regression in any state fails CI. Each control SHALL
also pass an axe check asserting its React-Aria roles.

#### Scenario: Each control's states are committed visual baselines

- **WHEN** the visual-regression gate runs
- **THEN** there is a committed snapshot for each control's state-matrix entry (incl. the Meter at-cap, the
  Modal/Sheet presentations, the SegmentedControl/Tabs selected states), and axe confirms each control's roles

