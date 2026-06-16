# Change: Add the frontend View primitives + Storybook (Phase-4 change 3a)

## Why

Phase-4 changes (1) tokens+enforcement and (2) Domain+gateway are done. The board split the planned change (3)
"primitives + ComposerState + Storybook" along the **render/logic seam** into **3a / 3b / 3c** (the bundle was
over-scoped — a single change couldn't keep its gate non-vacuous across a toolchain, ~8 primitives, an ANSI
parser, and the DAG; and each has a distinct risk profile). **This is 3a: the View layer — presentational,
props-only primitives proven in Storybook with visual-regression.** It is the change that *proves the
render/logic seam*: zero hooks, zero gateway, zero `@tanstack` — every primitive is told its whole story
through props on a fixture. The hooks bridge + the ANSI parser + the bead-card molecule are **3b**; the
dependency-graph DAG is **3c**. The scope below is board-resolved (decomposition, the primitive set under
R13, the typed-primitive anti-slop enforcement, the Treatment→class seam, the a11y-lib choice, and a domain
+ wire gap — see `design.md`).

## What Changes

- **ADD `frontend-view-primitives`** — the presentational primitive set (props-only, React, no logic): status
  atoms (`Dot`, `StatusChip`, `LiveNub`), `Surface`, `MetricCell`, `Card` shell, `InboxRow` (with the
  glyph-per-`ConditionKind` map), `LifecycleRail` (data-driven over `railNodeStates`), the **`Composer`
  renderer** (renders the 7-arm `ComposerState` union — the keystone), the **terminal-stream block** (props =
  *already-parsed* lines + cursor + tone + reconnected-seam — **the ANSI parser is NOT here, it is 3b**),
  `CommandTrigger`, `TurnEntry`, and the Lucide `Icon` wrapper. Plus the **Treatment→class resolution** in
  `view/` (`roleClasses(ColorRole)` for dot/border/text + `treatmentToTone(Treatment): ChipTone` for the
  green-free chip fill), and `cn()` (`clsx` + `tailwind-merge`, deferred from change 1). Built **Storybook-
  first**: every primitive ships a fixed **story-state matrix** (empty/loading/error/awaiting + the agent
  states — the `Composer`'s 7 arms incl. AwaitingChoice, the bead/status arms, the rail states, cost honesty,
  the reconnected seam). Behavior/affordances use **React Aria** (unstyled hooks — Radix's imposed markup/
  styling fights token-purity). **Zero hooks/gateway/`@tanstack` imports** (dep-cruiser-enforced from the
  first component).
- **MODIFY `frontend-architecture-enforcement`** — the anti-slop register's **typed-primitive + visual-
  regression tiers now LAND** (they were deferred from change 1 pending rendered subjects): the typed-primitive
  encodings (`StatusChip`=tinted-chip/no-pill + no-green; `LiveNub`=green-discipline role-door; `Surface`=
  no-box-in-box; `CommandTrigger`=⌘K-is-a-button; `TurnEntry`=no-chatbot-bubbles), and the **Storybook
  visual-regression gate** (`@storybook/test-runner` Playwright snapshots, in-repo baselines — NOT Chromatic;
  fonts pinned, animations frozen in snapshot runs) + **axe + RTL**, covering the layout-composition rules
  (no-box-in-box, no-floating-card-soup, no-dead-vertical-space) as visual-regression baselines.
- **MODIFY `frontend-domain`** — fix the **`AwaitingChoice` shape** (currently lossy — `AnswerOption` is a
  tag-only `{answer:"Choice"}` with no index/label): it SHALL carry **enumerated `{label, answer: PromptAnswer}`
  choices** (incl. `Choice{index}`/`Text`) so the `Composer` primitive renders faithful typed affordances.
  Permission → `[Approve, Deny]` (derivable). **Menu options are NOT on the wire** (`AgentAwaitingInput{run,
  kind}` carries only the `AwaitingKind`) — that is a **backend read-projection gap escalated as a follow-up**
  (do not fake a menu; see Impact); the type is ready for the options once the wire carries them.

## Impact

- **New capability spec:** `frontend-view-primitives`. **Modified:** `frontend-architecture-enforcement`
  (typed-primitive + visual-regression tiers land; Storybook/axe/RTL gate), `frontend-domain` (AwaitingChoice
  shape). No backend touched by 3a; no migration; the wire `protocol` is consumed unchanged.
- **`app/` changes:** populate `app/src/view/**` (primitives + `roleClasses`/`treatmentToTone` + the glyph
  map); add Storybook 8 (Vite) + `@storybook/test-runner` + axe/RTL + `react-aria` + `tailwind-merge`/`clsx`;
  vendor the pinned fonts for deterministic snapshots; fix `app/src/domain/composer.ts`'s `AnswerOption`.
- **CI gates added:** types → eslint/dep-cruiser (the view⊀hooks/gateway/@tanstack boundary, exercised by the
  first real components) → **Storybook visual-regression** (every primitive's story-state matrix) → **axe + RTL**.
- **Escalated wire gap (do not fake):** `AgentAwaitingInput` carries no Menu options, so a Menu await's choices
  are unrenderable — homed as a **small backend read-projection follow-up** (surface the menu options on the
  await fact). Permission awaits are fully renderable now; Menu renders its shape pending the options source.
- **R13 evictions (out of scope — Phase 5, no 2nd use yet):** the architecture-board roster, the dependency-
  aware bead picker, all Settings primitives (money input, threshold slider, scope selector, NL-hook field,
  label-map popover), the rendered-plan document, the ⌘K command palette — each appears in exactly one Phase-5
  surface; built *with* that screen.
- **Deferred to 3b/3c:** the hooks bridge + TanStack(passive cache)/Zustand + the **ANSI/alt-screen parser**
  + the bead-card molecule + the Dock wiring → **3b** (`add-frontend-hooks-and-stream`); the **dependency-graph
  DAG** (dagre + custom centerline-mirror, golden-layout snapshots) → **3c** (`add-frontend-dependency-graph`);
  the actual screens (Hub/Inbox/Project/Goal/Session/Settings) → Phase 5; light theme → Phase 8.
