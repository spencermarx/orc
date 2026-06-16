## Context

Phase-4 change 4a: the structural application shell — routing + both LayoutShells + the shell store + nav
chrome, rendering placeholder mains. The Phase-4 capstone's first half (4b = the live Dock + R9 + R10).
The headless half of every fork already shipped: `useConnection`/typed `ConnectionStatus`, `useDockSource`,
the 12 hooks, the props-only primitives (incl. `CommandTrigger`, `Composer`, `TerminalStream`,
`DependencyGraph`), the `--color-shell-degraded`/`--color-seam-reconnect` tokens. `App.tsx` is the throwaway
to delete. No router/store lib installed. A 4-member board deliberated; this records the converged decisions.

## Decisions (board-resolved)

- **F1 — SPLIT change 4 → 4a (structural) + 4b (live) (unanimous).** Distinct risk profiles + gates; fusing
  them risks a vacuous gate (a green "shell" hiding a Dock that never rendered a live frame). 4a gates
  *navigation correctness* (route to every node, drill/jump/back, breakpoint flips shells with continuity,
  mains are placeholders) — provable with zero live data. 4b gates the live Dock + resilience under real
  `fake-agent` frames + disconnect + rejection. **The Dock REGION SLOT is in 4a (placeholder); the live Dock
  CONTAINER is 4b** (container needs a shell to live in; life needs the slot). Sequencing: 4a → 4b strictly.
- **F2 — TanStack Router: justified; SPA-only.** The opposite of the Query cut — a real route tree (5 node
  types + deep-link + nested layouts that map onto the LayoutShell), no gateway duplication (URL ≠ projection).
  Hand-rolling a typed router + history sync is rebuilding it badly (a YAGNI inversion). **SPA-only/no-SSR**
  (localhost daemon + WS push; client-only hydration via the gateway) — recorded as ADR-021.
- **The breadcrumb canonical back-stack (the highest-rework-risk seam).** The breadcrumb is the **canonical
  ancestor path of the current node** — the route tree encodes it (`/p/X/g/Y/b/Z` → `orc/X/Y/Z`), labels via
  `relabel(ChromeTerm)` + machine-truth ids from params. **Drill** = navigate to a deeper canonical route
  (pushes a segment); **jump** = navigate to the target's **canonical path** (the breadcrumb re-derives to
  that path — §8 "that path becomes the new back-stack"). The clickable breadcrumb segments are the **in-app
  back affordance** (each → its canonical ancestor route); the URL is always the current node's canonical path
  (deep-linkable). **The breadcrumb back-stack is NOT raw browser history** — conflating them is the trap
  (browser-back after a jump goes to the jump origin, not the canonical parent; the breadcrumb must follow the
  canonical chain). Whether the canonical stack is purely route-derived or store-held-and-URL-mirrored is the
  one mechanism the apply session pins FIRST with **golden nav tests** (drill-push, jump-rewrite-canonical,
  deep-link-seed, segment-click-back); the **invariant is fixed here**: breadcrumb = canonical path of current
  node; back follows the canonical chain; URL is canonical; browser history is orthogonal. (The board split
  route-derived vs store-held; the invariant is shared and is what the spec fixes.)
- **F3 — LayoutShell: matchMedia selector, mount ONE shell (unanimous); both shells day-one.** The two shells
  have *structurally different region trees* (desktop sidebar+dock+multipane vs mobile bottom-tabs+
  conversation-sheet) — a mount-time selection, not a CSS reflow. CSS dual-render would keep desktop chrome
  (sidebar tree, hover affordances) alive on mobile (violates §29.1 "never cram desktop chrome on a phone" +
  a11y/focus hazards) and cannot honestly turn a right-edge dock into a pull-up sheet. `useViewport()` reads
  `matchMedia(<bp>)` via `useSyncExternalStore` (no new dep). **State-continuity invariant:** all session/view
  state (gateway subscriptions, the shell store, the route) lives in the **shared-core providers above the
  shell**, so crossing the breakpoint unmounts one shell tree and mounts the other but preserves route +
  back-stack + dock/reach + the live subscription (no reconnect). **Mobile is day-one** (ADR-009; AI-eng
  emphatic) — 4a builds both shells' structural chrome (the live Dock presentation in both is 4b).
- **F3 store — the tiny `useSyncExternalStore` shell store, NOT Zustand (unanimous).** ~40-60 lines, the
  gateway pattern (`getSnapshot`/`subscribe`/typed mutators), provided in the shared core. Holds the ephemeral
  UI-chrome state: `sidebarCollapsed`, `dockOpen`/`dockCollapsed`, `reachTarget`, `beadView`, `paletteOpen`,
  `toasts`. Consistent with the app's one store idiom (ADR-019 cut Zustand); zero new dep beyond the router;
  lives above the shell swap (so the continuity invariant holds). Routing state stays in the router, not
  duplicated here.
- **F4 — No fifth layer (unanimous).** The shell/route root IS the composition root the four-layer model
  always assumed: hooks return view-models; `view/` chrome (Sidebar, TopBar, Breadcrumb, Dock region) is
  props-only; the two `LayoutShell`s + route elements compose hooks-into-views at the root. The trap to refuse:
  a `features/shell/` directory of smart components that both call hooks and render — that's the fifth layer by
  another name. The shells call hooks *because they are the composition root* and delegate all rendering to
  props-only `view/` molecules; the dep-cruiser gate stays armed.
- **F8 — Placeholder mains; the Dock is a region.** Route `main`s render labeled placeholder/skeleton
  components (Hub/Inbox/Project/Goal/Session stubs); Phase-5 fills them. The Dock is a shell *region* (the slot
  in 4a; live in 4b), not a screen. The R10 lane (4b) will minimally light the Session main with the live
  `TerminalStream`+`Composer` (primitives already built) to assert the ComposerState machine end-to-end.

## Risks

- **The breadcrumb↔URL/history ownership (highest-rework-risk).** *Mitigation:* the invariant is fixed (above);
  the mechanism is pinned FIRST with golden nav tests; the breadcrumb is never bound to raw browser history.
- **State-continuity across the breakpoint.** *Mitigation:* all state in the shared-core providers above the
  shell; a breakpoint-crossing RTL test asserts route + back-stack + dock/reach preserved.
- **The walking-skeleton e2e during the App.tsx cutover.** *Mitigation:* re-point it at the shell (a route main
  rendering enough to assert WS connect + render), kept green; the full live proof is 4b's R10 lane.

## Deferred (homed)

4b: the live Dock container (both shell presentations) + the breakpoint→DAG-`orientation` + jump→`onSelectBead`
wiring + the R9 UI half (error boundaries, degraded shell, Rejected-toast) + the R10 end-to-end lane. Phase 5:
the screens + the ⌘K palette content + the bento⇄graph toggle + the bead picker. Phase 7: native mobile
gestures/haptics. The Phase-5 backend predecessor sweep (BF-1/2/3/4) precedes the Phase-5 surfaces.

## ADRs

ADR-009 Proposed→Accepted (SoT = this spec). NEW ADR-021 (SPA-only/no-SSR + the breadcrumb-canonical-back-stack
model). NEW ADR-022 (matchMedia shell-selection + state-continuity-in-shared-core). Update the stale §5.5
"WS→TanStack-Query bridge" prose (superseded by ADR-019).
