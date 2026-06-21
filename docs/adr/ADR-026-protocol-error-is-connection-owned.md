# ADR-026: Protocol-level `WireError` is connection-owned (an R9 toast), not a per-surface "error" acceptance state

- **Status:** **Accepted**
- **Source of truth:** [`frontend-project-surface`](../../openspec/specs/frontend-project-surface/spec.md) (the §13 surface composition Requirement) and [`frontend-gateway`](../../openspec/specs/frontend-gateway/spec.md) (the fold's `Error` handling). This ADR records the `add-project-surface` round-2 review resolution (N-1) and is folded back into both live specs.
- **Supplements / extends:** [ADR-023](ADR-023-degraded-shell-render-map-live-dock.md) (the R9 degraded-shell / connection-state render map this delegates protocol errors into).

## Context
The `frontend-project-surface` Requirement enumerated five acceptance-gating states (empty / loading / error /
reconnect / degraded), but the delivered `ProjectSurfaceState` union shipped four (disconnected / loading /
empty / ready + a `reconnecting` flag) — **no `error` arm**. The round-2 review (N-1) surfaced two facts that
turn this from a gap into a decision:

1. **There is no per-surface *data* error to model.** A `QueryResultKind` carries **no in-band error variant**
   (`Goals{project}` cannot return "failed"); a query that never resolves is `loading`, not `error`. The only
   error signal on the wire is `ServerMessage::Error(WireError)` where `WireError =
   Unauthorized | UnknownTopic | BadRequest{detail}` — all **protocol/connection-level**, **global** (not
   scoped to a project or a query).
2. **The fold silently swallowed it.** `fold.ts` returned `{ state, outbound: [] }` for the `Error` arm with a
   comment claiming "surfaced via the connection layer" — which was **not true**; nothing surfaced it.

A per-surface `error` arm fed from a global `WireError` would *mislabel* a connection-wide signal (e.g. an
unrelated `BadRequest`) as a Project-specific failure, and would force the four future Phase-5 surfaces
(Hub / Inbox / Bead / Goal) to each duplicate the same wrong mapping.

## Decision
**Protocol-level `WireError` is connection-owned, surfaced once at the connection layer — never a per-surface
acceptance state, never swallowed.**

1. **Surface, don't swallow.** The fold folds the latest `WireError` onto the projection (`FoldState.lastError`
   → `GatewaySnapshot.lastError`).
2. **Render once, globally.** `useProtocolErrorToasts` (mirroring `useRejectionToasts`) pushes an R9 toast for
   each new `WireError`, at the composition root — inherited by every surface, not duplicated per-surface.
3. **The surface owns only its data states.** `ProjectSurfaceState` = loading / empty / ready (data) +
   disconnected / `reconnecting` (connection-derived). The spec records that protocol `error` is connection/R9-
   owned; the five-item enumeration is reconciled to this split.

**Precedent.** The next four Phase-5 surfaces inherit this: a surface's state union models its *data*; global
protocol/connection errors are surfaced once by the connection layer. A genuine per-surface *data* error would
require a wire addition (a query-result error variant) first — escalate it, do not fabricate a surface state
from a global signal (the §28 honesty discipline applied to error reporting).

## Consequences
- `fold.ts` no longer silently drops `ServerMessage::Error`; a fold test pins the surfacing.
- The Project surface (and its successors) stay honest: no per-surface "error" that conflates a global
  protocol failure with this surface's data.
- A future first-class fatal treatment for `Unauthorized` (a blocking overlay vs a toast) can layer on the now-
  surfaced `lastError` without re-plumbing.
