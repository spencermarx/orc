# Tasks — Phase-5 control primitives

Storybook-first, props-only `view/` components, built on the React-Aria **`use*` hooks** (the deployed
`useButton`/`FocusScope` style — never `react-aria-components`) + the `react-stately` state hooks, Tailwind
v4, matching the prototype (`v2-specs/_design-workspace-orc-ui-v2/project/`) re-architected as library
components. No surface wiring; no data-shaped organisms. Each control: build → Storybook state-matrix → axe →
VR baseline.

## 0. Deps + tokens + shared vocabulary

- [x] 0.0 Add **`react-stately`** to `app/package.json` (the state counterpart to the deployed `react-aria` —
  it does NOT re-export `useRadioGroupState`/`useTabListState`/`useSliderState`/`useToggleState`, verified
  against `react-aria@3.49`); `pnpm install`. (The overlay hooks `useModalOverlay`/`useDialog`/`usePopover`
  ARE in `react-aria`, no dep needed for those.)
- [x] 0.1 Add the **one new** role `--color-budget-within` (→ `var(--palette-green)`) to `app/src/styles.css`
  under the existing `@theme` role tier — **`--color-budget-alert`/`--color-budget-overcap` already exist, do
  not re-add**; regenerate `app/src/domain/color-roles.generated.ts` to include `budget-within` (the
  drift/token-existence gate must stay green).
- [x] 0.2 Extend `app/src/view/roles.ts` — add the **single** `budget-within` row to `ROLE_CLASSES` (green
  utilities: `text-/bg-/border-/dot-budget-within`) and a **non-green** `budget-within` entry to
  `TREATMENT_TONE` (e.g. `neutral`) to keep that `Record<ColorRole,…>` map total (the chip path never uses
  it; the green lives only on the precise `ROLE_CLASSES` path — P5-R10/C2). `budget-overcap` already exists in
  both maps.
- [x] 0.3 Add the shared `SegmentedControl`/`Tabs` `cva` visual vocabulary to `app/src/view/variants/`
  (shared pixels, used by two distinct components — P5-R11).

## 1. Selection controls (P5-R11 — two distinct primitives)

- [x] 1.1 `SegmentedControl` (`view/components/SegmentedControl.tsx`) — `useRadioGroup` + `useRadio` (react-aria)
  + `useRadioGroupState` (react-stately), value-swap; props `{options, value, onChange, size?, disabled?}`;
  shared `cva` visuals. Story-matrix (default/selected/keyboard-focus/disabled) + axe (`radiogroup`/`radio`) +
  VR baselines.
- [x] 1.2 `Tabs` (`view/components/Tabs.tsx`) — `useTabList`/`useTab`/`useTabPanel` (react-aria) +
  `useTabListState` (react-stately), panel-swap; props `{tabs, selected, onSelect, children}`. Story-matrix +
  axe (`tablist`/`tab`/`tabpanel`) + VR baselines.

## 2. Overlays

- [x] 2.1 `Modal` (`view/components/Modal.tsx`) — one component on the react-aria **overlay hooks**
  (`useModalOverlay` + `useDialog` + `Overlay` + `DismissButton`); prop `presentation: "dialog" | "sheet"`
  (centered dimmed/blurred scrim vs pull-up sheet + grabber); focus-trap + `Esc`/scrim dismiss; **no viewport
  logic in the primitive** (P5-R8). Story-matrix (both presentations, open/closing) + axe (`dialog`/
  `aria-modal`) + VR baselines.
- [x] 2.2 `Popover` (`view/components/Popover.tsx`) — `usePopover` + `useOverlayTrigger`
  (react-aria) + `useOverlayTriggerState` (react-stately); non-modal, dismiss-on-outside, placement prop;
  never-obscuring. Story-matrix (open/closed/placements) + axe + VR.

## 3. The FormField family (P5-R9 — props-only; validation state in, logic out)

- [x] 3.1 `Field` (`view/components/Field.tsx`) — label + hint + error wrapper; renders `invalid`/`error` from
  props; the shared semantics for the controls below.
- [x] 3.2 `TextInput` + `TextArea` (`view/components/TextInput.tsx`, `TextArea.tsx`) — React-Aria field
  semantics; `{value, onChange, invalid, error, disabled, placeholder?}`.
- [x] 3.3 `Toggle` (`view/components/Toggle.tsx`) — `useSwitch` (react-aria) + `useToggleState`
  (react-stately); `{checked, onChange, disabled}`.
- [x] 3.4 `RadioRow` (`view/components/RadioRow.tsx`) — the ask/auto two-option row; `useRadioGroup` +
  `useRadioGroupState`.
- [x] 3.5 `MoneyInput` (`view/components/MoneyInput.tsx`) — numeric/currency field on `useTextField`/
  `useNumberField`; `{value, onChange, invalid, error}`; no validation inside (renders error from props).
- [x] 3.6 `Slider` (`view/components/Slider.tsx`) — `useSlider`/`useSliderThumb` (react-aria) +
  `useSliderState` (react-stately), the alert-threshold %; `{value, onChange, min, max, step, disabled}`.
- [x] 3.7 Story-matrix per control (default/focus/error/disabled/dirty) + axe (the field/switch/slider roles)
  + VR baselines; assert each renders its error from props with no `hooks/`/`gateway/` import.

## 4. Table + Meter

- [x] 4.1 `Table` (`view/components/Table.tsx`) — seam-separated rows (no hard dividers); header/row/cell
  slots; props-only. Story-matrix (empty/dense/with-header) + axe (`table`/`row`/`cell`) + VR.
- [x] 4.2 `Meter` (`view/components/Meter.tsx`) — spend-vs-cap; resolves its fill **only** via
  `roleClasses("budget-within")` (green) / `roleClasses("budget-overcap")` (amber) — **never `treatmentToTone`,
  never an inline amber class** (P5-R10/C2); renders the honest "no telemetry · ‹harness›" state (never $0).
  Story-matrix (within/near/over-cap + no-telemetry) + VR baseline on the at-cap state.

## 5. Wiring into the library + gates

- [x] 5.1 Export the new controls from `app/src/view/index.ts` (the library barrel); they import only `domain`
  types + the cva/role vocabulary.
- [x] 5.2 dep-cruiser clean: no `gateway`/`hooks`/`@tanstack`/`zustand` in any control; `view ⊀ domain-values`
  holds (stories excluded from the scan, per the deployed view-primitives rule).
- [x] 5.3 `tsc --noEmit`; `pnpm -r lint`; `pnpm -r build`; the Storybook VR matrix green for every control;
  the axe checks green; the color-role drift/token-existence gate green (the new `budget-within` role);
  `react-stately` declared in `app/package.json`; `no-v1-survivors` green.
- [x] 5.4 `openspec validate add-phase5-control-primitives --strict`.

## 6. Close-out

- [x] 6.1 Update `v2-specs/_planning/phase-5-surfaces-plan.md` Status line: change (1) delivered; (2)
  `add-monitoring-surfaces` next.
- [x] 6.2 Archive: `openspec archive add-phase5-control-primitives --yes`.
