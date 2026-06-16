# frontend-shell-routing Specification

## Purpose
TBD - created by archiving change add-frontend-shell-routing. Update Purpose after archive.
## Requirements
### Requirement: A shell-agnostic SPA route tree with placeholder mains
The app SHALL use **TanStack Router** (a real route tree — orthogonal to the cut TanStack *Query*; it does
not duplicate the gateway projection) as a **client-only SPA (no SSR)**. One **shell-agnostic route tree**
SHALL encode the canonical hierarchy: `/` (Hub), `/inbox`, `/p/$projectId` (Project), `/p/$projectId/g/$goalId`
(Goal), `/p/$projectId/g/$goalId/b/$beadId` (Session/Bead) — deep-linkable. Route `main`s SHALL render
**placeholder/skeleton** components (the Phase-5 screens fill them); no screen is built here. The route tree
SHALL be shell-agnostic — route content is layout-neutral; the LayoutShell decides region placement.

#### Scenario: A deep link resolves to a placeholder main
- **WHEN** the app loads at `/p/X/g/Y/b/Z`
- **THEN** the router resolves the Session route and renders its placeholder main inside the active shell, with
  the breadcrumb showing the canonical path

### Requirement: The breadcrumb is the canonical back-stack, not browser history
The breadcrumb SHALL be the **canonical ancestor path of the current node** (monospace, segment-by-segment,
chrome nouns via `relabel(ChromeTerm)` + machine-truth ids from route params, the current segment in primary
text, no box). **Drilling** SHALL push a deeper canonical segment (navigate to the child's canonical route);
**jumping** (⌘K / a cross-hierarchy tap) SHALL rewrite the breadcrumb to the **target's canonical path** (that
path becomes the back-stack). The breadcrumb segments SHALL be the **in-app back affordance** (each navigates
to its canonical ancestor route); the URL SHALL always be the current node's canonical path (deep-linkable).
The breadcrumb back-stack SHALL NOT be conflated with raw browser history (after a jump, the in-app back
follows the canonical chain, not the jump origin). The breadcrumb↔URL mechanism SHALL be covered by golden
navigation tests (drill-push, jump-rewrite-canonical, deep-link-seed, segment-click-back).

#### Scenario: Jump rewrites to the canonical path; in-app back follows the canonical chain
- **WHEN** the user jumps from one node to a deep node in another branch
- **THEN** the breadcrumb becomes the target's canonical path and the URL is that canonical path; clicking a
  breadcrumb segment navigates to that canonical ancestor (not back to the jump origin)

### Requirement: A responsive LayoutShell selecting one of two shells over a shared core
The app SHALL render **one shared core** (the gateway provider, the shell-store provider, the router, the
error/degraded wrapper) that **selects and mounts exactly ONE shell** via a `useViewport()` `matchMedia` hook
(`useSyncExternalStore` over the MediaQueryList): a **desktop shell** (3-zone: sidebar ~236px collapsible /
top-bar ~46px [breadcrumb · live nub + "N live" · the ⌘K button] / main / dock region ~312px collapsible) and
a **mobile shell** (top app bar + scroll region + bottom tab bar / conversation-bar region). It SHALL NOT
dual-render both shells with CSS visibility (desktop chrome must never mount on mobile; the dock↔conversation-
sheet is a re-composition). **Both shells SHALL ship in this change (mobile is day-one — ADR-009).** All
session/view state SHALL live in the shared-core providers **above** the shell, so crossing the breakpoint
mid-session preserves the route, the breadcrumb back-stack, the dock/reach state, and the live gateway
subscription **without a reconnect** (the state-continuity invariant).

#### Scenario: Crossing the breakpoint preserves state
- **WHEN** the viewport crosses the breakpoint mid-session (resize / rotate)
- **THEN** the other shell mounts and the route + breadcrumb back-stack + dock-open/reach + the live
  subscription are all preserved (no reconnect, no lost place)

### Requirement: The ephemeral shell state is a tiny useSyncExternalStore store (not Zustand)
The ephemeral UI-chrome state SHALL be held in a **small `useSyncExternalStore` external store** (the gateway
pattern — `getSnapshot`/`subscribe`/typed mutators), provided in the shared core — **NOT Zustand** (consistent
with ADR-019's single store idiom; no new dependency beyond the router). It SHALL hold `sidebarCollapsed`,
`dockOpen`/`dockCollapsed`, `reachTarget: EntityRef | null`, `beadView: Bento | Graph`, `paletteOpen`, and the
toast queue — strongly typed, with a discriminated mutator set. Routing state stays in the router (not
duplicated). The store lives above the shell swap (so the continuity invariant holds).

#### Scenario: Shell state survives a shell swap
- **WHEN** the shell store holds `dockOpen=true, reachTarget=R` and the viewport crosses the breakpoint
- **THEN** the newly-mounted shell reads the same store (dock open, reach R) — the state is not reset

### Requirement: Shell regions are props-only view chrome composed at the shell root (no fifth layer)
The shell **regions** (Sidebar, TopBar, Breadcrumb, the Dock region slot) SHALL be **props-only `view/`
components** (no hooks/gateway imports — dep-cruiser-enforced). The two `LayoutShell`s + the route elements
SHALL be the **composition root** that calls hooks (returning view-models) and passes props to the chrome —
there SHALL be **no fifth `features/`/`containers/` layer**. The **⌘K `CommandTrigger`** (the 3a primitive — a
real button, never a fake input) SHALL open a **focus-trapped palette stub** (the keybinding + focus-trap seam;
the palette content is Phase-5). The **Dock region** SHALL render as a placeholder slot here (its live
container is change 4b). `app/src/App.tsx`/`StreamedPane.tsx` (the walking skeleton) SHALL be **deleted**
(direct cutover) and replaced by the shell root; the walking-skeleton e2e SHALL be re-pointed and stay green.

#### Scenario: The shell composes props-only chrome without a fifth layer
- **WHEN** dep-cruiser scans the shell
- **THEN** the `view/` region components import no hooks/gateway; the LayoutShell/route root is the only place
  hooks are called and composed into chrome; no `features/` layer exists; no `@tanstack/query`/`zustand` import

