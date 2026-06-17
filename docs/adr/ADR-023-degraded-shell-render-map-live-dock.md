# ADR-023: The degraded-shell render map + the live Dock (one VM, two presentations); error boundaries; no optimistic reconcile

- **Status:** **Accepted**
- **Source of truth:** [`frontend-shell-resilience`](../../openspec/specs/frontend-shell-resilience/spec.md) (Phase 4, change 4b — the live Dock + the R9 resilience UI + the R10 end-to-end lane)
- **Supplements / extends:** [ADR-009](ADR-009-shared-core-two-shells.md) (the live Dock is the one-VM-two-presentations realization of two shells over one core), [ADR-019](ADR-019-tanstack-cut-usesyncexternalstore-bridge.md) (no optimistic reconcile — the Rejected-toast surfaces; the deltas fold real state), [ADR-022](ADR-022-matchmedia-shell-selection-state-continuity.md) (the shell store the toast queue + reach target ride), [ADR-021](ADR-021-spa-routing-breadcrumb-canonical-back-stack.md) (the jump→canonical-route wiring), [ADR-012](ADR-012-layered-react-storybook-first.md) (no fifth `features/` layer). Records the [phase-4 plan §1.5 change-4 board's 4b rulings](../../v2-specs/_planning/phase-4-frontend-plan.md).

## Context
Change 4a shipped the structural shell (routing + both LayoutShells + the shell store + the `DockSlot`
placeholder). 4b had to bring it alive and decide three things the board reserved: **(1)** how the live Dock
composes without re-introducing a layer; **(2)** how the operator always knows daemon liveness — the
product's core promise ("reliability is the product"); **(3)** what happens when a command is rejected or a
route throws. Tempting wrong answers: a fifth `features/` layer to hold the Dock's data+chrome; hiding the
dock when the daemon is down; an optimistic mutation layer that rolls back on `Rejected`.

## Decision
**The live Dock is one view-model, two presentations — no fifth layer.** A `useDock(project, native, disabled)`
hook returns the `DockVM` (Native/Reach resolution via `reachTarget`, the per-arm fold: AgentRun transcript +
Composer | OrchestratorSurface War-Log + Inbox); a **props-only `Dock` chrome** renders it; the shell root
composes it into the 4a Dock region (desktop right-edge column / mobile §29 conversation bar). The hook
returns the VM; the chrome stays presentational (dep-cruiser-clean) — there is **no `features/` layer**.

**The degraded shell is an exhaustive `never`-defaulted switch over the typed 4-arm `ConnectionStatus`** —
the operator must *always* know the daemon's liveness. **Connecting** → neutral loading (no alarm: a first
connect, not a loss). **Connected** → full live; the `LiveNub` pulses; "N live" = connection gates the pulse,
the live-run count supplies N. **Reconnecting** → a *non-blocking* banner (`--color-seam-reconnect`), the
shell stays navigable, the nub halts, the AgentStream shows the honest seam on resume. **Disconnected** → a
degraded overlay (`--color-shell-degraded`) with the dock/composer **disabled but visible** — never a
silently-dead-but-interactive surface.

**Error boundaries are the one legitimate class-component use:** a per-route-region `ErrorBoundary` wraps the
`<Outlet/>` (route path as a reset key → the region heals on navigation) + a top-level boundary in `AppRoot`.
A render throw degrades that region to a recoverable surface while the chrome (nav, dock, seam) — outside the
boundary — survives.

**No optimistic reconcile (ADR-019).** A command `Rejected{reason}` surfaces as a toast pushed to the shell
store's queue (react-aria alert); the authoritative deltas fold real state anyway, so nothing rolls back.
`Applied`/`Duplicate` are silent.

## Realization
Landed in the **live Dock + shell-resilience change** (Phase 4, change 4b): `useDock` + the props-only `Dock`
(both shells; `DockSlot` deleted), the exhaustive degraded-shell switch + `ReconnectBanner`/
`DisconnectedOverlay`, the `ErrorBoundary` + `ErrorSurface`, the Rejected-toast hook + `Toaster`, the
breakpoint→DAG-`orientation` + jump→`onSelectBead` wiring, and the minimally-lit live Session/Goal mains.
Proven by the Dock Storybook VR, the R9 RTL/axe lane (the degraded map per `ConnectionStatus`, error-boundary
recovery, the Rejected toast, plus the frontend folds of stall→respawn + Inbox), and the **R10 scripted
browser lane** against the real `orcd` + `fake-agent` (connect → drill → Composer Working→Permission→answered
via a real `AnswerPrompt{Approve}` → honest seam → forced-drop → reconnect-resume). A latent `useProjection`
bug (snapshot-only cache key returned a stale value when a run-keyed selector's identity flipped on an
unchanged snapshot) was fixed to key the cache on selector identity. Three R10 legs not drivable by the
current daemon in wall-clock — stall→respawn (15-min hardcoded `HealthPolicy`, no boot override) + an Inbox
condition (a fleet run raises none; BF-2-blocked) + the Disconnected overlay (gateway reaches `Disconnected`
only on a deliberate teardown) — are proven in the RTL lane and, where a backend change is needed, escalated
to `backend-follow-ups.md` (BF-5/BF-6, homed to the Phase-5 backend predecessor sweep). **This completes
Phase 4.**

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
