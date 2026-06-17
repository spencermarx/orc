# Tasks — Live Dock + shell resilience + the end-to-end lane (Phase-4 change 4b)

The live capstone: wire the existing hooks/primitives into the 4a shell. **No new deps.** Completes Phase 4.

## 1. The live Dock container (fills 4a's DockSlot, both shells)

- [x] 1.1 `app/src/hooks/use-dock.ts` — `useDock(entity)` returns the dock VM over `useDockSource` +
  (AgentRun) `useAgentStream`/`useComposerState`/`useCommand` | (OrchestratorSurface) `useWarLog`/`useInbox`.
  Active entity = `reachTarget(native, shellStore.reachTarget)`.
- [x] 1.2 `app/src/view/shell/Dock.tsx` — props-only chrome rendering the VM: AgentRun → `TerminalStream` +
  `Composer`; OrchestratorSurface → War-Log + Inbox + affordances (no composer); the Reach header ("talking
  to ‹node›" + "← back to ‹native›"). Replace the `DockSlot` placeholder in DesktopShell (right-edge) +
  MobileShell (conversation-bar/sheet). No fifth layer; composition at the shell root.
- [x] 1.3 BF-3: OrchestratorSurface cold dock → honest "no recent activity yet" empty (fold Fleet forward; no
  fake seed). BF-4: transcript renders text faithfully; no hard dependency on SGR `Treatment` color.
- [x] 1.4 Storybook VR (fixture VMs): AgentRun live/idle/awaiting(Permission)/stalled/dead, OrchestratorSurface,
  Reach header, collapsed, the BF-3 empty.

## 2. The R9 resilience UI

- [x] 2.1 The degraded shell — an exhaustive `useConnection()` switch (`never` default): Connecting →
  neutral-loading; Connected → full + nub pulse; Reconnecting → non-blocking banner (`--color-seam-reconnect`)
  + nub-halt + honest reconnect seam; Disconnected → overlay (`--color-shell-degraded`) + dock/composer
  disabled. The "N live" indicator (connection gates the pulse; the run-set supplies N).
- [x] 2.2 Error boundaries (class components): `RouteErrorBoundary` around each shell's `<Outlet/>` +
  `AppErrorBoundary` at the root; a throw degrades the region to a props-only error surface, chrome survives.
- [x] 2.3 The Rejected-toast: `useCommandResult` → `Rejected{reason}` → push to the shell-store toast queue;
  a `Toaster` view (react-aria alert); no optimistic rollback; Applied/Duplicate silent.
- [x] 2.4 RTL+axe: the degraded render map per ConnectionStatus; a route throw recovers; the Rejected toast.

## 3. The deferred wiring

- [x] 3.1 breakpoint→`orientation`: `useViewport()` → desktop horizontal / mobile vertical →
  `useDependencyGraph(goal, {orientation})`.
- [x] 3.2 jump→`onSelectBead`: a DAG node tap → router-navigate to the bead's canonical route (4a breadcrumb
  model — jump rewrites to canonical).

## 4. The R10 end-to-end scripted browser lane (the gate)

- [x] 4.1 Minimally light the Session route main with the live `TerminalStream`+`Composer` (primitives exist;
  not a Phase-5 screen).
- [x] 4.2 The scripted lane vs the real `fake-agent` daemon (`e2e/tests/r10-shell-resilience.spec.ts`;
  DOM/test-id assertions, web-first polling, no sleeps): connect+auth → shell renders (Connecting→Connected)
  → launch (side WS) → drill to the Session main → Composer Working→Awaiting(Permission)→answered (real
  `AnswerPrompt{Approve}`) → run resumes → dropped-delta honest seam → forced socket drop → Reconnecting
  banner → reconnect-resume recovery. (Menu await is BF-1-limited; exercise Permission.)
  - **Homed (backend-blocked from the wall-clock lane → proven in the app RTL lane + escalated):**
    **Stalled→respawn** (BF-5: 15-min hardcoded `HealthPolicy`, no boot override) + **Inbox appear+auto-clear**
    (BF-6: a fleet run raises no routing-Inbox condition; BF-2-blocked) → folded+rendered in `app`
    `dock.test.tsx`; the **Disconnected overlay** (gateway only reaches `Disconnected` on deliberate teardown)
    → proven in `app` `resilience.test.tsx`. BF-5/BF-6 recorded in `backend-follow-ups.md`, homed to the
    Phase-5 backend predecessor sweep.

## 5. Direct cutover

- [x] 5.1 Remove the `DockSlot` placeholder usage (replaced by the live Dock); retire or re-point the
  walking-skeleton e2e (the R10 lane is now the live proof). No dead placeholder survives.

## 6. Validate

- [x] 6.1 `openspec validate add-frontend-shell-resilience --strict`.
- [x] 6.2 `pnpm -r build` + `pnpm -r lint` (dep-cruiser: Dock chrome props-only, hook returns VM, no fifth
  layer, no new deps) green; `tsc --noEmit`; the Dock VR + the R9 RTL/axe + the R10 scripted lane green;
  `pnpm e2e` green; perf budget (no regression past the 140 kB ceiling); `no-v1-survivors` green. Then
  **archive** and report.

## Out of scope (homed)

- The Phase-5 **screens** + the ⌘K palette content + the bento⇄graph toggle + the bead picker + session-
  scrollback virtualization → **Phase 5** (preceded by the backend predecessor sweep BF-1/2/3/4). Native
  mobile gestures/haptics → **Phase 7**. Optimistic reconcile → **cut** (ADR-019).
