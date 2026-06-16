# Phase 4 (frontend foundation) — the DURABLE plan (grounding + binding board resolutions)

> **This is the persistent Phase-4 reference, not a one-shot hand-off.** Every Phase-4 change session reads
> it for the grounding (design spec map, visual reference + port mandate, the deployed wire surface) and the
> **binding architecture-board resolutions in §1.5**. The per-change `/openspec:apply` hand-offs live in the
> rolling `next-prompt.md`; this doc is what they point back to.
>
> **Status (2026-06-14):** Phase-4 **change 0 — `add-ui-read-projections` — is SCAFFOLDED** (board-informed +
> audit-hardened, valid `--strict`; its apply hand-off is the current `next-prompt.md`). The remaining
> foundation changes (per the §1.5 sequencing: tokens → Domain+gateways → primitives+Storybook → shell) are
> **not yet scaffolded** — each is scaffolded via `/openspec:proposal` grounded in THIS doc, then applied.
> Backend orchestration is complete; this phase consumes the read-projection surface change 0 adds.
>
> Below is the original GROUND→PROPOSE kickoff content (grounding, design forks, §1.5 resolutions) — it
> remains the authoritative Phase-4 foundation grounding; only "change 0 is now scaffolded" has advanced.

---

## 0. What Orc is, and where this sits

Orc orchestrates a hierarchy of AI coding agents across **plan → build → review → deliver**: a local-first
web app on a long-running **Rust daemon (`orcd`)** that wraps each agent CLI as a long-lived interactive
**tmux** session (never `claude -p`), persists to **SQLite (CQRS-lite)**, with the **engine a pure fold**
(`(state,event)→(state',commands)`, zero I/O — effects only in `supervisor/` and `api/`). Direct-cutover
greenfield: **no `v2` in any product naming, no dead code / compat shims / migration shims** (delete
replaced artifacts in the same change).

**The backend ORCHESTRATION is complete, deployed, and archived** (Phases 0–3: foundations, supervision,
state engine, orchestration + cost, the co-planning board, restart/resume continuity, and the final
`close-homeless-backend-gaps` pass). A real `CreateGoal` now runs the full lifecycle autonomously on real
tmux/git, interruption-proof. **BUT the Phase-4 audit found the backend's READ-PROJECTION surface is NOT
complete for the UI** (no cost query/event, no plan-content query, the budget-alert→Inbox is a stub, no
round-bearing status, no bounded War Log query — see §1.5 R1): a small `add-ui-read-projections` backend
change is Phase-4 **change 0**. **The rewrite now turns to the frontend — Phase 4 begins here.**

Authoritative sources (read them, do not work from this summary alone):
- **Design RULES source of truth:** `v2-specs/Orc Design Specification.md` (the UI bible — §-map below).
- **Design VISUAL source of truth — the pixel-perfect reference to MATCH:**
  `v2-specs/_design-workspace-orc-ui-v2/project/` — an exported Claude Design bundle of HTML/CSS/JSX
  prototypes of the real screens. **Read it top-to-bottom and follow its imports.** Contents: the token
  system + skin in **`hifi.css`** (the `:root` CSS variables — these ARE the design tokens, values matching
  the spec: `--paper #0a0a0b`, `--white #0f0f12`, `--raise #1a1a1d`, seams `rgba(255,255,255,.055/.10/.16)`,
  ink ramp `#e8eaed/#9096a0/#646a73/#42474f`, `--green #5bd06b`/`--acc2 #82e592`, `--amber #e0af68`/`--red
  #ec6a5e`/`--blue #7aa2f7`, Inter + JetBrains Mono), layered over **`wireframe.css`** (base) with
  **`mobile.css`** (the mobile skin); JSX prototypes **`design-canvas.jsx`** (the master canvas),
  **`screens-a.jsx`/`screens-b.jsx`** (desktop screens), **`shell.jsx`** (the 3-zone shell),
  **`mobile-goal/nav/settings.jsx`** + **`ios-frame.jsx`** (mobile); rendered **`Orc Hi-Fi.html`** /
  **`Orc Hi-Fi Mobile.html`** / **`Orc Wireframes.html`**. (Its own copy of `Orc Design Specification.md` is
  the source of the canonical one above.) **THE PORT MANDATE — non-negotiable, per the user:** *visually
  MATCH* this reference, but (1) **port ALL styles to Tailwind v4** — the `:root` CSS variables become
  `@theme` tokens; the prototype's class-based CSS becomes utilities + `cva` variants; **no raw CSS survives**
  beyond `@theme`/`@keyframes`/`@layer base`; and (2) **do NOT copy the prototype's internal structure** —
  recreate the visual output through a **best-practice, Storybook-driven component library** with proper
  composition/decomposition (Kent Dodds; see §6-I and §7). Match the pixels; re-architect the components.
- **Architecture plan:** `v2-specs/_planning/orc-rewrite-high-level-plan.md` — esp. **§5.5** (frontend stack
  & the layered render/logic separation) and **§10 Phase 4 + Phase 5** (the phase scope split).
- **ADR register:** `docs/adr/` — esp. **ADR-008** (anti-slop enforceable contract), **ADR-009** (desktop↔
  mobile = shared core + two runtime shells, NOT media-query reflow), **ADR-012** (render/logic separation).
- **OpenSpec conventions:** `openspec/AGENTS.md`; the deployed specs in `openspec/specs/` (the backend
  capabilities you build against). `CLAUDE.md` (code conventions).

## 1. Your job this session (in order)

1. **Ground.** Read the design RULES spec (§-map in §3 below) AND the **visual reference**
   `v2-specs/_design-workspace-orc-ui-v2/project/` top-to-bottom (the pixel-perfect target to match + the
   token values to port — §0); plan §5.5 + §10 Phase 4; the three ADRs; and walk the **deployed wire
   surface** (§5 — the types your UI consumes are already generated and frozen).
2. **Round-table the forks (§6).** Resolve the non-trivial frontend-architecture decisions via a
   deliberating multi-persona architecture board (architect / data-modeler / principal-eng / lead-AI-eng,
   + a frontend/design specialist; Fowler on request) that CONVERGES before any scaffolding — this is a
   standing user mandate for non-trivial design calls.
3. **Scaffold the Phase 4 OpenSpec proposal(s)** via `/openspec:proposal` (§4 scope; §7 workflow). Decide
   the change decomposition (likely several capabilities — see §6 fork H) and write proposal.md / design.md
   / spec deltas / tasks.md for each.
4. **Validate + adversarially audit.** `openspec validate <id> --strict` green; then run the
   dual-auditor + arch-board completeness/cohesion pass (the established cadence — it has caught real gaps
   every single phase). Fix everything it finds.
5. **Report** the proposed Phase 4 decomposition + the resolved forks, and prepare the NEXT `next-prompt.md`
   as the **apply** hand-off for the first Phase 4 change. (Do not instruct deletion of `next-prompt.md`.)

## 1.5 ARCHITECTURE BOARD RESOLUTIONS (binding — from the Phase-4 audit, 2026-06-14)

A 4-member board (lead architect · lead backend eng · lead AI eng · Martin Fowler) explored the plan + the
deployed code and converged. These resolutions are **binding inputs** to your scaffolding — treat them as
decided, not open. (Where they touch §6 forks, the fork is now RESOLVED as below.)

- **R1 [BLOCKER → a backend predecessor change]. The "complete" backend has real READ-PROJECTION gaps the UI
  cannot work without.** Orchestration is done, but the read/query surface is NOT. Grounded findings:
  **(a)** no cost query and no cost-on-the-wire event — `CostObserved`/`CostFigure` are orphan bindings, the
  only readers are internal `govern_budget` (`store/cost.rs`, `server.rs:1334`); the cost meter / per-bead
  cost / Usage page have **no data source**. **(b)** the soft budget **alert→Inbox notice is an
  unimplemented `tracing::info!` stub** (`server.rs:1415` "Inbox surfacing is Phase-4"); only the hard-cap
  `Escalation{cause:Budget}` reaches the Inbox. **(c)** no query returns a goal's current `Plan` — it's
  persisted to disk (`{repo}/.orc/goals/<id>/plan.json`, `server.rs:1524`) and folded, never projected; the
  co-planning board (§16) has nothing to render. **(d)** no bounded War Log / activity **history query** —
  the activity log is reachable ONLY as Fleet Snapshot+Delta replay from a cursor (unbounded cold-load
  replay). **(e)** no round-bearing status projection — `BeadView.status` is unit `DomainStatusKind`; "Reviewing ·
  R2" is not backed. → **Scaffold a small `add-ui-read-projections` BACKEND change FIRST** (Phase-4 change 0):
  a `Cost` query + a cost/budget-alert Fleet event, a `Plan`-for-goal query, the budget-alert Inbox producer,
  a round-bearing status projection; decide War Log as "client-folds Fleet, no history query" (+ note the
  cold-load cost, homed near R2/Seq-widening to Phase 8) vs a bounded `ActivityFeed` query. This is a real
  backend gap — close it the RIGHT way, do not fake UI data or derive what the daemon must own.

- **R2 [BLOCKER → resolves Fork A]. Hub/Project docks are NON-CONVERSATIONAL; model `DockSource` as a typed
  union.** There is literally no command to converse with the project/root fold: `provide_answer`/`approve`
  REJECT when no run inhabits the entity (`server.rs:1890`), and Hub (Workspace) / Project are never
  inhabited (the fold IS the orchestrator — no `RootOrc`/`ProjectOrc` agent, confirmed: zero launch sites).
  → `DockSource = { kind: "AgentRun", run, runState, stream } | { kind: "OrchestratorSurface", activity,
  affordances, inbox }`. The **OrchestratorSurface** = the client-folded **Fleet War Log** + command
  affordances (`CreateGoal`, gate `Approve`, etc.) + Inbox triage — **no free-text composer, no transcript.**
  Only Captain (`goal.run`) / Engineer / Reviewer / Scout / ConflictResolver / BoardMember runs are an
  `AgentRun` with a live transcript + composer. `ComposerState` is derived per-arm (no "Live" arm on
  Hub/Project). If a future need for free-text fold-steering arises, that is a NEW backend command — escalate
  it, never fake it.

- **R3 [BLOCKER → expands Fork B]. The `ComposerState` union must cover the full state space.** The design
  spec's two-row Live/Stopped table is a §10 simplification. Derive `ComposerState` from `(RunState,
  AwaitingKind?, AgentRole, run-present?)` with at least: `OrchestratorDirective` (no agent — R2),
  `WorkerLive{queue + Stop shown}`, `WorkerIdle{send}`, `AwaitingText{send}` (Question), `AwaitingChoice{
  typed PromptAnswer affordances}` (Permission/Menu — surface `AnswerPrompt{Approve|Deny|Choice|Text}`, NOT
  a free-text box into a menu the harness can't parse), `Stalled{respawning — send removed, Halt offered}`,
  `Dead{terminal — relaunch affordance}`. Exhaustive `switch`, `never` default. `Halt{run}` is the explicit
  Live→Stopped edge; "You · took over" is a derived tag (human turn while non-Working). This is the
  highest-risk primitive; nail it in Phase 4 or Phase 5 inherits a broken composer.

- **R4 [MAJOR]. Enforce the four layers MECHANICALLY.** Add `dependency-cruiser` / `eslint-plugin-boundaries`
  as a Phase-4 deliverable (same change as the anti-slop lint, fork D): `domain/**` may not import `react`/
  `@tanstack/*`/`gateway/**`; `view/**` may import only domain *types* (no gateway, no `@tanstack`, no domain
  *logic*); only `gateway/**` may import `@orc/protocol` *values*; flag non-trivial computation in hook
  bodies (domain enum conditionals live in Domain Strategy functions, not hooks). ADR-012 must be compiler-
  /lint-enforced, mirroring the backend's "illegal states unrepresentable."

- **R5 [MAJOR → sharpens Fork C/L]. The anti-corruption gateway is THIN by default.** The ts-rs domain model
  IS the frontend domain model — `DomainStatus`, `CostFigure` (honest `Known|Estimated|Unavailable`),
  `RunState`, `NodeState` are already the right discriminated unions. **Import wire types directly in the
  Domain layer; do NOT build a 1:1 DTO remapper** (it duplicates the ts-rs boundary, breaks DRY, and defeats
  the drift gate). The gateway exists ONLY for: (i) **derivation/aggregation** the engine doesn't project
  (the `ComposerState`/`DockSource` derivation, "needs you" rollups), (ii) **stream/cache reconciliation**
  (folding Snapshot + ordered Deltas per `(project,topic)` with the `Seq` cursor + gap detection), (iii) the
  **Fantastical label indirection** (presentation-only; a branded `ChromeLabel` type so machine-truth strings
  are structurally incapable of entering the relabel map).

- **R6 [MAJOR]. The Domain layer = total functions over closed wire enums, with `never` defaults.**
  "Strategy pattern" here means a **lookup keyed on the discriminant**, not a polymorphic class hierarchy
  (that's over-engineering for pure mappings): `statusToChip(DomainStatusKind)`, `composerStateFor(run,
  conditions, reach)`, `inboxSeverity(ConditionKind, ConditionCause|null)`, etc. **Acceptance item: adding a
  variant to any consumed wire enum (`DomainStatusKind`/`RunState`/`ConditionKind`/`GateKind`/
  `ConditionCause`/`LifecyclePhase`) MUST produce a TypeScript compile error in Domain** — the frontend
  analogue of the backend's exhaustive-match drift protection.

- **R7 [MAJOR → new fork J: routing]. Routing is foundational and unspecified.** Promote it to a fork in the
  shell change: a **shell-agnostic TanStack Router route tree** driving both LayoutShells; the **breadcrumb-
  as-back-stack** model (drill pushes; **jump rewrites the breadcrumb to the target's canonical path** per
  spec §8); deep-link/canonical-path derivation; and **SPA-only, no SSR** as a recorded decision (it
  constrains the router + data hydration). Plus the LayoutShell breakpoint specifics: **state continuity is
  preserved across a breakpoint crossing** (shared core holds it — make it an explicit invariant), and the
  breakpoint mechanism (matchMedia shell-selector vs container queries) is decided.

- **R8 [MAJOR → into Fork C + the data layer]. AgentStream is ephemeral and silently dropped on lag.** The
  daemon `try_send`s Fleet deltas and DROPS on a full buffer with NO lag signal (`hub.rs:71`, and
  `handle_socket` even discards the `ClientId` so server-side lag tracking is dead — `server.rs:644`); there
  is no `WireError` lag variant. → **Client-side `Seq` gap-detection is the ONLY recovery**: expect
  `seq == last+1` per `(project,topic)`; on a jump, re-`Subscribe{from:last}`. Model **Fleet = durable /
  resumable / gap-detected (TanStack Query cache)** vs **AgentStream = ephemeral / bounded client ring /
  non-resumable (Zustand)**: scrollback is lost on reconnect — show an honest "reconnected" seam, never a
  false-complete buffer; cap the ring (the backend caps; the UI must too); parse ANSI/alt-screen from
  `chunk`. (Consider whether a backend lag-signal is warranted — if so, escalate it into R1's change.)

- **R9 [MAJOR → new "shell resilience"]. Architect the failure surface as foundation, not per-screen.** React
  **error boundaries**; a **daemon-disconnected GLOBAL shell state** (the daemon is a separate process that
  can die — distinct from §28 *agent* health); and **command-rejection surfacing** (`CommandOutcome =
  Applied|Duplicate|Rejected{reason}` — where a `Rejected` toast/inline-error lives). Also pin the
  **command→effect correlation** strategy: a command's effect arrives asynchronously as a Fleet `Delta` with
  **no command-id back-reference**, so define how an optimistic `setQueryData` reconciles/rolls back when the
  Delta arrives (or doesn't, on `Rejected`) — and flag the likely wire gap (no command-id echoed on deltas)
  into R1. Pin the **idempotency-key rule**: a fresh ULID per distinct user intent, reused on retry.

- **R10 [MAJOR → reclassifies the verification spine]. Keep agent-based browser testing, but split the
  lanes.** A purely "manual" agent browser pass is non-deterministic/non-repeatable and must NEVER be a gate
  (it contradicts the no-sleeps/deterministic mandate). Split: **(i) a SCRIPTED, REPEATABLE browser-driven
  lane** (DOM/test-id-asserted, against the deterministic `fake-agent` daemon, never a real harness) that is
  the end-to-end proof of the WS/`ComposerState` machine — WS connect+auth, Snapshot→Delta render, a run
  transitioning Idle→Working→Awaiting(Question)→…, a `Permission` await showing the typed-answer affordance,
  Stalled→respawn recovery, an Inbox condition appearing + auto-clearing, reconnect/resume from a `Seq`
  cursor after a forced socket drop; **(ii) a MANUAL EXPLORATORY fidelity loop** (an agent drives a real
  browser to judge pixel-fidelity vs the reference — assertions can't capture this). Findings from (ii) get
  **promoted into** deterministic Playwright/visual-regression cases. The gates remain: types → lint/dep-
  cruiser → Storybook visual-regression → RTL+axe → the scripted browser/Playwright lane.

- **R11 [MAJOR → revises Fork E]. The dependency graph is a t-spec'd COMPONENT, not a "spike."** §17.2 demands
  symmetric layered L-R + **centerline-mirror symmetry** + bezier edges + 90° mobile rotation. Off-the-shelf
  layout (elkjs/dagre) gives layered DAG but NOT the centerline mirror — that forces a custom post-layout
  transform regardless. Deliver a component with **golden-layout snapshot tests** + determinism/perf bounds;
  name the acceptance criteria now.

- **R12 [MINOR, adopt]. Anti-slop: enumerate the rules canonically ONCE** (the spec §1 prose lists 9; ADR-008
  counts 11 by hoisting green-discipline + tinted-chip from §2 — reconcile to one numbered set) and ship a
  **per-rule enforcement classification table** (typed-primitive / lint / visual-regression / review-only):
  layout-composition rules (no-box-in-box, no-floating-card-soup, no-dead-vertical-space) are visual-
  regression+lint, NOT typeable; no-oversized-type is lint (ban arbitrary font-size utilities). Drop the
  optimistic "make everything un-typeable" framing.

- **R13 [MINOR, adopt]. Primitive-extraction decision rule (avoid premature hierarchy):** extract a shared
  primitive on the **second real use**; reach for the compound-component (context) API **only when children
  share state without prop-drilling** (the dock, rail, board — yes; a chip, a metric tile — no). **Phase 4
  Storybook-proves the primitives + a few well-justified molecules the prototype demonstrably repeats;
  organisms are Phase-5 compositions** (they need real data shapes). Decide `plan.md` provenance: client-
  rendered from the structured `Plan` (no `md` field on the wire) vs a carried artifact — verify
  `EngineCommand::PlanArtifact`'s payload; resolve the edit→`Plan` round-trip for §16.

- **R14 [MINOR, adopt]. Add a Phase-4 perf budget** (bundle size; the terminal-stream render strategy —
  virtualized scrollback, delta-render cost) and a **token-pipeline decision** (generate `@theme` from
  `hifi.css` for DRY vs hand-port once). The lifecycle-rail primitive must be **data-driven** from
  `LifecycleRail.phases` (an ordered list), never a hard-coded 8 nodes.

- **Sequencing (corrected — resolves the Fork H contradiction; change 3 SPLIT by the change-3 board on the
  render/logic seam):** **(0) `add-ui-read-projections` (backend predecessor, R1) ✅ → (1) `add-design-system-
  foundation` tokens+anti-slop+dep-cruiser (R4/R12) ✅ → (2) `add-frontend-domain-and-gateway` Domain +
  gateway, pure-TS headless (R5/R6/R8) ✅ → (3a) `add-frontend-view-primitives` — View primitives + Storybook +
  visual-regression, props-only, ZERO hooks (R3/R10/R12/R13) → (3b) `add-frontend-hooks-and-stream` — the
  hooks bridge (`useSyncExternalStore` over the gateway — NO TanStack, NO Zustand) + the ANSI/alt-screen
  parser (a hooks-owned pure module, NOT the View block) + the bead-card molecule (props-only `view/`) → (3c)
  `add-frontend-dependency-graph` — the DAG (dagre + a custom centerline-mirror transform + 90° mobile;
  golden-layout snapshots) → **(4a) `add-frontend-shell-routing`** — the structural shell: TanStack Router +
  shell-agnostic route tree (SPA-only) + the breadcrumb canonical back-stack + BOTH LayoutShells (desktop +
  mobile, day-one) selected by `matchMedia` over one shared core + the tiny `useSyncExternalStore` shell store
  (NOT Zustand) + nav chrome + the ⌘K palette stub + **placeholder mains** + the Dock region slot → **(4b)
  `add-frontend-shell-resilience`** — the live Dock container (both presentations) + breakpoint→DAG-orientation
  + jump→onSelectBead wiring + the **R9 UI half** (error boundaries, daemon-disconnected degraded shell,
  Rejected-toast) + the **R10 end-to-end scripted browser lane** (Session main minimally lights the live
  TerminalStream+Composer).** Domain-before-primitives; Fork A/R2 is a PREREQUISITE of the composer primitive.
  **Change-4 board rulings (binding):** SPLIT 4 → 4a (structural) + 4b (live) — distinct gates, the Dock REGION
  SLOT is 4a / the live CONTAINER is 4b; TanStack Router justified (real route tree, no gateway duplication —
  the OPPOSITE of the cut Query) + SPA-only; the **breadcrumb is the canonical-path back-stack, NOT raw browser
  history** (drill-push / jump-rewrite-canonical / clickable-segment-back; URL canonical; the highest-rework-
  risk seam, pin first w/ golden nav tests); LayoutShell = `matchMedia` mount-ONE-shell (NOT CSS dual-render),
  both shells day-one (ADR-009), state-continuity via shared-core providers above the swap; the shell store is
  the tiny gateway-pattern `useSyncExternalStore` (Zustand stays cut); **no fifth `features/` layer** (the
  shell/route root IS the composition root; `view/` chrome props-only). ADRs: 009 Proposed→Accepted; NEW 021
  (SPA-only + breadcrumb-canonical-back-stack), 022 (matchMedia + state-continuity); update the stale §5.5
  "WS→TanStack-Query bridge" prose (superseded by ADR-019). **R7/R9** land across 4a/4b; **R10** is 4b's gate.
  **Change-3 board rulings (binding):** the ANSI parser is a hooks-owned pure module (the View stream-block is
  props-only/parsed-lines); a11y = **React Aria** (unstyled) over Radix; R13 EVICTS single-surface inventory
  (board roster, bead picker, Settings primitives, plan-doc, ⌘K) to Phase 5.
  **Change-3b board rulings (binding, SUPERSEDE the earlier "TanStack passive cache + Zustand" prose — record
  as an ADR, direct cutover):** TanStack Query is **CUT** (the gateway already IS the normalized push-store +
  fan-out + reconnect-resume; TanStack adds only a forbidden fetch lifecycle + a duplicate projection — the
  read-model-duplication anti-pattern); the bridge is `useSyncExternalStore(gateway.subscribe, gateway.
  getSnapshot)` + selector hooks returning view-models. **Zustand is CUT from 3b** (ephemeral shell view-state
  = dock open/reach/toggle/back-stack is a Phase-5 shell concern). **3b adds zero new runtime deps.** **No
  fifth `features/` layer:** hooks return view-models; props-only `view/` molecules render them; the
  **connected wiring + the Dock container are Phase-5/change-4** (a thin test-harness composition root wires
  3b's scripted lane). Session-scrollback **virtualization → Phase 5**.
  **Escalated wire gaps (in `backend-follow-ups.md`):** BF-1 `AgentAwaitingInput` carries no Menu options;
  BF-2 `CreateGoal` no planning-seed/mode/co-plan; **BF-3 no War-Log/RecentActivity cold-seed query** (the
  War-Log is delta-only → a cold Hub/Project dock is empty until new activity) — all close in the Phase-5
  backend predecessor sweep.
- **Gap-coverage sweep (2026-06-16) — every gap homed.** A 3-axis sweep (R1–R14 ↔ changes; the deferral/
  eviction/escalation ledger; the design-spec §11–32 surfaces/components) confirmed nothing floats. Two real
  backend gaps were surfaced and homed in the durable **`v2-specs/_planning/backend-follow-ups.md`** ledger
  (the standing escalation accumulation point, so they survive change-archival + next-prompt rolling): **BF-1**
  the Menu-options wire gap; **BF-2** `CreateGoal` carries no planning-seed/mode/co-plan toggle (the
  co-planning board deliberates from a *generic* kickoff — archived 3b §2.2 "Remaining"; the user's
  direction/pasted plan never reaches the daemon). Both are **Phase-5 prerequisites** → close them in a small
  **Phase-5 backend predecessor** sweep (sibling to `add-ui-read-projections`) before the Session / New-goal
  surfaces. **Depth items to enumerate when their change scaffolds (homed, not floating):** change **4** must
  explicitly carry R9's UI half (React error boundaries, the daemon-disconnected degraded-shell rendering via
  `--color-shell-degraded`/`--color-seam-reconnect`, `Rejected`-toast placement, optimistic reconcile/rollback)
  AND the R10 **scripted end-to-end browser lane** (with 3b proving the transport leg at node level) AND
  **wiring the 3c DAG's `orientation` prop to the LayoutShell breakpoint** (3c shipped + golden-tested the
  rotation *capability* in both orientations — `useDependencyGraph(goal, {orientation})`; the breakpoint→
  orientation *binding* is change-4's, alongside the matchMedia-vs-container-query decision under R7); change
  **3b** inherits R14's terminal-stream virtualization/delta-render perf bound. Change 4 stays the hollowest
  point until scaffolded — board it then.
- **Change-3c (`add-frontend-dependency-graph`) deferrals — homed (sweep 2026-06-16, archived).** The DAG
  ships standalone (pure layout + hook + props-only SVG, golden-layout + VR tested). Its forward seams:
  (a) **breakpoint→orientation wiring → change 4** (above — 3c emits the `orientation` parameter; the LayoutShell
  feeds it); (b) **node→router jump → Phase-5 Goal screen** — 3c emits an `onSelectBead(beadId)` callback prop
  (in scope, unit-tested as a stable seam), but the §17 Goal screen owns mounting the DAG and binding
  `onSelectBead` to the breadcrumb-jump router (R7's "jump rewrites the breadcrumb to the canonical path");
  (c) **bento⇄graph toggle + the bead-bento grid → Phase-5 Goal/Captain** (§17 bead bento ⇄ dependency graph,
  above); (d) the **dependency-aware bead picker → Phase-5** (the R13 single-surface eviction). **YAGNI (NOT
  built, not deferred — deliberate non-goals recorded in the archived 3c spec + design):** pan/zoom, drag-
  reposition, edge-bundling, force-directed fallback, large-graph virtualization, minimap, crossing-
  minimization (bead-count scale; symmetry-by-construction accepts crossings).

## 2. The hard split: Phase 4 (foundation) vs Phase 5 (surfaces)

**Phase 4 is the FOUNDATION, not the screens.** The named operator surfaces (Hub, Inbox, Project, New-goal,
Goal/Captain, Session, the four Settings pages, ⌘K results) are **Phase 5**. Keep them OUT of the Phase 4
proposal except as Storybook story-states that exercise the primitives. Phase 4 delivers:

- **The design system:** Tailwind v4 `@theme` token port — the `:root` CSS variables in the visual
  reference's `hifi.css` (color ramp, type scale, spacing/radii/motion) ported to `@theme` tokens (~90%
  mechanical) + `cva` variants + `@custom-variant` dark + `tailwind-merge`. **Visually match the reference;
  no raw CSS survives.**
- **The enforceable anti-slop contract** (spec §1, 11 rules; ADR-008) as **typed primitives + lint rules +
  visual-regression** that make the wrong thing un-typeable or fail CI — not prose.
- **Component primitives** (built + demoed in Storybook in isolation, BEFORE any live data): status atoms,
  the terminal stream block, **the modeled `ComposerState` machine** (the "one surface, two faces"
  composer/dock as a discriminated union, not a named component), cards, the **lifecycle rail** (8 phases),
  and the **dependency-graph layout spike** (the DAG algorithm is a t-spec acceptance item).
- **The 3-zone application shell + navigation skeleton** (sidebar / breadcrumb / drill / ⌘K) and the
  **responsive `LayoutShell` boundary** (ADR-009): the desktop shell (sidebar + dock + multi-pane) AND the
  mobile shell (bottom-tabs + conversation-bar/sheet + stacked/segmented) over **one shared core, selected
  by breakpoint from day one** (mobile is responsive-first, never deferred). Phase 7 is then *additive*.
- **The WS → TanStack-Query data layer:** the transport singleton + the **anti-corruption gateways** that
  adapt the wire `protocol` into domain types, the WS→cache bridge **with reconnect/resume** (consuming the
  daemon's per-`(project,topic)` resume cursors — already deployed), Zustand for ephemeral UI state.
- **The test/verify spine** (per the user's explicit Phase-4 verification mandate):
  - **Storybook is the primary UI-validation/optimization layer** — every presentational primitive built +
    visually verified in isolation there (with empty/loading/error/awaiting story-states) BEFORE wiring;
    Storybook is the easy, fast tech layer for iterating on visual fidelity against the reference.
  - **Agent-based browser testing — SPLIT into two lanes (board R10):** (i) a **scripted, repeatable**
    browser-driven lane (DOM/test-id-asserted, against the deterministic `fake-agent` daemon, never a real
    harness) that is the end-to-end PROOF of the WS/`ComposerState` machine — connect+auth, Snapshot→Delta
    render, run state transitions incl. a typed `Permission` await, Stalled→respawn, Inbox condition
    appear+auto-clear, reconnect/resume from a `Seq` cursor; and (ii) a **manual exploratory** fidelity loop
    (an agent drives a real browser to judge pixel-fidelity vs the reference). Lane (i) is a gate; lane (ii)
    is a dev-assist loop whose findings are PROMOTED into deterministic Playwright/visual-regression cases —
    it is NEVER itself a gate (non-determinism would violate the no-sleeps mandate). A browser-driving MCP /
    chrome-devtools is available.
  - **axe + RTL** for accessibility + behavior; Playwright at desktop + mobile viewports lands with the
    Phase-5 surfaces. The WS layer + a smoke shell run against the **real `fake-agent`-driven daemon**.

**Explicitly OUT of Phase 4** (have homes — do not pull them in): all operator-surface screens (Phase 5);
empty/loading/error/reconnect/degraded *per-surface* acceptance states (Phase 5 — but the primitives must
*support* them and Storybook must demo the variants); native-mobile packaging/gestures/haptics (Phase 7);
`LaunchKnobs.template` adapter application (Phase 6); light theme / onboarding / tablet breakpoint /
inline plan decision-anchors / full Fantastical string map (Phase 8 — but **theme-token purity** and the
**Fantastical label-indirection LAYER** are Phase-4 invariants even if final values/strings defer).

## 3. Design spec §-map (read in this priority order — it is the SoT)

`v2-specs/Orc Design Specification.md` (32 sections). Priority reads:
1. **§1 Product Context & Design Pillars** — philosophy + the **anti-slop hard rules** (11, non-negotiable):
   no-glow, no-box-in-box, no-pill-inflation, no-mono-everything (Inter chrome + JetBrains Mono for machine
   truth only), no-chatbot-bubbles (your turns are terminal entries tagged "You · took over"), no-oversized-
   marketing-type (hierarchy by weight+color), no-floating-card-soup (seams not borders), ⌘K-is-a-button-
   not-a-fake-input, no-dead-vertical-space (dense/IDE-like), green-discipline (green ONLY for live/active/
   primary, never "needs you"/decoration), tinted-chip rule (status = ~6–15% tint bg + status-color text).
2. **§2–5 Visual Language** — the surface ramp (6), seams (3), text ramp (4), accent green `#5bd06b`,
   status family (blue `#7aa2f7` review/plan · amber `#e0af68` needs-you · red `#ec6a5e` blocked/stalled);
   type scale (compressed: ~11.5px base/400, 13px title/600, 9.5px eyebrow UPPERCASE, ~10.5–11px mono);
   radii (~8 card / ~6 control / ~7 input / ~11 modal); elevation = bg-steps + hairline seams, no shadows
   except overlays; motion ease-out only (live-nub pulse, spinner, cursor blink, 120ms hover). → `@theme`.
3. **§6 Copy, Casing & Labeling** — the casing law (Title Case chrome / lowercase mono machine-truth /
   UPPERCASE eyebrows + status words).
4. **§7–10 Shell, Navigation, Dock, Composer** — 3-region layout (sidebar/top-bar/main/dock); 4 navigation
   means; the **Conversation Dock** (Native vs Reach modes — one dock, never two conversations); the
   **state-driven composer** (Live → "Queue" + Stop shown; Stopped/awaiting → "Send" + Stop *removed
   entirely*, never disabled). This is the **ComposerState discriminated union** you model.
5. **§11–18 Named screens + the Goal hinge** (Phase-5 detail, but read for the primitives they need):
   Hub, Inbox, Project, New-goal, **Goal/Captain** (the lifecycle rail + co-planning board + bead bento ⇄
   dependency graph), Session (Engineer/Reviewer/Conflict-resolver, split↔segmented).
6. **§15 Lifecycle rail** (8 phases: Investigate · Plan · Decompose · Dispatch · Setup · Build · Review ·
   Deliver — matches the wire `LifecyclePhase` exactly); **§16 Co-planning board** (`plan.md` rendered ⇄
   `plan.json` structured; the present→push-back→re-spin→approve loop); **§17 bead bento** (mini-terminal
   cards: status dot + mono id + name + STATUS word; real 3–6-line scrollback; worktree/age/cost footer;
   amber attention tint) **⇄ dependency graph** (symmetric layered DAG, bezier edges, status-color borders;
   mobile rotates 90°).
7. **§24–28 Cross-cutting** — goal lifecycle, autonomy posture, conditions, cost meter ("cost unavailable"/
   "no telemetry · ‹harness›" honest states), health signals (Working/Stalled/Dead/Capacity).
8. **§29 Responsive & Mobile** — two first-class form factors; the conversation bar↔bottom-sheet; the parity
   matrix (1:1 surface counterparts; Session swaps Engineer/Reviewer instead of side-by-side; Plan is
   decisions-first; bottom-tabs replace the sidebar). **§30 Component inventory.** **§23 Fantastical** label
   indirection (Standard↔Fantastical naming control: Hub→Hall, Project→Territory, Goal→Campaign,
   Captain→Warchief, Workers→Warband — **chrome words ONLY**; statuses/paths/ids/data never change).

## 4. (covered in §2 above)

## 5. The DEPLOYED wire surface you build against (frozen; generated, drift-gated)

Transport is a **localhost WebSocket only** (plus `GET /health`). The TS types are generated from the Rust
domain model via `ts-rs` and live in **`protocol/bindings/*.ts`** (88 files), re-exported from
`protocol/index.ts` and imported as the **`@orc/protocol`** workspace package. **Never hand-author a wire
type** — they are generated and drift-gated.

- **Envelope:** `ClientMessage = Command | Query | Subscribe | Unsubscribe`;
  `ServerMessage = CommandResult | QueryResult | Snapshot | Delta | Error`.
- **Subscribe/stream:** `Subscribe{project, topic, from?}` → `Snapshot{project, topic, seq}` then
  `Delta{project, topic, seq, event}`. **Topics:** `Fleet` (durable domain events, resumable across
  restart) and `AgentStream{run}` (ephemeral live output bytes). Each `(project, topic)` is **its own
  `Seq` space** (u32 — the u32→u64 widening is homed to Phase 8; treat `Seq` as the resume cursor).
- **Reconnect/resume:** re-`Subscribe` with `from = last seen Seq`; the daemon replays Fleet deltas since
  the cursor (the per-`(project,topic)` cursor is durable daemon-side — Phase 4 only *consumes* it). This is
  the backbone of the WS→TanStack-Query bridge fork (§6-C).
- **Auth handshake:** `?token=…` query param + `origin` check on the WS upgrade; `daemonUrlFromLocation`
  already parses `?port&token`.
- **Commands (idempotent by `idempotency_key`; outcome `Applied | Duplicate | Rejected{reason}`):**
  - `EntityCommand`: CreateProject, CreateGoal, CreateBead, SetGoalPhase, AddBeadDependency, AssignBead,
    SetBeadStatus, EmitCondition, ResolveCondition, WithholdGate, ReleaseGate.
  - `AgentCommand`: Ping, Launch, SendPrompt, AnswerPrompt, Halt, **Approve{on, plan_version?}** (releases a
    withheld gate; plan_version rejects stale plan approvals), **ProvideAnswer{on, text}**.
- **Queries (read projections):** `DaemonStatus`, `Projects → ProjectView[]`, `Inbox{project} →
  {needs_you, items: InboxEntry[]}`, `Goals{project} → GoalView[]`, `Beads{goal} → BeadView[]`.
- **Views:** `ProjectView{id, workspace, name, autonomy, kind, repo_path, worktree_root, default_branch}`,
  `GoalView{id, project, name, branch, phase}`, `BeadView{id, goal, project, title, description,
  acceptance_criteria, status, assignee, provision, merged}`, `InboxEntry{condition, needs_you, on}`.
- **Domain enums (drive your status/strategy logic — exhaustive switch, `never` default):**
  `LifecyclePhase` (8), `DomainStatusKind` (Building|Reviewing|Question|Blocked|Resolving|Pending|Paused|
  Done), `RunState` (Idle|Working|Awaiting|Stalled|Dead), `GateKind` (Dispatch|Merge|GoalReview|Delivery|
  Plan — **5**), `ConditionKind` (9), **`ConditionCause`** (typed — e.g. Budget; this is what the Inbox
  renders for budget pauses), `AgentRole` (RootOrc|ProjectOrc|Captain|Engineer|Reviewer|Scout|BoardMember|
  ConflictResolver), `Harness` (Claude|OpenCode|Codex|Gemini|Fake). `EventKind` (the Delta payloads — ~18+,
  incl. AgentOutput, AgentRunStateChanged, AgentAwaitingInput, GoalPhaseSet, BeadStatusSet,
  ConditionEmitted/Resolved, GateWithheld/Released, ProjectConfigResolved).
- **Current `app/` scaffolding (Phase-0 walking skeleton — extend/replace, don't preserve):**
  `app/src/ws-client.ts` (`DaemonClient` raw-WS wrapper + `daemonUrlFromLocation`), `app/src/useDaemon.ts`
  (one hook subscribing Fleet on a system project), `app/src/App.tsx`, `app/src/StreamedPane.tsx`. Deps:
  react@19, vite@6, tailwindcss@4 (+ `@tailwindcss/vite`), `@orc/protocol`. **Not yet present:** TanStack
  Router, TanStack Query, Zustand, Storybook — Phase 4 introduces these.

## 6. Design/architecture forks to round-table BEFORE scaffolding

These are the non-trivial calls; converge them at the board, record each as an ADR or design.md decision.
**NOTE: the Phase-4 audit board already RESOLVED several of these — §1.5 is binding and supersedes the
open framing below.** Specifically: fork **A** → R2 (non-conversational Hub/Project + typed `DockSource`);
**B** → R3 (the full `ComposerState` union); **C** → R5/R8 (thin gateway + AgentStream/`Seq` model);
**E** → R11 (DAG is a t-spec'd component, not a spike); **H** → the corrected Sequencing in §1.5; and new
forks **J** (routing, R7) + the thin-gateway principle (**L**, R5). The remaining forks (D anti-slop split —
see R12; F label indirection; G LayoutShell — see R7; I composition — see R13) stand, refined by §1.5.

- **A. The orchestrator-conversation tension (load-bearing — backend↔design mismatch).** The design spec's
  dock talks to **Root-orc** (Hub) and **Project-orc** (Project) as conversational nodes. But the shipped
  backend decision (`close-homeless-backend-gaps`) is that **the pure fold IS the project/root orchestrator
  — there is NO live RootOrc/ProjectOrc agent** (only the Captain is an agent). So there is no agent stream
  to attach for Hub/Project "Native" conversations. Resolve: what does the dock show on Hub/Project? (Likely
  a deterministic-orchestrator surface — projections + command affordances + the War Log/activity stream —
  rather than a live agent transcript; the live agent transcript exists only for Captain/Engineer/Reviewer/
  Scout/Conflict-resolver runs.) This reshapes the ComposerState union and the dock's data source.
- **B. Accessible-behavior primitive** (a *real* Phase-4 decision per plan §5.5, not a footnote): **Radix vs
  React Aria vs hand-rolled** for keyboard-first interaction beyond ⌘K (menus, dialogs, tabs, focus mgmt).
  Decide against the anti-slop constraints (these libraries ship default styling/markup that must bend to
  seams-not-borders + tinted-chips + token purity).
- **C. The WS → TanStack-Query bridge with reconnect/resume.** How Snapshot/Delta map onto the Query cache;
  where the `Seq` cursor lives; how `AgentStream` ephemeral bytes vs `Fleet` durable deltas are modeled
  (likely Query for projections + a Zustand/stream buffer for terminal output); optimistic command results
  vs `Applied|Duplicate|Rejected`; the multi-`(project,topic)` subscription manager + backpressure.
- **D. Anti-slop as enforceable contract** (ADR-008): which of the 11 rules become **typed primitives**
  (e.g. a `StatusChip` that can only render a tinted variant; a `Surface` that only takes seam/elevation
  steps), which become **lint rules** (ban raw shadows, raw hex, marketing sizes), which become **visual-
  regression** gates. Make the wrong thing un-typeable first, lint second, snapshot third.
- **E. The dependency-graph DAG layout algorithm** — the t-spec must nail acceptance criteria (symmetric
  layered left-to-right, centerline-mirrored, bezier edges; 90° rotation on mobile). Decide build-vs-lib
  (e.g. elkjs/dagre vs hand-rolled) and the determinism/perf acceptance bounds. Plan calls this a "spike."
- **F. Theme-token purity enforcement + the Fantastical label-indirection layer** — both Phase-4 invariants
  even if final values/strings defer. How are tokens enforced as the *only* source of color/space? How is
  the chrome-label indirection layered so statuses/paths/ids/data are provably never remapped?
- **G. The `LayoutShell` boundary (ADR-009)** — the exact shared-core ↔ shell seam: what lives in the core
  (domain, hooks, gateways, primitives) vs each shell (desktop multi-pane + dock; mobile bottom-tabs +
  conversation-bar/sheet). Breakpoint selection from day one; Phase 7 must be additive.
- **H. OpenSpec decomposition** — how many Phase-4 changes? Likely candidates: (1) design-system/tokens +
  anti-slop enforcement, (2) component primitives + ComposerState machine + Storybook spine, (3) the shell +
  LayoutShell + navigation, (4) the WS data layer (transport + gateways + Query bridge + reconnect/resume).
  Sequence them (tokens → primitives → shell → data layer, or data-layer-early so primitives can demo live).
  Each gets its own capability spec + the "t-spec must nail" acceptance items.
- **I. Component composition/decomposition (Kent Dodds) — the port re-architecture.** The reference
  prototypes are flat HTML/CSS; your job is to decompose them into a **best-practice, Storybook-driven
  component library**: compound components (Kent Dodds / Tanner Linsley) with clear composition seams,
  presentational primitives that compose into molecules into the screen-level organisms (Phase 5 assembles
  the screens from these). Decide the primitive inventory + the composition boundaries (what's a shared
  primitive vs a screen-specific composition), the cva variant taxonomy, and which compound-component APIs
  the primitives expose — all demoed in Storybook before any wiring. This is *where* the "match the pixels,
  re-architect the components" mandate (§0) is operationalized.

## 7. Conventions (non-negotiable — these are the user's standing mandates)

- **Tailwind v4 ONLY.** Utilities + `@theme` tokens + `cva` variants + `@custom-variant` dark; `styles.css`
  holds only `@theme`/`@keyframes`/`@layer base`. **No raw CSS, no hand-rolled class defs, no `[data-*]`
  cascade overrides.**
- **Layered render/business-logic separation — Martin Fowler / Qiu, *Modularizing React Applications*
  (ADR-012; a standing user mandate):** **View** (humble/presentational, pure props→DOM, the only layer
  that renders) / **Hooks** (state, effects, view↔domain bridge) / **Domain** (plain TS, no React; Strategy
  pattern over status/condition logic; unit-tested without rendering) / **Data-access / anti-corruption
  gateways** (the only code that touches raw wire shapes). Render and business logic are strictly separated.
- **Component composition à la Kent Dodds (+ Tanner Linsley) — a standing user mandate:** compound
  components with explicit composition seams; thoughtful composition/decomposition (primitives → molecules →
  screen organisms); reusable primitives carry no business logic. The library is the deliverable; Phase-5
  screens are compositions of it.
- **Storybook-first:** every presentational component built + visually verified in isolation (with
  empty/loading/error/awaiting story-states) BEFORE it is wired to live data — Storybook is the UI
  validation/optimization layer where visual fidelity to the reference is achieved.
- **Strongest typing always:** discriminated unions mirrored from the wire, exhaustive `switch` with a
  `never` default, branded primitives, no `any`/stringly-typed blobs. The **domain model is the SoT; the
  wire is generated** — never hand-author a wire type.
- **Tests (Khorikov classical):** real collaborators — RTL + axe for components, Storybook as the visual
  bar, the WS layer + smoke shell against the **real `fake-agent`-driven daemon**, Playwright at desktop +
  mobile viewports (Phase 5+). **No sleeps; no retries on unit/integration/contract.** Pyramid ≈ Unit 35 /
  Integration 40 / Contract 5 / Component 15 / E2E 5.
- **Direct cutover:** replace the Phase-0 `app/` skeleton, don't preserve it; no `v2` naming; the
  `no-v1-survivors` gate stays green.

## 8. OpenSpec workflow + done-when

Use **`/openspec:proposal`** for each Phase-4 change: scaffold `proposal.md` (Why / What Changes / Impact),
`design.md` (the round-tabled forks + decisions + the "t-spec must nail" acceptance items), the spec deltas
under `specs/<capability>/spec.md` (`## ADDED Requirements`, each with ≥1 `#### Scenario:`; lead each
requirement with **SHALL/MUST in the first sentence** — the validator checks this), and `tasks.md` (ordered,
verifiable, dependency-aware). Cross-reference the deployed backend specs the UI consumes. Run
`openspec validate <id> --strict` until green.

**Done when:** the Phase-4 proposal(s) are scaffolded, `--strict`-valid, and **board-hardened** (the
dual-auditor + arch-board completeness/cohesion pass run and every finding applied); the forks in §6 are
each resolved with a recorded rationale; the plan/ADRs are updated if the round-table changed a decision;
and the NEXT `next-prompt.md` is prepared as the **apply** hand-off for the first Phase-4 change (sequenced
per fork H). Nothing is pushed — commits stay local on `feat/orc-v2`. Then report the decomposition + the
resolved forks for user review **before** any implementation session begins.
