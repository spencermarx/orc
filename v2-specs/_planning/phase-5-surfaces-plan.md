# Phase 5 — Operator surfaces (responsive desktop + mobile) — DURABLE PLAN

> This is the **persistent reference** for Phase 5, not a one-shot hand-off. Per-change `/openspec:apply`
> hand-offs live in the rolling `next-prompt.md`; this doc is the back-reference (mirrors
> `phase-4-frontend-plan.md`). **Status (2026-06-19):** Phases 1-4 COMPLETE; the Phase-5 backend predecessor
> sweep (`add-phase5-backend-predecessors`, BF-1…6) DELIVERED & ARCHIVED. Phase-5 decomposition resolved by
> the architecture board (lead architect · lead frontend engineer · design-systems/composition lead ·
> Fowler). **Change (1) `add-phase5-control-primitives` DELIVERED** (the cross-surface generic controls —
> SegmentedControl/Tabs/Modal/Popover/the FormField family/Table/Meter — built once, Storybook-first,
> props-only, all states VR+axe-gated; `react-stately` + the `--color-budget-within`/`--shadow-overlay`
> tokens added). **Next: change (2) `add-monitoring-surfaces`** (Hub + Project).

## 0. What Orc is, and where this sits

Orc is a local-first React 19 + Vite + Tailwind v4 SPA on a COMPLETE Rust daemon (`orcd`). Phase 5 builds the
**operator surfaces** — the real screens — on the Phase-4 foundation: the gateway observable
(`useSyncExternalStore`, no TanStack Query/Zustand — ADR-019), ~17 hooks, the full `view/` primitive +
molecule + shell library (incl. `Composer`/`TerminalStream`/`BeadCard`/`DependencyGraph`/`InboxRow`/
`LifecycleRail`/`Dock`/both `LayoutShells`), the TanStack Router (flat `hub`/`inbox`/`project`/`goal`/`bead`
mains — `hub`/`inbox`/`project` are `PlaceholderMain`; `goal`/`bead` minimally live from 4b R10), and the
`domain/` strategy modules. Direct-cutover greenfield: **no `v2`, no dead code**; the placeholder mains are
**replaced** (not annotated) as each surface lands.

**Authoritative sources.** Design SoT for behavior/IA: `v2-specs/Orc Design Specification.md` §11-23 (the
surfaces) + §29 (the mobile parity matrix). **VISUAL** SoT: the prototype `v2-specs/_design-workspace-orc-ui-v2/
project/` — **MATCH its pixels, but port ALL styles to Tailwind v4** (`@theme` tokens + utilities + `cva`; no
raw CSS) AND **re-architect the components** (don't copy the prototype's structure) into a Storybook-driven
library (Kent Dodds composition; Fowler/Qiu render-logic separation). The deployed wire (post-sweep) is the
frozen `@orc/protocol` surface you build against (re-walk `protocol/bindings/*.ts` to confirm shapes).

## 1. THE BOARD RESOLUTIONS (binding)

**P5-R1 [seam → the whole decomposition]. Cut Phase 5 along the R2 `DockSource` seam.** The real conceptual
fault line is read-only **OrchestratorSurface** surfaces (War-Log fold + Inbox triage + command affordances,
**no transcript, no free-text composer**) vs live **AgentRun** surfaces (live transcript + the full
`ComposerState` machine). Group/split changes along it; never mix the two postures in one change (the gate
would prove nothing in particular).

**P5-R2 [MAJOR → foundation vs YAGNI]. ONE small foundation change for the genuinely cross-surface GENERIC
controls; data-shaped ORGANISMS grow per-consumer.** The board split here and this is the synthesis: the
generic, low-requirements-variance controls that span 2+ separate surface-changes —
**SegmentedControl, Modal/Sheet, Tabs, Table, Popover, the FormField family (Field/TextInput/TextArea/Toggle/
RadioRow/MoneyInput/Slider), Meter** — are built **Storybook-first, props-only, all states, zero wiring** in
change (1), the direct analogue of Phase-4's 3a `view-primitives` change (and gated the same way: Storybook
VR + axe + dep-cruiser + every-state coverage). This prevents N parallel surface changes from each minting a
divergent SegmentedControl/Field (the duplicate-primitive anti-pattern). BUT the **data-shaped organisms** —
the plan-doc/MarkdownDoc renderer, the architecture-board roster, the dependency-aware bead picker, the ⌘K
result rows, the Settings page scaffolds, the `MenuOptionList` Composer arm — are **single-consumer**; per
R13 (extract-on-second-use) they are grown Storybook-first **inside their consuming change**, never hoisted
into a speculative foundation (Fowler's caution holds for these). **The line (clarified round-4, ADR-025): a
control is foundation when its shape is EXTERNALLY PINNED (a WAI-ARIA pattern / standard input) and low-variance
— recurrence is then presumed, no 2nd consumer need be named yet — OR it shares an admitted control family's
contract (the FormField family). A data-shaped organism whose API is still discovered against one screen's data
= per-consumer. The "2nd consumer" is EVIDENCE of genericness, not the test** — so a zero-variance family member
like `Slider` is admitted at one named surface, while a single-consumer data-shaped organism is not.

**P5-R3 [MAJOR → the hinge]. Goal/Captain splits 3-way** (mirroring the Phase-4 3a/3b/3c precedent), because
its three faces have genuinely different data shapes + risk: **(5) the lifecycle hinge** (header + data-driven
8-phase `LifecycleRail` + the per-phase body **dispatcher** + the Captain `AgentRun` dock + the two thin faces
Investigate/Deliver) → **(6) the co-planning board** (§16: roster + plan-doc render + decisions rail +
present→re-spin→approve loop) → **(7) build/review** (§17: bead bento ⇄ dependency-graph toggle). 6 and 7
plug into 5's typed per-phase body slots.

**P5-R4 [→ monitoring grain]. Hub + Project = one change; Inbox = its own.** Hub and Project share the
OrchestratorSurface dock + the bento card family (project-card/goal-card) + read-only posture + the identical
acceptance matrix → one coherent slice. Inbox is also OrchestratorSurface but carries distinct, substantial
mechanics (Active/History tabs, type/scope filters, **live auto-clear**, read≠resolved, the jump-to-resolution,
the **mobile centerpiece** §29.8) + a distinct gate → its own change.

**P5-R5 [BLOCKER → Settings is backend-blocked]. A config-write seam is a NEW Phase-5 backend predecessor.**
Verified against `protocol/bindings/`: there is **no config-write command** — `EntityCommand` is
Create*/Set{GoalPhase,BeadStatus}/Assign/Emit/Resolve/Withhold/Release-gate only; `AgentCommand` has none;
`ProjectConfigView` is `read-only` (the binding says so). All four Settings pages are **writes**. So
`add-settings-write-seam` (backend: typed config-write commands — harness/involve-hook/gate-mode/health/budget,
scoped root|project, routed through the deployed `config-resolution` re-resolve entry point the ledger names)
must land **before** the Settings frontend change. Escalated to `backend-follow-ups.md` (was the SOFT
"config-write seam"; now a concrete OPEN predecessor). Settings is otherwise off the critical path → last.

**P5-R6 [→ ⌘K timing]. ⌘K lands late** (change 9), after the surfaces it Jumps-to / Chats-with / Acts-on are
real, so its gate is non-vacuous. The breadcrumb canonical-rewrite **substrate** is deployed (ADR-021); only
the **targets** + **acts** must pre-exist. Building it early forces stubbed jumps and a vacuous gate.

**P5-R7 [INVARIANT → no fifth layer]. NO `features/` layer; the route root IS the composition root**
(re-affirm the change-4 ruling — it will be most tempting in Phase 5 since each surface "feels like a
feature"). Surfaces = `hooks/` view-models + props-only `view/` organisms composed at the route main. Also
**refuse a speculative "surface-states framework"** (a `withSurfaceStates` HOC / config-driven screen engine):
the empty/loading/error/reconnect/degraded machinery from Phase 4 (R9) is **consumed** per surface explicitly,
not re-abstracted.

**P5-R8 [INVARIANT → responsive]. Co-build mobile per surface** (ADR-009): one `hooks/` view-model, two
props-only presentational shells selected by `useViewport` (the deployed `Dock` `variant` pattern), from the
**same change**, with mobile-viewport Playwright as a per-surface gate. The §29.13 parity re-compositions
(decisions-first Plan, Engineer/Reviewer **swap** not split, conversation bar⇄sheet, vertical DAG, Settings
list hub) are **different presentations of the same VM**, not re-implementations. Native packaging
(Tauri-mobile, gestures, haptics) stays the separate, additive **Phase 7** — don't conflate responsive layout
(P5, co-built) with native platform (P7).

**P5-R9 [→ forms]. Forms use a thin `useForm` `hooks/` pattern over the deployed `useCommand`.** Phase 5 adds
real forms (New-goal, all 4 Settings). `useForm<T>` holds local field state (a tiny reducer — not Zustand),
runs `domain/` **pure validators** on change/submit, calls `useCommand().send(toCommandKind(values))`, and
surfaces `useCommandResult(key)` so a wire `Rejected{reason}` becomes the inline error (+ the deployed
`useRejectionToasts`). **No optimistic reconcile** (ADR-019) — authoritative deltas fold state back.
Validation stays pure `domain/`; the hook only orchestrates. Born in New-goal (4), reused by Settings (11).

**P5-R10 [→ green-discipline]. The `SpendCapMeter` green→amber goes through a role-door** (`treatmentToTone`
with a `budget-overcap` treatment), **never an inline amber class** — the single audited green→amber exception
in the app (cost is otherwise never colored, §27), caught by lint/dep-cruiser + a Storybook VR on the at-cap
state.

**P5-R11 [→ a11y correctness]. `SegmentedControl` (value-swap, `radiogroup`) ≠ `Tabs` (panel-swap, `tablist`)
— two primitives, shared `cva` visuals, distinct a11y bases.** Merging them to "match pixels" breaks keyboard
semantics. Decided in change (1).

## 2. The change sequence (each with a non-vacuous gate)

**(1) `add-phase5-control-primitives`** — ✅ **DELIVERED** — the cross-surface generic controls (P5-R2/R11):
SegmentedControl, Modal/Sheet (one VM → desktop dialog / mobile sheet), Tabs, Table (seam-separated, no hard
dividers), Popover, the FormField family, Meter. Storybook-first, props-only, all states, **zero surface
wiring**. *Gate (met):* Storybook VR + axe + dep-cruiser-clean (props-only, no gateway/hooks) + every-state
coverage per control, both viewport renderings — the 3a-style primitive gate.

**(2) `add-monitoring-surfaces`** — Hub (§11) + Project (§13): metrics row (×`MetricCell`), projects/goals
bento (new `ProjectCard`/`GoalCard` molecules + embedded live-activity feed), Goal-History `Table`, the cost
rollup pills (`Meter`/`costFigureLabel`), the **OrchestratorSurface dock seeded by BF-3 `RecentActivity`**
(gateway issues it on subscribe, folds via the deployed War-Log reducer). Both shells; all five acceptance
states.
*Gate:* cold-load renders the War-Log dock **seeded** from `RecentActivity` (not empty) AND folds a
subsequent live Fleet `Delta` through the **same** reducer with **no duplicate** across the seed/live seam
(BF-3 dedup), at desktop + mobile, in the scripted `fake-agent` lane.

**(3) `add-inbox-surface`** — Inbox + History (§12, the mobile centerpiece): Active/History `Tabs`, type-chip
+ scope filters (`Popover`), the three-zone `InboxRow` (never split the lead glyph+label), the "Earlier · read
but unresolved" dimmed state, **live auto-clear**, the action **jumps** to the resolution surface.
*Gate:* an emitted condition appears as a row, the action jumps (breadcrumb canonical-rewrite), resolving
there **clears the row live + decrements Needs-you**, read≠resolved holds (a read-but-unanswered item still
counts) — incl. the **BF-6** bare-fleet question appear/clear — both viewports.

**(4) `add-goal-creation-flow`** — New-goal (§14): the modal (Describe `TextArea` + bring-a-plan/direction with
the Draft/Extend/Critique **auto-detect** [`detectPlanMode` — a `domain/` total function] segmented hint +
paste/.md affordance + the "shape with me" `Toggle` = `InvolveOverrides.plan`). First **form** → the `useForm`
pattern (P5-R9) is born here. Submits **`CreateGoal{planning_seed}`** (BF-2 consumer).
*Gate:* submitting a pasted plan sends `planning_seed` **distinct from `name`** with the mode auto-detected; an
idempotency-keyed retry is `Duplicate` not a second goal; both viewports.

**(5) `add-goal-lifecycle-hinge`** — Goal/Captain frame (§15, P5-R3): header + the data-driven 8-phase
`LifecycleRail` + the **per-phase body dispatcher** (exhaustive `switch` over `LifecyclePhase`, `never`
default) with the Plan/Build faces as typed slots (filled by 6/7); the Captain **`AgentRun` dock**; the thin
Investigate (findings) + Deliver (summary) faces ship here.
*Gate:* the dispatcher renders the correct body for all 8 `LifecyclePhase` values (adding a phase is a compile
error), the rail reflects done/current/future from live `GoalPhaseSet`, the Captain dock shows a live
transcript + ComposerState — both viewports.

**(6) `add-co-planning-board`** — Plan-face body (§16): the architecture-board roster organism + the **plan-doc
renderer** (`MarkdownDoc` built here — client-rendered from the structured `Plan` query; plan.md ⇄ plan.json +
Document/Decisions `Tabs`) + the contents+decisions rail (flat amber list — V1, **no inline anchors**) + the
present→push-back→re-spin→approve loop (`Approve{plan_version}`, stale-version-rejecting).
*Gate:* render a `Plan`, send feedback → re-spins the **same** board to version N+1, an `Approve` naming a
**stale** version is `Rejected` (→ toast), a current version Applies → decomposes; the plan.md⇄plan.json +
Document/Decisions toggles round-trip; against the fake-agent board.

**(7) `add-build-review-surface`** — Build/Review face (§17): the bead **bento** (grid of `BeadCard`, fed real
3-6-line **SGR scrollback via BF-4 `AgentOutput.bytes`** through the deployed ANSI parser; amber attention
tint; conflict-resolver as its own card) **⇄** the deployed `DependencyGraph` behind the **Bento⇄Graph
SegmentedControl**; binds `onSelectBead`→breadcrumb-jump + breakpoint→DAG orientation.
*Gate:* the toggle swaps faces preserving selection; bead cards render real colored SGR with amber-attention on
a question-bead; a node/card tap navigates to the bead's canonical Session route; golden DAG layouts hold at
both orientations.

**(8) `add-session-surface`** — the leaf (§18, highest-risk): replace the minimal `SessionMain` with the real
surface — bead-identity header + leaf-state chip, the **dependency-aware bead picker** (Depends-on/Current/
Blocks `Popover`, tap-to-open, never-obscuring), Engineer|Reviewer|Split `SegmentedControl` (+ conflict-
resolver), the spine/companion `SessionPane`s (unified nub+role `PaneHeader`; injected turns as `TurnEntry`
"You · took over", never bubbles), the full **`ComposerState`** machine incl. the **`MenuOptionList` arm
rendering BF-1 `AwaitingDetail::Menu{options}`** as typed `AnswerPrompt` choices (never a free-text box); the
bead↔run roster join completes here. Mobile = Engineer/Reviewer **swap** not split.
*Gate:* the full `ComposerState` union renders per arm against `fake-agent` — a `Menu` await renders the BF-1
options as typed choice affordances, `Permission`→Approve/Deny, `Question`→text-send, Stalled→Halt,
Dead→relaunch — exhaustive, `never`-defaulted, both viewports with the mobile swap; the R10 scripted lane
proves the transitions.

**(9) `add-command-palette`** — ⌘K (§19, P5-R6): replace the stub with the overlay (prompt + grouped result
rows + key-hint footer) — **Jump to** (project/goal/bead → breadcrumb rewrite), **Chat with** (dock reach mode
→ `useDockSource`/`reachTarget`), **Act** (Answer top inbox / Stop bd-X / New goal), **Go to** (Hub/Inbox/
Settings). Mobile = the Search tab.
*Gate:* each group's keyboard path works against real data — ⌘K→type→↵ jumps (breadcrumb canonical-rewrite),
⌘↵ opens the target's dock in reach mode, an Act row dispatches its command, Go-to navigates — both viewports.

**(10) `add-settings-write-seam`** — **BACKEND predecessor** (P5-R5): add the typed config-write entity
commands (harness / involve-hook / gate-mode / health-policy / budget-cap+threshold, scoped root|project),
routed through the deployed `config-resolution` re-resolve entry point + a `ProjectConfigResolved` event so the
read projections refresh; regenerate bindings; drift/round-trip/exhaustiveness green.
*Gate:* a config-write command persists + re-resolves + emits the refreshed `ProjectConfigView` (read-after-
write), with a domain rejection (e.g. negative cap) surfaced as `Rejected` — proven through the real store seam
with a temp SQLite DB.

**(11) `add-settings-surfaces`** — the four pages (§20-23): built **Settings-primitive-set-first internally**
(scope selector, NL-hook field, ask/auto radios, harness segmented, inherit/override row, money input,
threshold slider, spend-vs-cap `Meter`, label-map `Popover`), then the pages compose them via a
`<SettingsPage>`/`<Section>`/`<Field>` compound scaffold + the mobile Settings list hub. Consumes (10)'s
config-write commands via `useForm` (P5-R9) + the deployed Cost query + BF-5 health knobs + the `ChromeLabel`
relabel layer (Appearance Fantastical toggle relabels **chrome words only**).
*Gate:* the scope selector resolves config project→local→root across all four pages; the harness selector is
pick-from-set (never free-text); the Usage meter renders "no telemetry · ‹harness›" (never $0); the Fantastical
toggle provably leaves statuses/paths/ids/data unchanged; both viewports incl. the mobile list hub.

**Hard dependency edges (the rest is risk-ordering):** (1) before all surfaces that consume its controls;
New-goal (4) *produces* the goals Goal renders; (5) *hosts* (6)+(7); (7)'s node-tap jumps *into* (8); (1)-(8)
must exist before ⌘K (9) binds them; (10) *blocks* (11). **Every backend item has a named consumer:** BF-1→(8),
BF-2→(4), BF-3→(2), BF-4→(7), BF-5→(11), BF-6→(3); the new config-write seam (10)→(11).

## 3. Deferral homing (nothing floats)

- **Inline plan decision-anchors** (the `⚑` in §16) → **Phase 8** (spec-confirmed fast-follow; V1 is the flat
  Decisions rail).
- **Light theme** + the **Fantastical full string-map** → **Phase 8** (the `ChromeLabel` indirection layer +
  the theme-token purity exist now; only the values defer).
- **DAG pan/zoom/drag/minimap** → recorded **YAGNI** (archived 3c).
- **Native gestures / haptics / Tauri-mobile packaging** → **Phase 7** (responsive layout is co-built in P5).
- **`LaunchKnobs.template` application** → **Phase 6**.
- **Activity-log retention policy + `Seq` u32→u64** → **Phase 8**.
- **An explicit `mode_override: Option<PlanMode>` on `CreateGoal`** → folded into New-goal (4) if the surface
  needs it; otherwise YAGNI (auto-detect on the real seed suffices).

## 4. Conventions + done-when (per change)

Tailwind v4 only; the 4-layer split + dep-cruiser clean (no fifth layer, P5-R7); `<Text variant>` typography
(ADR-018); Storybook-first (primitives/organisms verified in isolation with all states before wiring);
classicist tests (the scripted browser lane vs the real `fake-agent` daemon; RTL/axe; Playwright at desktop +
mobile viewports); the empty/loading/error/reconnect/degraded set is **acceptance-gating** per surface; direct
cutover (replace the placeholder mains, no `v2`/dead code); `no-v1-survivors` + the wire drift gate (for the
two backend changes 10) green. Each change: scaffold (`/openspec:proposal`) → adversarial audit → prepare the
`next-prompt.md` apply hand-off → a fresh session applies (`/openspec:apply`) → archive.

**NEXT: scaffold change (2) `add-monitoring-surfaces`** (Hub §11 + Project §13 — the bento card family + the
OrchestratorSurface dock seeded by `RecentActivity`/BF-3; composes the change-(1) primitives now delivered).
