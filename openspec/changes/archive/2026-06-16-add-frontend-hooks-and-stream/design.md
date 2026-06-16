## Context

Phase-4 change 3b: the React binding layer (hooks) + the ANSI parser + the first live-data molecule. 3a
shipped 15 props-only View primitives (incl. `Composer`, `TerminalStream` [props = `StreamLine[]`], `Text`).
The gateway (change 2) is already the framework-agnostic observable: `GatewaySnapshot {connection, runs,
streams: Record<RunId, AgentStreamRing{run, chunks: readonly string[], reconnected}>, warLog}` +
`subscribe`/`getSnapshot` + ref-counted `(project,topic)` subscribe + reconnect-resume + seed-query issuance.
`domain/` owns the derivations. A 4-member board deliberated; this records the converged decisions.

## Decisions (board-resolved)

- **F1 — TanStack Query: CUT (unanimous).** The gateway already IS the normalized cache, the subscriber
  fan-out, and the resume model. TanStack's value is the request/response fetch lifecycle (queryFn, staleness,
  refetch, mutations) — all forbidden here (the daemon pushes authoritative deltas; there is no fetch). Keeping
  it means a **second store duplicating the gateway projection** with a sync seam that can drift — the
  read-model-duplication anti-pattern (cousin of the DTO-remapper). React 19's `useSyncExternalStore(gateway.
  subscribe, gateway.getSnapshot)` is the idiomatic bridge the gateway was shaped for. **Decision:** no
  `@tanstack/*`. (The deployed dep-cruiser `no-tanstack-in-{domain,view}` rules stay armed — now guarding
  against re-introduction.) Record as an ADR; rewrite the §1.5 "TanStack passive cache" prose (direct cutover).
  *If a future phase adds genuine request/response REST (file pickers, etc.), reconsider scoped to that
  surface — nothing in Phase 4 is that.*
- **F2 — Zustand: CUT from 3b (board majority).** Its only legitimate role is ephemeral *shell* view-state
  (dock open/collapsed, Native/Reach target, Bento⇄Graph toggle, breadcrumb back-stack) — which lands with the
  **Phase-5 shell**, not 3b. 3b's molecules are driven entirely by the gateway snapshot. **3b adds zero new
  runtime deps.** When the shell needs ephemeral state, prefer the existing gateway pattern (a tiny
  `useSyncExternalStore` store) over a new lib unless it earns its place.
- **F-Dock — Phase-5 organism, NOT 3b.** R13 names the Dock an organism; its hard deps (R9 command-rejection/
  optimistic/degraded-shell, the reach/breadcrumb ephemeral state, R10 end-to-end) are change-4/Phase-5. 3b
  ships the **hooks the Dock will consume** (`useDockSource`/`useComposerState`/`useAgentStream`/`useWarLog`/
  `useInbox`/`useCommand`/`useConnection`); the Dock *container* is change 4. (Read §1.5's "Dock wiring in 3b"
  as "the hooks are consumable," proven by a thin `Composer`-wiring spike for the scripted lane.)
- **F3 — NO fifth `features/` layer (the key structural call).** The bead-card and future composites call
  hooks AND render — but a 5th layer is the over-engineering trap (it re-authors the boundaries and the first
  composite sets the precedent). Resolve within the deployed 4 layers + the deployed `hooks/` boundary ("hooks
  return view-models to the view layer; no JSX in hooks"): the **bead-card is a props-only `view/` molecule**
  (`<BeadCard {...vm}/>`, Storybook-proven on fixture view-models), and a **`useBeadCard(runId): BeadCardVM`
  hook** (hooks/, returns the fully-resolved view-model incl. the parsed stream lines, no JSX) supplies it.
  The **connected composition** (`useBeadCard` + `<BeadCard/>`) is a **Phase-5 screen / composition-root
  concern** — for 3b's scripted lane, a thin test-harness composition root (like the walking-skeleton
  `App.tsx`) wires one bead-card live. `view/` stays strictly props-only (the Storybook guarantee); hooks
  return view-models (no JSX); no new layer, no new dep-cruiser rules.
- **F4 — ANSI parser: hand-rolled, pure-TS, hooks-layer-owned module.** Not xterm.js (a ~250KB full emulator
  that owns its own DOM — wrong, we render through the props-only `TerminalStream`), not ansi-to-html (emits
  HTML → `dangerouslySetInnerHTML`/XSS + bypasses the token vocabulary). We need *data*, not DOM/HTML:
  `string[] → StreamLine[]`. It is **presentation-derivation** (bytes → renderable segments + `Treatment`
  tones), so it lives as a **pure module the hooks layer owns** (called by `useAgentStream`) — NOT the
  byte-honest gateway (the gateway must not interpret presentation; `chunks` stays raw), NOT orchestration-
  `domain/`, NOT the props-only view. It maps SGR → `Treatment`/`ColorRole` (imports domain *types*) and emits
  the **frozen 3a `StreamLine`/`StreamSegment` shape** (NOT a "TerminalLine" — that type does not exist in 3a).
  Scope (YAGNI): only the SGR color/intensity, the semantic glyph lexer (`$ › ✓ ! ⚠ ✕`), cursor show/hide, and
  **alt-screen** (`CSI ?1049h/l`) Orc's harnesses emit; unknown CSI consumed-and-dropped (never leak escape
  bytes). **Incremental:** a per-run carried parser state (open SGR, partial trailing line, alt-screen depth,
  monotonic line-seq for stable non-index ids); `useAgentStream` parses only `chunks.slice(parsedCount)` — O(new
  bytes), never O(ring). **Perf (R14, inherited):** bead variant = last 3–6 lines (no virtualization); session
  virtualization is **deferred to Phase-5** (the Session surface is Phase-5).
- **Hooks API.** `useProjection<T>(select) = useSyncExternalStore(gateway.subscribe, () => select(gateway.
  getSnapshot()))` with **stable selector identity** (memoized per-slice so an unrelated delta doesn't thrash
  renders — the one real hook-layer hazard, a t-spec acceptance item). `useTopic(project, topic)` wires
  `gateway.subscribeTopic` to mount/unmount (the ref-count is gateway-owned; Strict-Mode double-mount safe).
  `useCommand()` mints `newIdempotencyKey()` per intent (reuse on retry), calls `gateway.sendCommand`, and a
  `useProjection(s => s.commandResults[key])` selector surfaces `Rejected{reason}` → inline error (no
  optimistic mutation in 3b — read-your-writes via the synchronous outcome; the deltas update the snapshot
  anyway). The domain hooks delegate to the pure `composerStateFor`/`dockSourceFor` derivations.
- **Projection reads go through the gateway seed→fold→snapshot-selector path** (the gateway already issues the
  seed `Query` and folds `QueryResult` into the snapshot) — there is **no separate fetch/query hook idiom**.
  A selector hook over `queryResults[id]` narrows `QueryResultKind` exhaustively (`never` default). State this
  so the cut TanStack isn't re-introduced by habit.

## New escalation

- **BF-4 (in `backend-follow-ups.md`, discovered during the R10 lane) — AgentStream delivers
  `capture-pane -p -J` plain-text screen snapshots, not the raw ANSI byte stream the parser spec assumes.**
  The chunks are the already-rendered visible screen (full height incl. blank padding, **SGR stripped**,
  re-sent each capture), so the parser's SGR→`Treatment` / alt-screen fidelity is unreachable until the
  wire streams raw PTY bytes (tail the durable `pipe-pane` log — preferred — or `capture-pane -e`). The
  parser still renders the visible *text* correctly (the lead-glyph lexer + a trailing-blank-row trim
  handle the snapshot shape; the golden tests prove the full ANSI contract for when raw bytes are
  streamed), and the R10 lane proves the live text path + the honest gap seam (forced by a dropped delta —
  a *reconnect* resumes cleanly via the daemon's head `Snapshot`, so the seam is reached the production way:
  a transport gap). Close in the Phase-5 backend predecessor sweep. **Blocks only colored fidelity, not 3b.**

- **BF-3 (in `backend-follow-ups.md`) — no War-Log/RecentActivity cold-seed query.** `QueryKind` has no
  activity-history query; the War-Log is delta-only (accrues from Fleet deltas after subscribe). A cold
  Hub/Project (OrchestratorSurface) dock therefore shows an empty War-Log until new activity. Every other
  read-surface has a cold query; this one doesn't. **Blocks the Phase-5 Hub/Project dock** (not 3b — the Dock
  is Phase-5). Decide: add a `RecentActivity{project, limit}` cold-seed query (preferred) vs document
  live-only. Close in the Phase-5 backend predecessor sweep.

## Tests

- **Parser:** table-driven pure unit tests over **golden ANSI fixtures** (`string[] → StreamLine[]`): SGR
  color/bold/dim, a CSI split across two chunks (the tail-incremental path), `\r` overwrite, alt-screen
  enter/exit, unknown-CSI drop, glyph-lead classification, the `reconnected` reset. Zero React/I/O.
- **Hooks:** RTL + jsdom over a **real `Gateway` driven by a fake transport** (reuse the change-2 fold test's
  synthetic-frame approach — drive the real gateway through `subscribe`/`getSnapshot`, don't mock its
  internals): assert tail-only re-parse, ref-count balance across double-mount, `useCommand` surfaces
  `Rejected`, selector stability (no render storm).
- **Molecule:** `BeadCard` Storybook stories on fixture view-models → visual-regression (working/idle/awaiting,
  attention tone, reconnected seam, each `beadMergeState`, cost footer Known/Estimated/Unavailable).
- **R10 scripted browser lane (the 3b transport+render leg):** real localhost build + real daemon +
  `fake-agent` emitting real ANSI (alt-screen, ticking counter, BEL) → a thin harness renders one live
  bead-card; assert the mini-terminal shows parsed lines, the cursor blinks, and a forced reconnect shows the
  honest seam. (The full end-to-end Dock/composer chain is change 4.)

## Deferred (homed)

Change 4 / Phase 5: the Dock container + the reach/breadcrumb ephemeral state + Zustand + session-scrollback
virtualization + the OrchestratorSurface command affordances + the R9 UI half. 3c: the DAG. Phase 5: the
screens + (BF-3) the War-Log cold-seed query. ADR-018 (`<Text variant>`) honored by the bead-card.
