# Design — Phase-5 control primitives

The foundation change (1) of Phase 5. It adds the cross-surface generic control primitives the operator
surfaces compose on, Storybook-first and props-only. Board-resolved in `phase-5-surfaces-plan.md` (P5-R2,
R7, R8, R9, R10, R11). This document records the patterns that span the set; per-control pixel details
follow the prototype (`v2-specs/_design-workspace-orc-ui-v2/project/`) and are local to each component.

## Why a foundation change (and where the line is)

The board split on "foundation vs YAGNI" and the synthesis (P5-R2) is: build the **generic, low-variance
controls with a known second consumer** here; grow **data-shaped, single-consumer organisms** in their
surface change. The test, applied to each candidate:

- **In (foundation):** `SegmentedControl` (5 surfaces), `Modal`/`Sheet` (4), `Tabs` (2), `Table` (2),
  `Popover` (4), the `FormField` family (New-goal + 4 Settings), `Meter` (3). Each is a generic control whose
  shape does **not** vary by consumer in risky ways — matching the prototype pixels is the spec, and a second
  consumer is already known. Building them once prevents divergent ad-hoc duplicates across parallel surface
  changes (the real DRY risk).
- **Out (per-consumer):** `MarkdownDoc`/plan-doc renderer (only §16), `MenuOptionList` Composer arm (only
  Session), the dependency-aware bead picker (only Session), the ⌘K result rows (only ⌘K), the Settings page
  scaffold compound (only Settings). Each is single-consumer and data-shaped; hoisting it now is speculative
  generality (Fowler's caution) — it grows Storybook-first inside its consuming change, where its real data
  shape is pinned.

This mirrors Phase-4's `add-frontend-view-primitives` precedent exactly: a primitive change with a
Storybook-VR + axe + dep-cruiser gate is non-vacuous (it is how 3a shipped), and it de-risks the controls
before the surfaces depend on them.

## The patterns that span the set

### Props-only, React-Aria-backed (the deployed view convention)
Each control is a pure function of its props — no `gateway`/`hooks`/`@tanstack`/`zustand` imports (dep-cruiser
from the first component), importing only `domain` *types* + the `cva`/`roleClasses` vocabulary. Behavior
(focus management, dialog/listbox/radiogroup/slider semantics, dismiss) uses the **React Aria `use*` hooks**
(matching the deployed `useButton`/`FocusScope` style) — never the `react-aria-components` JSX surface, never
a styling-opinionated library — exactly as the deployed `frontend-view-primitives` spec mandates. Note: the
behavior hooks pair with **`react-stately` state hooks** (`useRadioGroupState`/`useTabListState`/
`useSliderState`/`useToggleState`) which the `react-aria` umbrella does **not** re-export — `react-stately` is
added as a dep (the overlay hooks `useModalOverlay`/`useDialog`/`usePopover` *are* in `react-aria`).
Styling is Tailwind v4 (`@theme` tokens + utilities + `cva`); no raw CSS. `*.stories.tsx` are excluded from
the `view ⊀ domain-values` scan (they may call domain values to build fixtures); the component stays
props-only.

### SegmentedControl ≠ Tabs (P5-R11)
The prototype renders them with similar pixels, but they are **different concepts**: `SegmentedControl` swaps
a *value* (a `radiogroup` — e.g. Engineer|Reviewer|Split, Draft/Extend/Critique, Bento⇄Graph) while `Tabs`
swaps a *panel* (a `tablist` — Active/History, Document/Decisions). Merging them to "match pixels" would break
keyboard semantics and a11y roles. **Two primitives, a shared `cva` visual vocabulary, distinct React-Aria
bases** (`useRadioGroup` vs `useTabList`). This is the one place the visual similarity most tempts a wrong
abstraction.

### Modal/Sheet — one component, two presentations (P5-R8 at the primitive level)
A single `Modal` component takes `presentation: "dialog" | "sheet"`: `dialog` = the desktop centered modal
over a dimmed/blurred scrim; `sheet` = the mobile pull-up sheet with a grabber. Both are built on the
React-Aria **overlay hooks** — `useModalOverlay` + `useDialog` + `Overlay`/`useOverlay` + `DismissButton`
(all exported by the deployed `react-aria`, the `useButton` hooks style) — giving focus-trap, `Esc`/scrim
dismiss, and `role="dialog"`/`aria-modal`. The primitive renders what it's told; the *viewport selection*
(`useViewport` → which presentation) is the consuming surface's concern (the deployed `Dock` `variant`
pattern). This keeps "one VM, two presentations" intact without the primitive knowing about the breakpoint.

### The FormField family — validation state in, logic out (P5-R9)
`Field` is the label + hint + error wrapper; `TextInput`/`TextArea`/`Toggle`/`RadioRow`/`MoneyInput`/`Slider`
are the controls. They render valid/invalid/disabled/dirty/focus **from props** — the validation *logic* (pure
validators) lives in `domain/`, and the form *state* + submit orchestration lives in the `hooks/` `useForm`
pattern (born with New-goal, change 4). The controls here are exactly the props-only inputs `useForm` will
drive; building them now, fully Storybook-proven in every state, means the form hook later wires
already-correct controls. No logic leaks into `view/`; no fifth layer (P5-R7).

### The Meter green→amber via a role-door (P5-R10)
Cost is never colored except the spend-vs-cap `Meter`, where green→amber at the threshold is *semantically
required* (§27). This is the single easiest green-discipline breach (a developer reaching for an inline amber
class). It is structurally prevented through the **`roleClasses` role-door** (the precise per-role utility
path). The over/at-cap amber **reuses the already-deployed `--color-budget-overcap` role** (`styles.css` +
`roles.ts` `ROLE_CLASSES`/`TREATMENT_TONE` + `color-roles.generated.ts` already carry `budget-alert`/
`budget-overcap`); the within-cap **green** needs the **one new role `--color-budget-within`** (→
`--palette-green`) added to `styles.css`, `ROLE_CLASSES` (green utilities), and regenerated into
`color-roles.generated.ts`. **The `Meter` resolves its fill only via `roleClasses("budget-within")`/
`roleClasses("budget-overcap")` — NOT via `treatmentToTone`**, whose `ChipTone` codomain is deliberately
**green-free** (the chip-fill lossy path) and therefore *cannot* carry the within-cap green; routing the
Meter through it would defeat the green bar. (`budget-within` still needs a `TREATMENT_TONE` entry to keep
that map total over `ColorRole` — it buckets to a **non-green** tone like `neutral`, harmless since no chip
uses it; the green lives only on the precise `roleClasses` path.) The at-cap state is a committed VR baseline
+ a lint/dep-cruiser-audited exception; the `Meter` also renders the honest "no telemetry · ‹harness›" state
(never $0 / never a green bar where cost is unavailable).

### Story-state matrices proven by visual-regression
Each control ships a fixed Storybook story-state matrix (the deployed view-primitives gate): the generic
default/focus/error/disabled/dirty/empty, plus the control-specific states — `Meter` within/near/over-cap +
no-telemetry; `Modal`/`Sheet` both presentations; `SegmentedControl`/`Tabs` selected + keyboard-focus;
`Table` empty/dense/with-header; `Popover` open/closed/placement. The VR gate proves every state renders; a
regression fails CI.

## Risks

1. **SegmentedControl/Tabs conflation** (P5-R11) — the highest-likelihood wrong abstraction. Mitigation: two
   primitives from the start, shared `cva`, distinct React-Aria bases + distinct axe role assertions
   (`radiogroup` vs `tablist`) in the test matrix.
2. **The Meter green-discipline breach** — an inline amber class. Mitigation: the `--color-budget-*`
   role-door is the only path; a VR baseline on the at-cap state + the token-existence/drift gate catch a
   raw-class regression.
3. **Over-building the FormField family** before `useForm` exists — building controls whose prop shape the
   form hook can't drive. Mitigation: the controls render purely from validation-state props (the shape
   `useForm` will pass: `value/onChange/invalid/error/disabled`); no control assumes a form context. They are
   verifiable in isolation and the New-goal change (4) wires them via `useForm` without reshaping them.
4. **Scope creep into organisms** — the temptation to build the Settings scaffold / bead picker / MarkdownDoc
   here. Mitigation: P5-R2's line is explicit and these are listed out-of-scope; they grow per-consumer.
