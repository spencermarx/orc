# Change: Add the shell + routing + LayoutShell (Phase-4 change 4a)

## Why

Phase-4 changes 1/2/3a/3b/3c are done (tokens, domain+gateway, primitives, hooks+stream, the DAG). Change 4
is the Phase-4 **capstone** — the application shell that the Phase-5 operator screens slot into — and the
board split it (its risk profiles + gates are distinct, like change 3): **4a (this) = the structural shell**
(routing + both LayoutShells + the shell store + nav chrome, rendering placeholder mains) and **4b = the live
capstone** (the Dock container wired to the 3b hooks + the R9 resilience UI + the R10 end-to-end lane). 4a
proves *navigation correctness* with zero live data; 4b proves the shell *comes alive and survives failure*.
The scope below is board-resolved (the decomposition, TanStack Router + the breadcrumb-back-stack model, the
matchMedia LayoutShell, the store choice, the no-fifth-layer call — see `design.md`).

## What Changes

One **new capability spec** (no backend touched; the wire `protocol` consumed unchanged; no migration; the
only new runtime dep is **TanStack Router**):

- **ADD `frontend-shell-routing`** — the structural shell:
  - **Routing (TanStack Router, SPA-only/no-SSR):** one **shell-agnostic route tree** — `/` (Hub), `/inbox`,
    `/p/$projectId` (Project), `/p/$projectId/g/$goalId` (Goal), `/p/$projectId/g/$goalId/b/$beadId` (Session/
    Bead) — the path IS the canonical hierarchy. Route `main`s render **placeholder/skeleton** components
    (screens are Phase-5); deep-link resolves.
  - **The breadcrumb canonical back-stack:** the breadcrumb is the **canonical ancestor path of the current
    node** (mono, segment-by-segment, labels via `relabel(ChromeTerm)` + machine-truth ids from route params,
    current segment in primary text, no box). **Drill** pushes a deeper canonical segment; **jump** (⌘K / a
    cross-hierarchy tap) rewrites to the target's **canonical path** (that path becomes the back-stack — §8).
    Clickable segments are the in-app back affordance; the URL is the canonical path (deep-linkable). It is
    **NOT conflated with raw browser history** (the highest-rework-risk seam — nailed with golden nav tests).
  - **The responsive LayoutShell (ADR-009):** **both** a desktop shell (3-zone: sidebar ~236px collapsible /
    top-bar ~46px [breadcrumb · live nub+"N live" · ⌘K button] / main / dock region ~312px collapsible) and a
    mobile shell (§29: top app bar + scroll region + bottom tab bar / conversation-bar region) over **one
    shared core**, **selected by a `matchMedia` hook that mounts exactly ONE shell** (not CSS dual-render —
    the dock↔conversation-sheet is a re-composition, and desktop chrome must never mount on mobile). **State
    continuity:** all session/view state lives in the shared-core providers above the shell, so crossing the
    breakpoint preserves route + back-stack + dock/reach + the live subscription with no reconnect. **Mobile
    is day-one, not deferred** (ADR-009).
  - **The ephemeral shell store:** a tiny **`useSyncExternalStore`** external store (the gateway pattern, ~40
    lines — **NOT Zustand**, consistent with ADR-019): `sidebarCollapsed`, `dockOpen`/`dockCollapsed`,
    `reachTarget: EntityRef | null`, `beadView: Bento | Graph`, `paletteOpen`, and the toast queue.
  - **The shell regions as props-only `view/` chrome** (Sidebar, TopBar, Breadcrumb, the Dock region SLOT —
    a placeholder; live wiring is 4b) composed by each shell; the **⌘K `CommandTrigger`** (already a 3a
    primitive) opens a **palette stub** (a real focus-trapped overlay — "Phase 5" — proving the keybinding +
    focus-trap seam; the palette content is Phase-5-evicted).
  - **Direct cutover:** delete `app/src/App.tsx`/`StreamedPane.tsx` (the walking skeleton); the shell becomes
    the root. The walking-skeleton e2e is re-pointed (or retired in favor of 4b's R10 lane), kept green.

## Impact

- **New capability spec:** `frontend-shell-routing`. No deployed spec modified; no migration. **One new dep:
  TanStack Router** (routing — orthogonal to the cut TanStack *Query*; it does not duplicate the gateway).
  The shell store is hand-rolled (no Zustand).
- **`app/` changes:** `app/src/main.tsx` mounts the `AppRoot` (providers + router + the matchMedia shell
  selector); `app/src/view/shell/**` (the two shells + region chrome, props-only); `app/src/hooks/**` (the
  shell store + `useShellState`/`useBreadcrumbs`/`useViewport`); delete the walking-skeleton root.
- **CI gates:** types → eslint/dep-cruiser (the shell/route root is the composition root; `view/` chrome stays
  props-only; no fifth layer; no `@tanstack/query`/`zustand`) → Storybook visual-regression of **both shells +
  both region sets at desktop & mobile viewports** → RTL+axe on nav (**drill pushes; jump rewrites to
  canonical; deep-link resolves; a breakpoint crossing preserves store state + route**).
- **Decisions to record (ADRs):** **ADR-009** (two shells over shared core) flips Proposed→**Accepted** (its
  SoT is now this spec); **ADR-021** (SPA-only/no-SSR + the breadcrumb-canonical-back-stack model); **ADR-022**
  (matchMedia shell-selection + the state-continuity-in-shared-core invariant). Update the stale §5.5
  "WS→TanStack-Query bridge" plan prose (superseded by ADR-019 — direct cutover, not annotate).
- **Deferred to 4b:** the **live Dock container** (composing `useDockSource`/`useComposerState`/
  `useAgentStream`/`useWarLog`/`useInbox` + `Composer`/`TerminalStream` into the dock slot, Native/Reach), the
  breakpoint→DAG-`orientation` + jump→`onSelectBead` wiring, the **R9 UI half** (error boundaries, the
  daemon-disconnected degraded shell, the `Rejected`-toast), and the **R10 end-to-end scripted browser lane**
  (incl. the Session main minimally rendering the live `TerminalStream`+`Composer`).
- **YAGNI (NOT built):** the ⌘K palette content (Phase-5; only the trigger+stub), the Phase-5 screens (route
  mains are placeholders), animations/transitions, mobile-native gestures/haptics (Phase 7), optimistic
  reconcile (cut — ADR-019).
