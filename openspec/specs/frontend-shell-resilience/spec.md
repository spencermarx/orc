# frontend-shell-resilience Specification

## Purpose
TBD - created by archiving change add-frontend-shell-resilience. Update Purpose after archive.
## Requirements
### Requirement: The live Dock container fills the slot in both shells (no fifth layer)
The Dock SHALL be brought live: a **`useDock(entity)`** hook (over `useDockSource` + the per-arm hooks)
returns the dock **view-model**, and a **props-only `view/` `Dock` chrome** renders it, composed at the shell
root into the 4a `DockSlot` region — desktop (right-edge dock) and mobile (the §29 conversation-bar → pull-up
sheet) share the **one view-model, two presentations**. There SHALL be **no fifth `features/` layer** (the
hook returns the VM; the chrome is props-only; the shell root composes). On **AgentRun** it renders the live
transcript (`useAgentStream` → `TerminalStream`) + the `Composer` (state via `useComposerState`, actions via
`useCommand` → SendPrompt/AnswerPrompt/Halt); on **OrchestratorSurface** it renders the War-Log (`useWarLog`)
+ Inbox (`useInbox`) + command affordances, with **no composer** (R2). **Native/Reach:** the active entity is
`reachTarget(native, shellStore.reachTarget)`; Reach swaps the dock header to "talking to ‹node›" + a one-tap
"← back to ‹native›". The OrchestratorSurface dock SHALL render an honest **"no recent activity yet"** empty
state until Fleet deltas arrive (BF-3 — never a fabricated seed); the transcript SHALL render text faithfully
without depending on SGR color (BF-4 — color pends the Phase-5 raw-PTY fix).

#### Scenario: Native AgentRun shows transcript+composer; Hub/Project shows War-Log, no composer
- **WHEN** the dock's active entity is a run's inhabiting agent (AgentRun)
- **THEN** it renders the live `TerminalStream` + the `Composer`; **WHEN** it is a Workspace/Project
  (OrchestratorSurface) it renders War-Log + Inbox + affordances with no composer — and a cold War-Log shows
  the honest "no recent activity yet" empty, not a fake

### Requirement: The daemon-disconnected degraded shell, per ConnectionStatus
The shell SHALL render the daemon-liveness state from `useConnection()` as an **exhaustive switch over the
4-arm `ConnectionStatus`** (`never` default) — the operator must always know the daemon's liveness:
**Connecting** → a neutral loading shell (no alarm), dock/composer pending; **Connected** → full live, the
`LiveNub` pulses; **Reconnecting** → a **non-blocking** banner/seam using `--color-seam-reconnect`, the shell
stays navigable, the live nub **halts its pulse**, the AgentStream shows the honest "reconnected" seam on
resume; **Disconnected** → a degraded **overlay** using `--color-shell-degraded` with the dock + composer
**disabled** (not hidden — never a silently-dead-but-interactive surface). The **live indicator "N live"**:
`useConnection() === Connected` gates the nub pulse; the live-run count supplies N.

#### Scenario: Disconnected disables the dock visibly; Reconnecting is non-blocking
- **WHEN** `ConnectionStatus` is `Disconnected`
- **THEN** a degraded overlay renders (`--color-shell-degraded`) and the dock/composer are disabled (visible,
  not hidden); **WHEN** `Reconnecting`, a non-blocking banner (`--color-seam-reconnect`) shows, the shell stays
  navigable, and the live nub stops pulsing

### Requirement: Error boundaries isolate route failures; rejections surface as toasts
The shell SHALL place **React error boundaries** (the one legitimate class-component use): a per-route-region
boundary wrapping the `<Outlet/>` in each shell + a top-level `AppErrorBoundary`. A render throw SHALL degrade
that region to a recoverable props-only error surface while the shell **chrome** (nav, dock, connection seam)
survives. A command `Rejected{reason}` (`useCommandResult`) SHALL surface as a **toast** (pushed to the 4a
shell-store toast queue, rendered by a `Toaster`, react-aria alert pattern) — **no optimistic rollback**
(ADR-019; the authoritative deltas fold real state); `Applied`/`Duplicate` are silent.

#### Scenario: A route throw degrades its region, not the shell
- **WHEN** a route main throws during render
- **THEN** its region shows a recoverable error surface while the sidebar/top-bar/dock/connection-seam remain
  functional; **AND WHEN** a command is `Rejected`, a toast surfaces the reason and nothing is rolled back

### Requirement: The breakpoint and jump wiring
The shell SHALL wire the two deferred seams: **breakpoint→DAG `orientation`** (`useViewport()` → `horizontal`
on desktop / `vertical` on mobile → `useDependencyGraph(goal, {orientation})`, exercising the 3c rotation
capability) and **jump→`onSelectBead`** (a DAG node tap navigates to the bead's canonical route via the
router, per the 4a breadcrumb model — jump rewrites to the canonical path).

#### Scenario: Mobile rotates the DAG; a node tap jumps to the bead's canonical route
- **WHEN** the viewport is mobile, the dependency graph renders in `vertical` orientation
- **AND WHEN** a node is tapped, the router navigates to that bead's canonical route and the breadcrumb
  rewrites to its canonical path

### Requirement: The R10 end-to-end scripted browser lane is the gate
The change SHALL include the **R10 scripted browser lane** against the real `fake-agent`-driven daemon (not a
stub) proving the **daemon-drivable** chained flow end-to-end on the real shell: connect+auth → the shell
renders (Connecting→Connected) → drill to a run → the `Composer` transitions Working→Awaiting(Permission)→
answered (a real typed `AnswerPrompt{Approve}` via the live Composer) → the run resumes → a dropped-delta gap
surfaces the honest "reconnected" seam → a forced socket drop shows the non-blocking Reconnecting banner →
auto-reconnect → recovery (the durable Fleet + transcript resume). The **Session route main** SHALL minimally
render the live `TerminalStream`+`Composer` for the lane (the primitives exist; this is not a Phase-5 screen).
Assertions are on DOM/test-ids with web-first `expect` polling (no sleeps).

Three legs are **backend-blocked from the wall-clock browser lane** and are therefore proven deterministically
in the app RTL lane instead, with their live-driving homed to the Phase-5 backend predecessor sweep: the
**Stalled→respawn** chain (BF-5 — the daemon's `HealthPolicy` is a hardcoded 15-min stall with no boot
override) and the **Inbox condition appear+auto-clear** (BF-6 — a bare fleet run raises no routing-Inbox
condition; goal/bead creation is BF-2-blocked) are folded+rendered deterministically in `app` `dock.test.tsx`;
the **Disconnected overlay** arm (the gateway reaches `Disconnected` only on a deliberate teardown / pre-connect,
never on a network drop, which is `Reconnecting`) is proven across the full `ConnectionStatus` render map in
`app` `resilience.test.tsx`.

#### Scenario: The chained flow passes against the fake-agent daemon
- **WHEN** the R10 lane runs against the real daemon + `fake-agent`
- **THEN** all daemon-drivable steps pass — connect, drill, the Composer state transitions incl. a typed
  Permission answer, the honest dropped-delta seam, and a forced socket drop → Reconnecting banner →
  reconnect-resume recovery

#### Scenario: The backend-blocked legs are proven in the RTL lane and homed
- **WHEN** the wall-clock browser lane cannot drive Stalled→respawn (BF-5), an Inbox condition (BF-6), or the
  Disconnected overlay (gateway semantics)
- **THEN** their frontend fold+render is proven deterministically in the app RTL lane (`dock.test.tsx` /
  `resilience.test.tsx`), and their live-driving is recorded in `backend-follow-ups.md` (BF-5/BF-6) homed to
  the Phase-5 backend predecessor sweep — nothing is silently dropped

