# frontend-view-primitives Specification

## Purpose
TBD - created by archiving change add-frontend-view-primitives. Update Purpose after archive.
## Requirements
### Requirement: Presentational, props-only View primitives (zero hooks/gateway)
The View layer (`app/src/view/**`) SHALL be **presentational and props-only** — each primitive is a pure
function of its props with no data fetching, no business logic, and **no import of `gateway/**`, `hooks/**`,
`@tanstack/*`, or `zustand`** (dep-cruiser-enforced from the first component; it may import `domain` *types*
and the cva vocabulary only). The change SHALL ship the primitive set the prototype demonstrably repeats:
status atoms (`Dot`, `StatusChip`, `LiveNub`), `Surface`, `MetricCell`, the `Card` shell, `InboxRow`,
`LifecycleRail`, the `Composer` renderer, the terminal-stream block, `CommandTrigger`, `TurnEntry`, and a
Lucide `Icon` wrapper. Single-surface inventory items (board roster, bead picker, Settings primitives, the
rendered-plan document, the command palette) SHALL NOT be built here (no second use yet — Phase 5, with their
screens). Behavior/affordances (focus, listbox/menu/dialog) SHALL use **React Aria** (unstyled hooks), not a
styling-opinionated library.

A **primitive component** SHALL import only domain *types* (the `view ⊀ domain-values` dep-cruiser rule). A
**story** (`*.stories.tsx`) is dev/test scaffolding, not shipped view code — it MAY call domain *values*
(`statusToChip`, `railNodeStates`, `costFigureLabel`) to build realistic fixtures, and SHALL therefore be
**excluded from the view-boundary dep-cruiser scan** (alongside `__fixtures__`/`*.test.ts`). The component
stays props-only; the story supplies the props.

#### Scenario: A primitive is fully specified by props on a fixture
- **WHEN** any primitive is rendered in Storybook from a fixture (no gateway, no hooks present)
- **THEN** it renders its complete state from props alone — if it cannot, it holds logic that belongs in
  domain/hooks (the seam-violation signal)

#### Scenario: The component imports no domain values; the story may
- **WHEN** dep-cruiser scans `view/**`
- **THEN** a primitive component importing a domain *value* fails the `view ⊀ domain-values` rule, while a
  `*.stories.tsx` (excluded from the scan) may call `statusToChip`/`railNodeStates` to build its fixtures

### Requirement: The Composer primitive renders the 7-arm ComposerState union
The `Composer` SHALL be a presentational renderer of the `ComposerState` union (props = the `ComposerState` +
a callback bag `onSend/onQueue/onHalt/onAnswer/onRelaunch`; the container binds identity). It SHALL render:
`OrchestratorDirective` → affordances only, **no text input, no Stop**; `WorkerLive` → Queue + **Stop shown**
(`onHalt`); `WorkerIdle`/`AwaitingText` → Send (free text → `onSend`); `AwaitingChoice` → the **typed answer
affordances** from `state.answers` (`onAnswer` with the `PromptAnswer`), **never a free-text box**; `Stalled`
→ send removed + Halt; `Dead` → relaunch. The "Stop removed, not disabled" rule SHALL hold **structurally**
(only the arms carrying `halt` render a Stop; there is no disabled-Stop anywhere), and the union SHALL be
matched exhaustively with a `never` default.

#### Scenario: A permission await renders typed buttons, not a text box
- **WHEN** the `Composer` receives `AwaitingChoice` with `answers = [Approve, Deny]`
- **THEN** it renders Approve/Deny buttons wired to `onAnswer(AnswerPrompt)`, with no free-text field; an
  `AwaitingText` arm instead renders a free-text Send

#### Scenario: Stop is absent (not disabled) off the live arms
- **WHEN** the `Composer` renders `WorkerIdle`, `AwaitingText`, `AwaitingChoice`, or `OrchestratorDirective`
- **THEN** no Stop control is present in the DOM (removed, never a disabled button)

### Requirement: The terminal-stream block is presentational (parsed lines in; no parser)
The terminal-stream block SHALL be presentational: props are **already-parsed** lines (segments + SGR/glyph),
a cursor position, a tone (`default`/`attention` for the §17.1 amber tint), a top-fade flag, a `reconnected`
seam flag, and a `bead`/`session` variant. It SHALL **NOT contain an ANSI/alt-screen parser or the stream
ring** — those are gateway/hooks logic (3b); the block only renders what it is handed. It SHALL render the
semantic glyphs and the blinking cursor (the `orcblink` animation), the top fade, and an honest reconnected
seam (never a fabricated complete scrollback).

#### Scenario: The block renders a reconnected seam, not a fake-complete buffer
- **WHEN** the block is given `reconnected = true`
- **THEN** it shows the seam marker (the ephemeral bytes were lost) — it does not synthesize missing scrollback

### Requirement: Treatment→class resolution lives in the View
The View SHALL resolve a domain `Treatment` (a `ColorRole`) into utility classes: `roleClasses(role)` → the
full static `text-/bg-/border-/dot` utilities (every role survives precisely — `Stalled` ≠ `Dead`), and
`treatmentToTone(Treatment): ChipTone` → the deliberate lossy many→4 bucketing for the **chip fill only**
(its codomain has **no green**, so green-discipline holds even on the lossy path). Composition uses `cn()`
(`clsx` + `tailwind-merge`). These resolvers live in `view/` (never `domain/`); the shared vocabulary across
the boundary is the `@theme` `--color-*` tier, not a TS module. The `InboxRow` SHALL carry a glyph-per-
`ConditionKind` map (exhaustive, `never`-defaulted) paired with the KIND label and the `inboxSeverity` color.

#### Scenario: A precise role and a bucketed chip both resolve correctly
- **WHEN** `roleClasses("state-stalled")` and `treatmentToTone` are used
- **THEN** the dot/border/text get the precise `state-stalled` utilities (distinct from `state-dead`), the chip
  fill gets its 4-tone bucket, and neither path can emit green for a non-live element

### Requirement: Every primitive ships a story-state matrix proven by visual-regression
Each primitive SHALL ship a fixed Storybook **story-state matrix** covering empty/loading/error/awaiting plus
the agent states it can structurally hit, so the visual-regression gate proves the orchestration states
render: the `Composer`'s **7 arms** (incl. AwaitingChoice—Permission and AwaitingChoice—Menu, and the
`null`/Unknown→AwaitingText safe default); the bead/status arms via `statusToChip` (incl. "REVIEWING · R2");
the `LifecycleRail` done/active/pending mixes; the cost-honesty arms (Known/Estimated/Unavailable); the
stream block's empty/streaming/attention/reconnected; the InboxRow needs-you/FYI/ack + the glyph matrix.

#### Scenario: The composer's exhaustive arms are visual baselines
- **WHEN** the visual-regression gate runs
- **THEN** there is a committed snapshot for each `Composer` arm — the union's exhaustiveness is proven
  visually, and a regression in any arm fails CI

