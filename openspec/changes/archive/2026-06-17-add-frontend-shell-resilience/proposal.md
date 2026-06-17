# Change: Add the live Dock + shell resilience + the end-to-end lane (Phase-4 change 4b)

## Why

Change 4a shipped the structural shell (routing + both LayoutShells + the shell store + nav chrome +
placeholder mains + the **Dock region slot**). 4b is the live capstone — it **brings the shell alive**: the
Dock container wired to the 3b hooks, the breakpoint/jump wiring, the **R9 resilience UI**, and the **R10
end-to-end scripted browser lane**. It completes Phase 4: after 4b the shell is a complete, live, failure-
surviving frame that the Phase-5 operator screens slot into. The design is the change-4 board's already-
deliberated 4b half (the Dock Native/Reach wiring, the degraded-shell render map per `ConnectionStatus`, the
R10 8-step gate, the BF-3/BF-4 graceful handling) — see `design.md`. Almost everything is **wiring**: the
hooks, primitives, shell, tokens, and the `DockSlot` all exist; 4b composes them and adds the resilience
surface. No new runtime deps.

## What Changes

One **new capability spec** (no backend touched; the wire `protocol` consumed unchanged; no migration; no new
deps):

- **ADD `frontend-shell-resilience`** —
  - **The live Dock container** (fills 4a's `DockSlot`; both shell presentations — desktop right-edge dock +
    mobile conversation-bar/sheet — one view-model, two chromes): a **`useDock(entity)`** view-model hook over
    `useDockSource` → **AgentRun** (the live transcript via `useAgentStream` + the `Composer` via
    `useComposerState`/`useCommand` → SendPrompt/AnswerPrompt/Halt) | **OrchestratorSurface** (War-Log via
    `useWarLog` + Inbox via `useInbox` + command affordances — **no composer**, R2). **Native/Reach:** the
    active entity is `reachTarget(native, reachTarget-from-the-shell-store)`; Reach swaps the dock header to
    "talking to ‹node›" with a one-tap "← back to ‹native›". The Dock **chrome is props-only `view/`**; the
    hook returns the VM; composition at the shell root (**no fifth layer**). Honest **BF-3** empty state ("no
    recent activity yet" — never faked) and **BF-4** (text renders; SGR color pends the raw-PTY fix).
  - **The deferred wiring:** the **breakpoint→DAG `orientation`** (`useViewport` → `useDependencyGraph(goal,
    {orientation})` — desktop horizontal / mobile vertical) and **jump→`onSelectBead`** (a DAG node tap →
    router-navigate to the bead's canonical route, per 4a's breadcrumb model).
  - **The R9 resilience UI:** **React error boundaries** (per-route-region + a top-level `AppErrorBoundary` —
    the one legitimate class-component use; a route throw degrades that region to a recoverable props-only
    error surface while the shell chrome — nav, dock, connection seam — survives); the **daemon-disconnected
    degraded shell** driven by `useConnection` (the render map: **Connecting** → neutral loading, no alarm;
    **Connected** → full live, nub pulses; **Reconnecting** → a non-blocking banner via `--color-seam-reconnect`,
    the live nub halts its pulse, the AgentStream shows the honest "reconnected" seam on resume; **Disconnected**
    → a degraded overlay via `--color-shell-degraded`, the dock/composer **disabled** — the human must always
    know the daemon is down); the **`Rejected`-toast** (`useCommandResult` → `Rejected{reason}` → a toast in
    the 4a shell-store toast queue — **no optimistic rollback** (ADR-019); `Applied`/`Duplicate` silent). The
    **live indicator "N live"**: `useConnection` gates the pulse; the live-run count supplies N.
  - **The R10 end-to-end scripted browser lane** (the change-4b gate — the daemon-drivable chained flow vs
    the real `fake-agent` daemon, on the real shell): connect+auth → the shell renders → launch (side WS) →
    drill to the Session main → the `Composer` transitions **Working→Awaiting(Permission)→answered** (a real
    `AnswerPrompt{Approve}` via the live Composer) → the run resumes → a dropped-delta **honest seam** → a
    **forced socket drop → the Reconnecting banner → reconnect-resume recovery**. The **Session route main**
    minimally renders the live `TerminalStream`+`Composer` (the primitives already exist) so the ComposerState
    machine is asserted end-to-end on a real surface (still not a Phase-5 screen).
  - **Homed at apply-time (backend-blocked from the wall-clock lane; proven in the app RTL lane + escalated).**
    Verifying R10 against the real `orcd` surfaced three legs the wall-clock browser lane can't drive:
    **Stalled→respawn** (the `HealthPolicy` is a hardcoded 15-min stall, no boot override → **BF-5**) and an
    **Inbox condition appear+auto-clear** (a fleet run raises no routing-Inbox condition; goal/bead creation is
    **BF-2**-blocked → **BF-6**) — both folded+rendered deterministically in `app` `dock.test.tsx` and homed to
    the Phase-5 backend predecessor sweep (`backend-follow-ups.md`); and the **Disconnected overlay** (the
    gateway reaches `Disconnected` only on a deliberate teardown, never a network drop) — proven across the
    full `ConnectionStatus` map in `app` `resilience.test.tsx`. Nothing is silently dropped.

## Impact

- **New capability spec:** `frontend-shell-resilience`. No deployed spec modified; no migration; no new deps.
- **`app/` changes:** `app/src/hooks/use-dock.ts` (the Dock VM); `app/src/view/shell/Dock.tsx` (+ the
  Reach header) replacing the `DockSlot` placeholder in both shells; `app/src/view/shell/{ErrorBoundary,
  DegradedShell,Toaster}.tsx`; the breakpoint→orientation + jump→onSelectBead wiring at the shell/route root;
  the Session route main lit minimally.
- **CI gates:** types → eslint/dep-cruiser (Dock chrome props-only; the hook returns the VM; no fifth layer)
  → Storybook visual-regression (the Dock states: AgentRun live/idle/awaiting, OrchestratorSurface, Reach,
  collapsed; the degraded-shell per `ConnectionStatus`; the toast) → RTL+axe (error boundaries recover; the
  degraded render map; the Rejected toast) → **the R10 scripted browser lane** (the 8-step chained flow vs
  `fake-agent`) → `pnpm e2e` (the walking-skeleton stays green, or is retired in favor of the R10 lane).
- **Graceful escalation handling (not blocking 4b):** **BF-3** (no War-Log cold-seed query) → the
  OrchestratorSurface dock renders an honest "no recent activity yet" empty + folds Fleet deltas forward;
  **BF-4** (capture-pane plain text) → the transcript renders text faithfully, SGR color pends the Phase-5
  raw-PTY fix. Both close in the Phase-5 backend predecessor sweep.
- **New backend escalations (R10 apply-time).** **BF-5** (a boot `HealthPolicy` override so the live R10 lane
  can drive stall→respawn) + **BF-6** (a routing-Inbox condition for a fleet run, downstream of BF-2) appended
  to `backend-follow-ups.md`, homed to the Phase-5 backend predecessor sweep. Their frontend folds are proven
  in the 4b RTL lane meanwhile; no 4b backend change.
- **Completes Phase 4.** **NEXT:** the **Phase-5 backend predecessor sweep** (BF-1/2/3/4/5/6) → then the
  Phase-5 operator screens (Hub/Inbox/Project/Goal/Session/Settings + the ⌘K palette content + the bento⇄graph
  toggle + the bead picker), each built responsively against both LayoutShells.
- **Out of scope:** optimistic reconcile (cut — ADR-019; the Rejected-toast surfaces, nothing rolls back); the
  Phase-5 screens; native mobile gestures/haptics (Phase 7).
