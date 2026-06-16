## Context

Phase-4 change (3a): the View layer — presentational, props-only primitives proven in Storybook. Changes (1)
tokens+enforcement and (2) Domain+gateway are done (the domain owns all discriminant logic — `composerStateFor`,
`dockSourceFor`, `statusToChip`, `railNodeStates`; the gateway is the framework-agnostic observable). A
4-member board (architect · frontend/design-systems · AI-eng · Fowler) deliberated; this records the converged
decisions.

## The decomposition (board-resolved): change (3) → 3a / 3b / 3c

The planned change (3) "primitives + ComposerState + Storybook" was over-scoped (a toolchain + ~8 primitives
+ an ANSI parser + the DAG, with three different risk profiles and gates). Split on the **render/logic seam**:

- **3a (this change) — `add-frontend-view-primitives`:** the View layer, props-only, Storybook + visual-
  regression, **zero hooks/gateway**. Proves the seam.
- **3b — `add-frontend-hooks-and-stream`:** the Hooks bridge (`useSyncExternalStore` over the gateway
  observable → TanStack *passive* cache + Zustand ephemeral ring/connection state), the **ANSI/alt-screen
  parser** (gateway/hooks layer — feeds parsed lines to 3a's stream block), the bead-card molecule, the Dock
  wiring.
- **3c — `add-frontend-dependency-graph`:** the DAG layout component (dagre for layered L-R + a **custom
  centerline-mirror post-layout transform** + 90° mobile rotation; golden-layout snapshot tests — its own
  t-spec gate).

Sequencing: **3a → 3b → 3c** (3b wires 3a's proven primitives; 3c reuses 3a's Surface/card vocab). One reason
to split rather than one phased change: the gates are distinct and each must be non-vacuous (Storybook visual-
regression for 3a; the reducer/transport for 3b; golden-layout for 3c). Organisms (the screens) stay Phase 5.

## Decisions

- **The View/Hooks seam is the fracture line, and 3a enforces it.** View = presentational, **props-only**,
  zero `gateway`/`@tanstack`/hooks imports (dep-cruiser, landed from the first component). Storybook-first is
  the mechanical enforcement: **if a primitive cannot be told its whole story through props on a fixture, it
  has logic it shouldn't** — that's the failure signal. The domain already owns the derivations, so a primitive
  renders a `ComposerState`/`DockSource`/`Treatment`, it never derives one.
- **R13 primitive set (proven by the prototype's demonstrated repetition, NOT the §30 inventory wishlist).**
  Build now: the status atoms (`Dot`, `StatusChip`, `LiveNub`), `Surface`, `MetricCell`, `Card` shell,
  `InboxRow`, `LifecycleRail`, the `Composer` renderer, the terminal-stream block (presentational), `CommandTrigger`,
  `TurnEntry`, the Lucide `Icon` wrapper. **Evict to Phase 5** (single-surface, no 2nd use): board roster, bead
  picker, all Settings primitives, the rendered-plan document, ⌘K. The card family is the one justified molecule
  seed; the bead **mini-terminal card** composite is 3b (it composes the stream block over live data).
- **Typed-primitive anti-slop enforcement (R12 Tier A — lands here with rendered subjects):** `StatusChip`
  consumes the `tone` cva (codomain `{info,attention,danger,neutral}` — **no green, no saturated-fill**, so a
  pill is un-typeable); green is reachable only via `LiveNub`/role-doors (green-discipline structural);
  `Surface` exposes only the elevation/seam steps (no-box-in-box); `CommandTrigger` is a `<button>` (no input
  shape); `TurnEntry` is a terminal entry (no bubble/avatar props). **Tier B (visual-regression baselines):**
  no-box-in-box, no-floating-card-soup, no-dead-vertical-space — proven by pixel baselines, not types.
- **Treatment→class resolution lives in `view/` (domain ⊀ view holds).** `roleClasses(role: ColorRole)` →
  `{text,bg,border,dot}` full static utility strings (every role survives precisely — Stalled ≠ Dead);
  `treatmentToTone(Treatment): ChipTone` is the **deliberate lossy** many→4 bucketing for the chip *fill* only
  (cannot return green — green-discipline holds even in the lossy path). Compose via `cn()` (`clsx` +
  `tailwind-merge`, added here). The shared vocabulary that keeps the boundary clean is the `@theme` `--color-*`
  tier, not a TS module.
- **Storybook + visual-regression toolchain (R10).** Storybook 8 (Vite) + **`@storybook/test-runner`**
  (Playwright/Chromium, **in-repo baselines — NOT Chromatic**, offline/deterministic). Determinism harness:
  **fonts pinned** (vendored woff2, `document.fonts.ready` gate), **animations frozen in snapshot runs**
  (`orcblink`/`orcpulse` neutralized via a `[data-snapshot]` `@layer` rule; the animations themselves asserted
  by a separate interaction story, not pixel-diff), fixed viewport (+ a mobile viewport), near-zero diff
  threshold. The five-gate spine: types → eslint/dep-cruiser → visual-regression → RTL+axe → (the scripted
  browser lane is 3b/Phase-5, primitives only seed it).
- **`Composer` primitive — the 7-arm renderer (R3).** Props = `ComposerState` + a callback bag
  (`onSend/onQueue/onHalt/onAnswer/onRelaunch`); the container (Phase 5) binds identity. Per arm:
  `OrchestratorDirective` → affordances only, **no input**; `WorkerLive` → Queue + **Stop shown** (`Halt`);
  `WorkerIdle`/`AwaitingText` → Send (free text); `AwaitingChoice` → **typed answer buttons** (`AnswerPrompt`),
  never a free-text box; `Stalled` → send removed + Halt; `Dead` → relaunch. **"Stop removed, not disabled"
  falls out structurally** (only WorkerLive/Stalled carry `halt`; no `disabled` Stop anywhere). "You · took
  over" is a derived transcript-turn tag, not a composer arm.
- **a11y lib: React Aria (unstyled hooks), not Radix** (Architect's fork B). Radix ships markup + data-attr
  styling that fights seams-not-borders + token-purity; React Aria gives behavior/focus with zero imposed
  DOM/CSS — for the AwaitingChoice affordances, future menus/dialogs/tabs, keyboard-first.

## Two gaps (one fixed here, one escalated)

- **`AwaitingChoice` is lossy (fixed in 3a, MODIFY `frontend-domain`).** `composer.ts`'s `AnswerOption` is a
  tag-only `{answer:"Choice"}` (no index/label); the wire `PromptAnswer` has `Choice{index}`/`Text`. Fix the
  union to carry **enumerated `{label, answer: PromptAnswer}`** so the `Composer` renders faithful affordances.
  Permission → `[{Approve},{Deny}]` (derivable). The primitive renders whatever `answers` it's given.
- **Menu options are NOT on the wire (escalate — do not fake).** `AgentAwaitingInput{run, kind: AwaitingKind}`
  carries only the kind; a Menu await's actual options are absent. So Menu choices are unrenderable until the
  daemon surfaces them. **Home a small backend read-projection follow-up** (the menu options on the await fact)
  — the same class as `add-ui-read-projections`. 3a renders Permission fully and models Menu's shape; it does
  **not** fall back to free-text into a menu (R3 forbids it).

## Risks

- **Logic leaking into the View** (the classic failure) — esp. the temptation to put the ANSI parser in the
  stream block. *Mitigation:* the parser is 3b (gateway/hooks); 3a's stream block takes parsed lines as props;
  Storybook-first + the dep-cruiser view-boundary catch leaks.
- **Snapshot flakiness.** *Mitigation:* pinned fonts + frozen animations + fixed viewport + near-zero threshold.
- **Premature abstraction from the §30 inventory** (Fowler's highest-rework-risk). *Mitigation:* the R13
  evictions — build only the prototype-repeated primitives; single-surface items wait for their Phase-5 screen.

## Audit revisions (applied after scaffolding)

An adversarial audit confirmed clean grounding (the lossy `AnswerOption`, the 7 arms, `PromptAnswer`'s
`Choice{index}`, the Menu-options wire gap, the green-free `ChipTone`) and verbatim MODIFIED titles, and
applied three fixes: **(1, blocking)** the **stories↔dep-cruiser collision** — stories that call domain
*values* (`statusToChip`/`railNodeStates`/`costFigureLabel`) to build fixtures would trip the
`view ⊀ domain-values` rule, and `.stories.tsx` wasn't excluded from the scan; resolved by keeping
**components type-only** while **excluding `*.stories.tsx`** from the view-boundary scan (a story is dev
scaffolding, like a fixture/test). **(2)** the **determinism harness** also pins a **fixed clock + literal
ids/timestamps** in fixtures (+ frozen cursor opacity), not just fonts+animations. **(3)** added a
**CommandTrigger Rejected/error** story-state (proving `commandOutcomeTreatment`'s inline-error surface).

## Deferred (homed)

3b: hooks bridge + TanStack(passive)/Zustand + ANSI parser + bead-card molecule + Dock. 3c: the DAG. Phase 5:
all screens + the evicted single-surface primitives. Phase 8: light theme. Backend follow-up: the Menu-options
wire addition.
