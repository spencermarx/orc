## Context

Phase-4 change 4b: the live capstone — the Dock container + the R9 resilience UI + the R10 end-to-end lane,
on the 4a structural shell. Everything is wiring: post-4a, the shell (`DesktopShell`/`MobileShell`/`Sidebar`/
`TopBar`/`Breadcrumb`/`DockSlot` placeholder), the 12 hooks (`useDockSource`/`useComposerState`/`useAgentStream`/
`useCommand`/`useCommandResult`/`useConnection`/`useWarLog`/`useInbox`/`useDependencyGraph`/…), the props-only
primitives (`Composer`/`TerminalStream`/`DependencyGraph`/`LiveNub`), the typed `ConnectionStatus` union, and
the `--color-shell-degraded`/`--color-seam-reconnect` tokens all exist. This change's design is the **change-4
board's already-deliberated 4b half** (the board split change 4 → 4a/4b and resolved both); no re-board.

## Decisions (from the change-4 board's 4b rulings)

- **The Dock container — no fifth layer.** A **`useDock(entity)`** hook returns the dock view-model (over
  `useDockSource` + the per-arm hooks); the **props-only `Dock` chrome** renders it; composition is at the
  shell root (the shell passes the VM into the dock region, replacing 4a's `DockSlot` placeholder). Both shell
  presentations share the one VM: desktop = right-edge dock; mobile = the §29 conversation-bar → pull-up
  sheet. Arms: **AgentRun** → transcript (`useAgentStream` → `TerminalStream`) + `Composer` (state via
  `useComposerState`, actions via `useCommand` → SendPrompt/AnswerPrompt/Halt); **OrchestratorSurface** →
  War-Log (`useWarLog`) + Inbox (`useInbox`) + affordances, **no composer** (R2).
- **Native/Reach.** The active entity = `reachTarget(nativeNode, shellStore.reachTarget)`. Reach swaps the
  dock header to "talking to ‹node›" + a one-tap "← back to ‹native›" (clears `reachTarget`). The reach state
  is the 4a shell store (ephemeral view-state).
- **The R9 degraded-shell render map (per `ConnectionStatus`) — the operator must always know daemon liveness
  ("reliability is the product").** **Connecting** → neutral loading shell, no alarm (first connect, not a
  loss); dock/composer skeleton-pending. **Connected** → full live; the `LiveNub` pulses; composer enabled.
  **Reconnecting** → a **non-blocking** banner/seam (`--color-seam-reconnect`); the shell stays navigable; the
  nub **halts its pulse** (honest: not currently live); on resume the AgentStream shows the honest
  "reconnected" seam. **Disconnected** → a degraded **overlay** (`--color-shell-degraded`); the dock + composer
  are **disabled** (not hidden — never a silently-dead-but-interactive surface). The typed 4-arm union is
  sufficient; render is an exhaustive switch (`never` default).
- **Error boundaries** — the one legitimate class-component use: a `RouteErrorBoundary` wraps the route
  `<Outlet/>` region in each shell + a top-level `AppErrorBoundary` in `AppRoot`. A render throw degrades that
  region to a recoverable props-only error surface; the shell chrome (nav, dock, connection seam) survives.
- **The Rejected-toast** — `useCommandResult(key)` → `Rejected{reason}` → a toast pushed to the 4a shell-store
  toast queue; a `Toaster` view renders the queue (react-aria alert pattern for a11y). **No optimistic
  rollback** (ADR-019): the toast *surfaces* the rejection; the authoritative deltas fold real state anyway.
  `Applied`/`Duplicate` are silent.
- **The live indicator "N live"** — two sources, not conflated: `useConnection() === Connected` gates the
  `LiveNub` pulse (a dead daemon shows no live pulse); the **count N** = the count of runs in a live health
  state from the projection.
- **The deferred wiring** — **breakpoint→`orientation`**: `useViewport()` → desktop `horizontal` / mobile
  `vertical` → `useDependencyGraph(goal, {orientation})` (the DAG's rotation capability, wired here);
  **jump→`onSelectBead`**: a DAG node tap → router-navigate to the bead's canonical route (per 4a's breadcrumb
  model — jump rewrites to canonical).
- **BF-3 / BF-4 graceful (not blocking 4b).** BF-3: the OrchestratorSurface dock renders an honest "no recent
  activity yet" empty + folds Fleet deltas forward (no fake seed; the cold-seed query is the Phase-5 sweep).
  BF-4: the transcript/`TerminalStream` renders **text** faithfully (the 3b parser handles the capture-pane
  snapshot shape); **SGR color** pends the raw-PTY-bytes fix (Phase-5 sweep). 4b must NOT hard-depend on SGR
  `Treatment` tones for correctness.

## The R10 end-to-end gate (the change-4b gate)

The full chained agent flow against the real `fake-agent`-driven daemon (3b proved only the transport+render
leg; 4b proves the chain): **(1)** WS connect+auth → the 3-zone shell renders (Connecting→Connected, nub
pulses) → **(2)** drill to a run → Native `useDock` → AgentRun; transcript + `Composer` mount → **(3)** Composer
**Idle→Working** (SendPrompt; Queue + Stop shown) → **(4)** **Working→Awaiting(Permission)** → the typed
Approve/Deny affordance (`AnswerPrompt`) → answered → back to Working (Menu is BF-1-limited — exercise
Permission, the renderable path) → **(5)** **Stalled→respawn** (the quiet respawn seam surfaces) → **(6)** an
**Inbox condition appears then auto-clears** (`useInbox` decrements "Needs you" on resolve) → **(7)** **forced
disconnect** → Reconnecting banner → Disconnected overlay (dock/composer disabled) → **(8)** **reconnect →
recovery** (durable Fleet resumes via the cursor; the AgentStream shows the honest seam; back to Connected).
The Session route main minimally renders the live `TerminalStream`+`Composer` for this (primitives exist; not
a Phase-5 screen).

**Apply-time reconciliation (what the current daemon can drive in wall-clock).** Verifying the gate against
the real `orcd` surfaced three legs the wall-clock browser lane cannot drive — each **homed**, not cut:
- **(5) Stalled→respawn** — the engine `HealthPolicy` is a hardcoded **15-min stall / 30-min restart** with
  no boot override (`server.rs` boots `FleetState::reconciled` → `Default`). A real fake-agent only stalls
  after 15 minutes. **Homed:** `backend-follow-ups.md` **BF-5** (an `ORC_HEALTH_*` boot override) → the
  Phase-5 backend predecessor sweep. The **frontend** fold+render (the `Composer` Stalled arm + the quiet
  respawn seam) is proven deterministically in `app` `dock.test.tsx` (injected `AgentRunStateChanged{Stalled}`
  → `AgentRespawned` Fleet deltas).
- **(6) Inbox appear+auto-clear** — a bare fleet run's `AgentAwaitingInput` raises **no** routing-Inbox
  condition (Inbox conditions are orchestration-level; goal/bead creation is **BF-2**-blocked). **Homed:**
  **BF-6** → the Phase-5 sweep (downstream of BF-2). The **frontend** fold+render (the dock OrchestratorSurface
  "Needs you" increment/decrement via `useInbox`) is proven in `app` `dock.test.tsx` (injected `Inbox`
  QueryResult appear/clear).
- **(7) the Disconnected overlay** — the gateway reaches `Disconnected` only on a **deliberate** teardown /
  pre-connect; a real network drop is `Reconnecting` (retry-forever). So the wall-clock lane proves the
  realistic drop→**Reconnecting**→reconnect-resume path; the full `ConnectionStatus` render map (incl. the
  Disconnected overlay + the disabled dock) is proven deterministically in `app` `resilience.test.tsx` (the
  controllable transport drives every arm). No backend change is needed here (gateway semantics).

So the **live R10 browser lane** drives the daemon-drivable chain end-to-end on the real shell (connect →
render → launch → drill → Composer Working→Awaiting(Permission)→answered via a real `AnswerPrompt{Approve}` →
honest dropped-delta seam → forced drop → Reconnecting banner → reconnect-resume); the three legs above are
proven in the app RTL lane and (where a backend change is needed) escalated to `backend-follow-ups.md`.

## Risks

- **The degraded-shell honesty** is the product's core promise — a wrong render (e.g. an interactive-but-dead
  dock) is the worst outcome. *Mitigation:* the exhaustive `ConnectionStatus` switch + RTL cases per arm +
  the R10 disconnect/reconnect steps.
- **Error-boundary granularity** (a throw must degrade a region, not white-screen the shell). *Mitigation:*
  per-route-region + top-level boundaries; the chrome lives outside the route boundary.
- **The R10 lane is time/agent-dependent.** *Mitigation:* against the deterministic `fake-agent`; `wait_until`
  on DOM/test-ids, no sleeps; the parser/hooks are already unit-proven, so the lane asserts the chain.

## Deferred (homed)

Phase-5 (preceded by the backend predecessor sweep BF-1/2/3/4/**5**/**6**): the operator screens, the ⌘K
palette content, the bento⇄graph toggle, the bead picker, session-scrollback virtualization. The new BF-5
(boot `HealthPolicy` override) + BF-6 (a routing-Inbox condition for a fleet run, downstream of BF-2) unblock
the **live wall-clock** stall→respawn + Inbox legs of the R10 lane — proven in the 4b RTL lane meanwhile.
Phase-7: native mobile gestures. Cut: optimistic reconcile (ADR-019).
