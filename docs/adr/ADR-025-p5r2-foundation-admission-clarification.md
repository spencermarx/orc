# ADR-025: P5-R2 foundation-admission clarified — externally-pinned/low-variance + family membership, not a 2nd-consumer headcount

- **Status:** **Accepted**
- **Source of truth:** [`frontend-control-primitives`](../../openspec/specs/frontend-control-primitives/spec.md) (the `add-phase5-control-primitives` change, archived 2026-06-19; this ADR records a round-4 architecture-board clarification of its admission criterion, folded back into the live spec).
- **Supplements / extends:** the P5-R2 board resolution in [`v2-specs/_planning/phase-5-surfaces-plan.md`](../../v2-specs/_planning/phase-5-surfaces-plan.md) §1; [ADR-012](ADR-012-layered-react-storybook-first.md) (the Storybook-first props-only primitive discipline this foundation change applies) and [ADR-008](ADR-008-anti-slop-typed-primitives.md) (the typed-primitive + green-discipline vocabulary the `Meter` role-door + the control cva set extend).

## Context
The `Slider` primitive was flagged in three consecutive review rounds: it has exactly **one** named surface
consumer today (Settings·Usage's alert-threshold %), and a *literal* reading of P5-R2's "consumed by 2+ later
surface changes" clause says single-consumer controls defer to their consuming change. Each round deferred the
question rather than resolving it — a gate firing three times with the answer "keep" every time is a
**miscalibrated gate**, not a recurring defect. An architecture board (lead architect · lead frontend engineer
· Kent Dodds · Martin Fowler) convened to resolve it and converged unanimously.

The board's diagnosis: the "2nd consumer" clause was being applied as a **headcount census** when its purpose
is to detect **speculative generality** — building an abstraction before its shape is understood. A
single-thumb range input has *zero* shape uncertainty (its API is pinned by the WAI-ARIA slider pattern via
React-Aria's `useSlider`); there is no wrong-abstraction risk to defer. Deferring it would only guarantee the
first Settings change re-mints a **divergent** one-off (different thumb geometry, inline green instead of the
role-door, validation inline instead of form-level) — the exact duplication the foundation exists to prevent.
Fowler explicitly recanted his round-1/2 YAGNI dissent (as he had earlier on `FieldControlProps<T>`): YAGNI
bars *presumptive* features you're guessing at, not standard controls whose recurrence is foreseeable.

## Decision
**Admission criterion (replaces the headcount reading).** A control belongs in the cross-surface foundation
when **(a)** its shape is *externally pinned* (a WAI-ARIA pattern / standard input) and its variance is low —
recurrence is then presumed and no 2nd named consumer need exist yet — **or (b)** it shares an admitted control
**family**'s contract (the `FormField` family's `FieldValueProps`/`FieldControlProps`/`Field`/`useForm` seam),
in which case it is admitted *with the family*. A **data-shaped organism** — API still discovered against a
specific data model/screen (MarkdownDoc, board roster, bead picker, ⌘K rows, Settings scaffold, MenuOptionList)
— stays per-consumer. **A named "2nd consumer" is evidence of genericness, not the test.** Worked example:
`Slider` (one named surface, zero variance, family member) is **in**; a one-screen data-shaped organism is
**out** even with a plausible future second use.

**Two corollary fixes shipped with the clarification** (the board's "build it the right way, completely"):
1. **Honest typing.** `Slider` extends only `FieldValueProps<T>` (`{value, onChange, disabled}`), not
   `FieldControlProps<T>` — a range surfaces validation at the *form* level (values clamp, never reject), so
   its type makes no `invalid`/`error` claim it would silently ignore. `Toggle` (boolean switch) extends
   neither (documented exception); the four inline-error controls extend `FieldControlProps<T>`.
2. **Legible labelling.** The accessible-name prop encodes the Mode-A/Mode-B split: visible-`<label>` controls
   (`TextInput`/`TextArea`/`MoneyInput`) take `label`; announced-only controls (`RadioRow`/`Toggle`/`Slider`)
   take `ariaLabel`. The `Table` `ColumnAlign` axis is completed to `left | right | center`.

## Consequences
- The "Slider has one consumer" objection is closed at its source (the rule wording + an in-file admission
  note in `Slider.tsx`), so it cannot re-litigate. The gate keeps its teeth on genuine speculative organisms.
- The foundation form-control vocabulary is *complete* (number-by-typing **and** number-by-dragging), so no
  consuming surface mints a divergent slider.
- No deferral, no rewrite: a props-only retype + a prop rename + a one-member enum extension. The change
  remains a pure addition under the direct-cutover discipline.
