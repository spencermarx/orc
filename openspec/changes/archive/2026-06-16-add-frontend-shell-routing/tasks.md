# Tasks — Shell + routing + LayoutShell (Phase-4 change 4a)

The structural shell: routing + both LayoutShells + the shell store + nav chrome, placeholder mains. One new
dep (TanStack Router); the shell store is hand-rolled. ZERO live data (the Dock container + R9 + R10 = 4b).
**Pin the breadcrumb↔URL model FIRST** (highest-rework-risk) with golden nav tests, then build outward.

## 1. The shell store + the breadcrumb model (pin first)

- [x] 1.1 The tiny `useSyncExternalStore` shell store (`getSnapshot`/`subscribe`/typed mutators; NOT Zustand):
  `sidebarCollapsed`, `dockOpen`/`dockCollapsed`, `reachTarget: EntityRef|null`, `beadView: Bento|Graph`,
  `paletteOpen`, `toasts`. Provided in the shared core. `useShellState(selector)`.
- [x] 1.2 The **breadcrumb canonical back-stack** + golden nav tests: breadcrumb = canonical ancestor path of
  the current route (labels via `relabel` + ids from params); **drill** = navigate child canonical (push);
  **jump** = navigate target canonical (rewrite); clickable segments = in-app back (→ canonical ancestor);
  URL = canonical; **NOT** raw browser history. Tests: drill-push, jump-rewrite-canonical, deep-link-seed,
  segment-click-back.

## 2. Routing (TanStack Router, SPA-only)

- [x] 2.1 Add TanStack Router; the shell-agnostic route tree: `/`, `/inbox`, `/p/$projectId`,
  `/p/$projectId/g/$goalId`, `/p/$projectId/g/$goalId/b/$beadId`; client-only (no SSR); deep-link resolves.
- [x] 2.2 Route `main`s render **placeholder/skeleton** components (Hub/Inbox/Project/Goal/Session stubs) —
  no Phase-5 screens. `useBreadcrumbs()` derives the canonical breadcrumb VM from the route match.

## 3. The LayoutShell (both shells, matchMedia, shared core)

- [x] 3.1 `useViewport()` = `matchMedia(<bp>)` via `useSyncExternalStore`; `AppRoot` mounts the shared core
  (GatewayProvider + shell-store provider + RouterProvider + the error/degraded wrapper) and selects+mounts
  **exactly one** shell. **State-continuity:** all state above the shell.
- [x] 3.2 **DesktopShell** (props-only chrome composed at the root): Sidebar (~236px collapsible, project→goal
  tree, ☰-on-collapse), TopBar (~46px: Breadcrumb + LiveNub+"N live" placeholder + the ⌘K `CommandTrigger`),
  Main (`<Outlet/>`), the Dock region **slot** (placeholder — live in 4b).
- [x] 3.3 **MobileShell** (§29, day-one): top app bar + scroll region (`<Outlet/>`) + bottom tab bar /
  conversation-bar region slot. Same view-models; mobile presentation.
- [x] 3.4 The ⌘K `CommandTrigger` → a focus-trapped **palette stub** (react-aria; "Phase 5"; proves the
  keybinding + focus-trap; content evicted to Phase 5).
- [x] 3.5 Breakpoint-crossing RTL test: route + back-stack + dock/reach + (when 4b lands) the live subscription
  preserved across a shell swap.

## 4. Direct cutover + gates

- [x] 4.1 **Delete** `app/src/App.tsx` + `StreamedPane.tsx`; `main.tsx` mounts `AppRoot`. Re-point the
  walking-skeleton e2e at the shell (a route main renders enough to assert WS connect + render); keep it green.
- [x] 4.2 Storybook VR: both shells + both region sets at desktop & mobile viewports; the collapsed/expanded
  states; the palette stub. RTL+axe on nav. dep-cruiser: shell regions props-only; the root is the only hook
  caller; **no fifth `features/` layer**; no `@tanstack/query`/`zustand`.

## 5. Record (ADRs + plan)

- [x] 5.1 ADR-009 Proposed→**Accepted** (SoT = this spec). NEW **ADR-021** (SPA-only/no-SSR + the breadcrumb-
  canonical-back-stack model). NEW **ADR-022** (matchMedia shell-selection + state-continuity-in-shared-core).
- [x] 5.2 Update the stale plan §5.5 "WS→TanStack-Query bridge" prose (superseded by ADR-019 — direct cutover).

## 6. Validate

- [x] 6.1 `openspec validate add-frontend-shell-routing --strict`.
- [x] 6.2 `pnpm -r build` + `pnpm -r lint` (dep-cruiser clean; only TanStack Router added; no Query/Zustand);
  `tsc --noEmit`; the golden nav tests + the breakpoint-continuity test + Storybook VR (both shells) + axe;
  `pnpm e2e` walking-skeleton green; `no-v1-survivors` green. Then **archive** and report.

## Out of scope (homed → 4b / Phase-5)

- The **live Dock container** + breakpoint→DAG-`orientation` + jump→`onSelectBead` wiring + the **R9 UI half**
  (error boundaries, degraded shell, Rejected-toast) + the **R10 end-to-end lane** (incl. the Session main's
  live TerminalStream+Composer) → **4b**.
- The Phase-5 screens, the ⌘K palette content, the bento⇄graph toggle, the bead picker → **Phase 5**. Native
  mobile gestures/haptics → **Phase 7**. Optimistic reconcile → cut (ADR-019).
