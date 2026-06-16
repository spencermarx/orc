# Change: Add the frontend hooks bridge + the ANSI stream parser (Phase-4 change 3b)

## Why

Changes 1 (tokens), 2 (Domain+gateway), 3a (props-only View primitives) are done. 3b is the **React binding
layer** that wires the props-only primitives to live daemon data: the **hooks bridge** over the change-2
gateway observable, the **ANSI/alt-screen parser** that feeds 3a's `TerminalStream`, and the first
live-data **bead-card molecule**. It builds on the gateway being *already* a framework-agnostic observable
(`subscribe`/`getSnapshot` + the durable fold + the ephemeral ring + reconnect-resume + ref-counted
subscriptions + seed-query issuance). The scope below is board-resolved (the TanStack/Zustand cut, the
no-fifth-layer call, the parser placement, the Dock deferral — see `design.md`).

## What Changes

Two **new capability specs** (no backend touched; the wire `protocol` consumed unchanged; no migration):

- **ADD `frontend-hooks-bridge`** — the React state-binding layer (`app/src/hooks/**`), built on
  **`useSyncExternalStore(gateway.subscribe, gateway.getSnapshot)`** + thin selector hooks that return
  **view-models** (no JSX): `useProjection<T>(selector)` (the one bridge), `useTopic(project, topic)`
  (mount-scoped, ref-counted subscribe), `useConnection()`, `useCommand()` (ULID-per-intent via
  `newIdempotencyKey()`; surfaces `CommandResult` `Applied|Duplicate|Rejected` off the snapshot — read-your-
  writes, no optimistic layer), `useAgentStream(run)` (the ring → parsed lines), and the domain-derivation
  hooks `useComposerState(run)` / `useDockSource(entity)` / `useWarLog()` / `useInbox()`. **No TanStack Query,
  no Zustand** (the gateway IS the store/cache/fan-out — TanStack adds only a forbidden fetch lifecycle and a
  duplicate projection; Zustand's only role is Phase-5 shell view-state). **3b adds zero new runtime deps.**
- **ADD `frontend-stream-parser`** — a **hand-rolled, pure-TS SGR/CSI ANSI/alt-screen parser** (a
  hooks-layer-owned pure module, NOT the byte-honest gateway, NOT the props-only view) that turns
  `AgentStreamRing.chunks` (raw strings) → the 3a **`StreamLine[]`/`StreamSegment`** shape (segments + SGR
  tone mapped to a domain `Treatment` + the semantic glyph lexer + cursor + alt-screen), **incrementally**
  (re-parse only the appended tail; bounded to the ring cap; the honest `reconnected` seam, never a
  false-complete scrollback). `useAgentStream` calls it. Plus the **bead mini-terminal card** — a **props-only
  `view/` molecule** (composes 3a `Card`/`Dot`/`StatusChip`/`TerminalStream`/`MetricCell` + the merge-state
  tag) rendered from a view-model supplied by a `useBeadCard` hook; the molecule honors ADR-018 (`<Text
  variant>`, never hand-assembled font utilities).

## Impact

- **New capability specs:** `frontend-hooks-bridge`, `frontend-stream-parser`. No deployed spec modified; no
  migration; the wire `protocol` is consumed unchanged.
- **`app/` changes:** populate `app/src/hooks/**` (the bridge + view-model hooks); add the pure ANSI parser
  module + golden ANSI fixtures; add the props-only `BeadCard` molecule to `app/src/view/**` + its `useBeadCard`
  hook. **No new dependencies** (clsx/react-aria/tailwind-merge + Storybook already present).
- **Decisions that supersede the plan prose (record as ADR; update §1.5):** TanStack Query is **cut** (the
  gateway is the store); Zustand is **cut from 3b** (Phase-5 shell concern); there is **no fifth `features/`
  layer** (hooks return view-models; props-only `view/` molecules render them; connected wiring is Phase-5).
- **CI gates:** types → eslint/dep-cruiser (the deployed `view ⊀ hooks/gateway/@tanstack` + `hooks`-only-
  @tanstack rules stay armed — now guarding against re-introduction of the cut deps) → Storybook
  visual-regression (the `BeadCard` molecule's states) → RTL+axe (the hooks over a real fake-driven `Gateway`)
  → the **golden-ANSI parser unit tests** → the **R10 scripted browser lane proving the
  `chunks → parse → TerminalStream` live path** against the `fake-agent` daemon (the transport+render leg;
  the full end-to-end Dock/composer chain is change 4).
- **Escalated backend gap (new — BF-3 in `backend-follow-ups.md`):** there is **no War-Log/RecentActivity
  cold-seed query** — the War-Log accrues only from Fleet deltas after subscribe, so a cold Hub/Project dock
  shows empty until new activity. Blocks the **Phase-5 Hub/Project (OrchestratorSurface) dock**, not 3b →
  close in the Phase-5 backend predecessor sweep (with BF-1 Menu options, BF-2 CreateGoal seed).
- **Deferred to change 4 / Phase 5:** the **Dock container** (organism — composes `Composer` + transcript /
  War-Log over the 3b hooks; carries the reach/breadcrumb ephemeral state + Zustand); **session-variant
  scrollback virtualization**; the OrchestratorSurface command affordances; the daemon-disconnected
  degraded-shell + error boundaries + optimistic-rollback (R9 UI half). The DAG → **3c**. Screens → Phase 5.
