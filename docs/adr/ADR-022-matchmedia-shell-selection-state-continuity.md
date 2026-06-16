# ADR-022: matchMedia shell-selection (mount one shell) + state-continuity in the shared core

- **Status:** **Accepted**
- **Source of truth:** [`frontend-shell-routing`](../../openspec/specs/frontend-shell-routing/spec.md) (Phase 4, change 4a — the responsive LayoutShell)
- **Supplements / extends:** [ADR-009](ADR-009-shared-core-two-shells.md) (the two-shells-over-one-core decision this records the *mechanism* for), [ADR-019](ADR-019-tanstack-cut-usesyncexternalstore-bridge.md) (the `useSyncExternalStore` idiom the viewport hook + shell store both use), [ADR-012](ADR-012-layered-react-storybook-first.md). Records the [phase-4 plan §1.5 change-4a board rulings](../../v2-specs/_planning/phase-4-frontend-plan.md).

## Context
ADR-009 fixed *two shells over one shared core*; change 4a had to choose **how** the shell is selected and
**how** state survives the selection. Two candidate mechanisms: (a) CSS dual-render both shells, toggling
visibility at the breakpoint; (b) a `matchMedia` selector that mounts exactly one shell. And the store
question: where does the ephemeral UI-chrome state (sidebar/dock/reach/beadView/palette/toasts) live so a
breakpoint crossing does not reset it — and is it Zustand (the ADR-017 forward claim, already cut by
ADR-019) or the gateway's `useSyncExternalStore` idiom?

The decisive observations. **(a) is dishonest and unsafe:** the two shells have structurally different
region trees, so CSS dual-render keeps desktop chrome (sidebar tree, hover affordances) mounted on a phone
(§29.1 violation + focus/a11y hazards) and cannot turn a right-edge dock into a pull-up sheet. **The store
must sit above the swap:** if shell-local, a mount/unmount at the breakpoint resets it — so it belongs in
the shared-core providers, and ADR-019 already established the single store idiom (no Zustand).

## Decision
**`useViewport()` selects and mounts exactly ONE shell — never a CSS dual-render.** The hook reads
`matchMedia(<breakpoint>)` via `useSyncExternalStore` (no new dependency); the composition root mounts
`DesktopShell` *or* `MobileShell`. Both ship day-one (ADR-009).

**State-continuity invariant:** all session/view state lives in the shared-core providers **above** the
shell — the gateway (the live subscription), the **shell store**, and the router (route + the route-derived
back-stack). So a breakpoint crossing unmounts one shell tree and mounts the other while preserving route +
breadcrumb back-stack + dock-open/reach + the live gateway subscription, **with no reconnect and no lost
place**.

**The shell store is a tiny `useSyncExternalStore` external store, NOT Zustand** (~120 lines: a pure
`reduceShell` over a discriminated `ShellAction` set + a `ShellStore` class exposing `subscribe`/
`getSnapshot`/`dispatch`, mirroring the gateway). It holds only ephemeral UI chrome (`sidebarCollapsed`,
`dockOpen`/`dockCollapsed`, `reachTarget`, `beadView`, `paletteOpen`, `toasts`) — routing state stays in
the router, never duplicated. The pure core lives in a `.ts` file (React-free, like `gateway.ts`); the
provider + selector hooks are the `.tsx` bindings (like `gateway-context.tsx`).

## Realization
Landed in the **shell + routing + LayoutShell change** (Phase 4, change 4a): `useViewport()`, the
`ShellStore` + `ShellStoreProvider` + `useShellState`/`useShellDispatch`, the shared-core `AppRoot`, and a
**breakpoint-crossing RTL continuity test** (flip the viewport mid-session; assert route + breadcrumb +
dock/reach preserved and the *other* shell mounted) + Storybook visual-regression of both shells. The live
Dock presentation + the breakpoint→DAG-`orientation` wiring are change 4b.

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
