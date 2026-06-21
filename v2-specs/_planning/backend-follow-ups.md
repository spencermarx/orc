# Backend follow-ups — the durable escalation ledger

**Purpose.** A standing accumulation point for backend wire/command-surface gaps that frontend (or other)
work discovers and **escalates rather than fakes** (the "do not fake — escalate a wire addition" mandate).
Each frontend change that hits a gap records it HERE (not only in its own soon-to-archive change body + the
rolling `next-prompt.md`, which evaporate). A small backend sweep change closes a batch of these **before the
phase that needs them** — exactly as `add-ui-read-projections` was the Phase-4 backend predecessor and
`close-homeless-backend-gaps` was the homeless-gap sweep. **Nothing here may float: each item names the surface
it blocks and the phase by which it must close.**

Status legend: **OPEN** (needs a backend change) · **DECIDED** (resolved by a deliberate decision, no change
needed) · **CLOSED** (a backend change shipped it).

---

## OPEN — to sweep into a Phase-5 backend predecessor (before Phase-5 surfaces are built)

### BF-11 — cold-open Session scrollback (the durable pane-tail is not replayed on subscribe)
- **Gap.** A cold `Subscribe{AgentStream{run}}` returns an **empty replay** (`daemon/api/src/server.rs` ~line
  957: `Vec::new()`), so a client that opens a Session for an **already-running** agent sees a **blank pane**
  until the next live byte arrives. The bytes exist — the durable `pipe-pane <run>.log` (BF-4) — they are
  simply not served on open. The client can only subscribe **after** the `AgentSpawned` Fleet delta, so output
  printed at spawn is structurally never delivered to a cold subscriber.
- **Why it matters.** The Design Spec (§17.1 / line ~425) requires the card/Session body to show "3–6 lines of
  **actual scrollback**" with a live cursor on open. Cold-open shows nothing until new output streams — a real
  gap vs the design. This is the **"Phase-5 Session scrollback"** already homed under BF-4's follow-ups.
- **NOT a contradiction with the ephemeral wire.** BF-D1 declined a **mid-stream lag-recovery signal** (the
  `Resync`/reconnect path → honest "reconnected" seam); the wire spec's "ephemeral, never persisted" scopes the
  **store** (AgentStream is not event-sourced) and the **mid-stream gap** (genuinely unrecoverable → seam).
  **Cold-open is a different event**: a backfill from a durable record that exists, not a gap. The reconnect
  seam (`from > 0`) stays exactly as-is; only the cold subscribe (`from == 0`) replays.
- **Needed (board-resolved 2026-06-21 — architect · test-eng · Khorikov · Fowler).** On `from == 0` AgentStream
  subscribe, serve a **bounded** recent frame from the durable log, ordered **before** live deltas:
  - **Bounded, never the full log.** A long-running alt-screen agent's `<run>.log` is megabytes of overwritten
    spinner repaints; an unbounded `read_to_end` under the `inner` lock + one giant WS frame is a latency/HOL
    hazard. Replay a recent window sized to the client ring, **not** the whole archive.
  - **Alt-screen-safe boundary.** A naive byte-tail starts mid-escape/mid-frame (would trip the parser + the
    R10 `not 1049 / not [2K` checks). Start at a safe resync point, or prefer a **rendered-frame snapshot**
    (`capture-pane`) as a new bounded effect — this serves exactly the "current visible scrollback" the design
    asks for and is naturally bounded by the terminal dimensions. Depends on the **BF-4 parser-corpus
    hardening** (alt-screen repaint model) already homed.
  - **Fold:** the cold backfill must NOT trip the client's `reconnected` seam (that key stays for genuine
    mid-stream loss only); the backfill rides at/below the snapshot cursor on a fresh pair.
- **Behavioral test (Khorikov):** the Session-scrollback change SHALL carry its own e2e — "opening a Session
  for a running agent shows its recent output (incl. the early lines)" — asserting the **now-guaranteed**
  behavior. (The R10 **resilience** lane deliberately does NOT assert this; it proves only the live chain on
  guaranteed output — see `e2e/tests/r10-shell-resilience.spec.ts` step (3). Do not let that lane's
  determinism need pressure this design — the test must not drive the implementation.)
- **Blocks.** The Phase-5 **Session surface** change. Scheduled as its backend predecessor (alongside the
  Session-surface frontend change in the Phase-5 plan), **before** that surface wires it.
- **Discovered by.** the `add-project-surface` review (the R10 flake root-cause board, 2026-06-21). **Status: OPEN.**

### BF-7 — no config-write command (all four Settings pages are writes)
- **Gap.** Verified against `protocol/bindings/` (2026-06-17, Phase-5 decomposition board): there is **no
  config-write command** on the wire. `EntityCommand` is `CreateProject|CreateGoal|CreateBead|SetGoalPhase|
  AddBeadDependency|AssignBead|SetBeadStatus|EmitCondition|ResolveCondition|WithholdGate|ReleaseGate` only;
  `AgentCommand` has none; **`ProjectConfigView` is `read-only`** (the binding doc-comment says so verbatim:
  "editing is a Phase-5 Settings + config-write concern"). The deployed `ProjectConfig{project}` query +
  `config-resolution` re-resolve entry point READ config; nothing WRITES it.
- **Why it matters.** **All four Phase-5 Settings pages (§20-23) are writes** — default harness + per-project
  override, the involve-hook NL fields + ask/auto gate modes, the health timeouts (the BF-5 knobs are
  boot-env, not UI-editable), and the budget caps + alert threshold. Without a config-write seam the Settings
  surface has no wire path to persist anything. This was logged as the **SOFT "config-write seam"** item; the
  board promoted it to a concrete OPEN predecessor.
- **Needed.** Typed config-write entity commands (e.g. `SetHarnessConfig`/`SetInvolveHook`/`SetGateMode`/
  `SetHealthPolicy`/`SetBudget`, scoped root|project per §20's project→local→root resolution), routed through
  the deployed `config-resolution` re-resolve entry point + a `ProjectConfigResolved` event so the read
  projections refresh (read-after-write). Domain rejections (e.g. negative cap) surface as `Rejected`.
- **Blocks.** The Phase-5 **Settings surfaces** (`add-settings-surfaces`). Scheduled as the backend predecessor
  `add-settings-write-seam` (Phase-5 plan change (10)) — **before** the Settings frontend change (11).
- **Discovered by.** the Phase-5 decomposition board (2026-06-17), verified against the bindings. **Status: OPEN.**

### BF-8 — no workspace-rollup query for the Hub's cross-project metrics + per-project footers
- **Gap.** Verified against `protocol/bindings/` + the deployed store (2026-06-20, Phase-5 change (2) board):
  the wire has **no workspace-rollup query**. `Projects→ProjectView[]` carries no live counts; per-project
  signals are only reachable via N per-project queries (`Inbox`/`Goals`/`GoalHistory`/`Cost`) + the per-project
  `Fleet` topic. There is no daemon-owned cross-project summary; `DaemonStatus→{version,agents}` is a single
  global scalar.
- **Why it matters.** The Hub §11 (4 metric cells: Needs-you, Stalled, Shipped-this-week, Spend) + the
  per-project bento footers ("3 active · 2 need you · 0 stalled · $12 · 24h") are cross-project aggregates.
  **§28 forbids the client deriving "Stalled":** the Hub's Stalled is the orchestrator-owned **project-level**
  signal ("naming the offender · 2h no progress"), NOT a UI sum of per-run `RunState::Stalled` — summing run
  states in the client is exactly the "UI heuristic" §28 outlaws (run-health Stalled ≠ the orchestrator
  project-stall). Shipped-this-week ("+2 vs last"), Spend ("today · ~$3/h" — windowed/rate, not the lifetime
  `Cost{scope}` rollup), and the footer windows are cheap transaction-consistent SQLite rollups the daemon
  should own (one scoped read) vs an N-subscription client fan-out that re-derives orchestration state and
  double-counts across the cold/live seam (the deployed read-projections invariant: every UI datum has a
  single cold-query source + a live-delta source).
- **Needed.** `QueryKind::WorkspaceRollup{workspace: WorkspaceId}` →
  `QueryResultKind::WorkspaceRollup{totals: WorkspaceTotals, projects: Vec<ProjectRollupRow>}` (derive
  `PartialEq` not `Eq` — carries `CostFigure`). `ProjectRollupRow{project, active, needs_you, stalled,
  stalled_detail: Option<String>, spend: CostFigure, window_ms}`; `WorkspaceTotals{needs_you, stalled,
  shipped_7d, shipped_prev_7d, spend_today: CostFigure}`. Projected from the deployed store: `goal` (active),
  open `condition` rows where `kind.needs_you()` (needs-you), the **engine-folded `RunState::Stalled` grouped
  by `run_binding.project_id`** as the §28 orchestrator-owned count (daemon owns it; client never recomputes),
  the existing cost joins incl. `workspace_spend_usd` (spend), windowed `goal_outcome` (shipped 7d/prev-7d).
  **Cold request-response only — no Delta/Topic/Seq** (mirrors the deployed cross-project `Cost{Workspace}`
  query, sidestepping the no-workspace-Seq caveat); live freshness = the client refetching on the existing
  per-project `Fleet` deltas it already holds. **No `WorkspaceRollupUpdated` event** (would force a synthetic
  workspace Seq space). YAGNI (not added): a debounced `WorkspaceRollupStale` ping on the `proj-system` Fleet
  topic — a later optimization, not a predecessor.
- **Blocks.** The Phase-5 **Hub surface** (§11) — `add-hub-surface`. **Does NOT block the Project §13 surface**
  (`add-project-surface`, served by the deployed per-project queries). Schedule the backend predecessor
  `add-workspace-rollup` **before** `add-hub-surface`. Name `WorkspaceRollup` (the concept), not `HubSummary`
  (a screen) — one name only.
- **Discovered by.** the Phase-5 change (2) data-sourcing board (2026-06-20), verified against the bindings +
  `daemon/store/src/{cost,query,activity,seam}.rs` + `daemon/engine/src/fold.rs` + Design Spec §28. **Status: OPEN.**

---

## DECIDED — resolved by decision, no backend change

### BF-D1 — backend lag-signal for dropped AgentStream (considered, declined)
- The Phase-4 board (R8) considered a server→client lag signal for silently-dropped AgentStream bytes.
  **Decision:** client-side `Seq` gap-detection + an **honest "reconnected" seam** is the chosen recovery
  (AgentStream is ephemeral/non-resumable by design). `Resync` already covers the durable Fleet topic. No
  backend lag-signal is added unless a concrete need re-surfaces. **Status: DECIDED.**

---

## SOFT — homed to a phase, mechanism not yet scaffolded (low risk)

- _(Promoted 2026-06-17: the **config-write seam** is now a concrete OPEN predecessor — see **BF-7** above.)_
- **`AutoResolveTrigger` 1:1-per-kind consolidation** → a **future refactor** (a modeling smell logged in
  `add-ui-read-projections` design + ADRs; existing code is correct — this is cleanup, not a gap).
- **FF-1 — migrate the pre-SF-1 whole-map hook consumers to the slot-narrower pattern** (frontend; logged
  2026-06-21, `add-project-surface` review S2-3/S2-11). `use-bead-card`/`use-dock-source`/`use-inbox`/
  `use-dependency-graph` still read the legacy whole-map selectors (`rosterFrom`/`beadsFrom`/`inboxFrom`/
  `costFigureFor`/`beadForRun`), which flatten EVERY matching `queryResults` entry. The SF-1 precedent — read a
  single id-keyed slot via `useSlot(queryId(...))` + a `*FromSlot` narrower — is referentially stable and
  scope-correct; these four should adopt it in a separate change. `queries.ts` carries the signpost (canonical
  = slot; legacy = do-not-extend). **Existing code is correct — this is cleanup, not a gap.**
- **BF-9 — `GoalHistoryEntry` carries no `project` field** (logged 2026-06-21, `add-project-surface` review B-1).
  Unlike `BeadView.project` / `GoalView.project`, a `GoalHistoryEntry` has no `project`, so the client cannot
  re-filter a flattened set by project — the §13 `useGoalHistory` selector is forced to read **only** the
  `goal-history:{project}` query slot by id to stay project-scoped (which it now does — no bleed). Adding
  `project: ProjectId` to `GoalHistoryEntry` would restore parity with the other row views and let a future
  cross-project consumer filter safely. **Low risk, not blocking** — the per-slot read closes the correctness
  hole today; this is a consistency follow-up.
- **BF-10 — no `BatchQuery` / per-project composite for the bento fan-out** (logged 2026-06-21, review SF-7).
  The §13 bento issues 3 standing queries per goal (`Beads`/`Roster`/`Cost{Goal}`); at N goals a reconnect
  re-issues all 3N synchronously (the client re-issues correctly — proven by the gateway reconnect-storm test —
  but there is no client-side flow-control). A backend `BatchQuery` primitive, or a `BeadsRosterCost{project}`
  composite that returns all three per-goal slices in one (mirroring how `Goals{project}` serves the bento),
  would collapse the fan-out; when it lands, the per-goal `useGoalCard` issuance becomes a one-line replacement.
  **Low risk at today's N; revisit if a project's goal count grows large.**

---

## CLOSED (for the record)

The Phase-4 audit's R1 read-projection wave (cost query/event, `Plan{goal}` query, budget-alert→Inbox,
round-bearing status, War-Log/`GoalHistory`/`ConditionHistory`, `Roster`/`Dependencies`/`ProjectConfig`,
`created_at`, worktree path, `caused_by`, `Resync`) — **CLOSED by `add-ui-read-projections`** (archived
2026-06-15). The homeless backend gaps (Captain provisioning, cost month-window, dead config, Investigate→Plan)
— **CLOSED by `close-homeless-backend-gaps`**.

### BF-1…6 — the Phase-5 backend predecessor sweep — **CLOSED by `add-phase5-backend-predecessors`**

All six escalations closed in one cohesive backend change before the Phase-5 operator surfaces. Two ledger
premises were **corrected by the grounding deep-read** (recorded in the change's `design.md`):

- **BF-1 — menu options on the await. CLOSED.** Introduced `AwaitingDetail { Permission | Question |
  Menu{options: Vec<MenuOption{index,label}>} | Unknown }` carried by `AgentAwaitingInput` / `LivenessFact` /
  `AgentObservation` (the narrow `AwaitingKind` stays the `Copy` discriminant, recovered via the total
  `detail.kind()`). Options are unrepresentable off `Menu`; the adapter extracts them from the **recorded
  cassette grammar** (`parse_menu_options`), failing safe to `Unknown` on zero options (never a fabricated
  option / free-text box). The fold's publish arm forwards the full `detail`.
- **BF-2 — the planning seed. CLOSED (narrower than logged).** The correction: the co-planning edge
  (`launch_roster`) **already** auto-detected the mode and threaded a seed — but it **overloaded the goal
  `name`** as the seed. Fix = a dedicated `planning_seed: Option<String>` on `CreateGoal`/`GoalCreated`
  (v9 `goal.planning_seed`), read by `launch_roster` instead of the name (the name-as-seed read **deleted**).
  The ledger's "co-plan toggle" was **already** the deployed `InvolveOverrides.plan` — **no new toggle added**.
  `PlanMode` stays edge-derived (`detect_plan_mode` on the real seed), off the wire.
- **BF-3 — the War-Log cold seed. CLOSED.** `QueryKind::RecentActivity{project, limit}` →
  `QueryResultKind::RecentActivity{items: Vec<ActivityRow>}` (`ActivityRow{topic, seq, event, caused_by}`,
  `PartialEq` not `Eq`), a bounded Fleet-topic tail of `activity_log` carrying the per-`(project, Fleet)`
  `seq`, oldest→newest, folded through the same War-Log reducer as the live stream. No migration.
- **BF-4 — the raw terminal stream. CLOSED.** Stream raw PTY bytes by tailing the durable
  `pipe-pane <run>.log` (a supervisor effect `AgentHost::read_output_tail`, byte offset + partial-UTF-8 carry
  buffer), broadcast as `AgentOutput.bytes: TerminalBytes` (the `chunk: String` + the `capture-pane→AgentOutput`
  broadcast **deleted**). Decoupled the durable log into an always-on `logs_dir` (production `run()` set it,
  fixing a latent gap where the log was gated on the optional transcripts dir).
- **BF-5 — boot-time health override. CLOSED.** `ORC_HEALTH_STALL_MS` / `ORC_HEALTH_RESTART_MS` /
  `ORC_HEALTH_MAX_RESPAWNS` parsed in `DaemonConfig::from_env`, threaded `ServeConfig` → `serve()` into a
  policy-bearing `FleetState::reconciled_with_policy`. **Production defaults unchanged** (15m/30m/3).
- **BF-6 — the bare-fleet unanswered question. CLOSED (phantom).** The correction: the liveness→`QUESTION`
  mapping lives in the **store seam** (not the fold), has **no entity-kind guard**, and `run_entity_tx`
  resolves a bare fleet run to `EntityRef::Project(proj-system)` — so a bare fleet run's `Question`/`Unknown`
  await **already** raised + auto-cleared an Inbox `QUESTION`. The 4b R10 lane only saw "no condition" because
  it drove a **Permission** await (correctly emits none; Menu was BF-1-blocked). Closed = **test-enable +
  locking test** (`a_bare_fleet_run_question_surfaces_on_its_project_and_clears`) + the `condition-lifecycle`
  spec clarification (the inhabited entity may be a project), no new fold/seam arm.

**Homed to the Phase-5 surface that consumes it** (the predecessor pattern — the backend predecessor opens the
seam; the consumption lands with the surface):
- **BF-3 gateway-issue** — the gateway issuing `RecentActivity` on subscribe + folding it → the Phase-5
  Hub/Project `OrchestratorSurface` dock.
- **BF-1 Composer menu render** — the `Composer` rendering real `detail.Menu.options` (it renders shape-only
  today) → the Phase-5 Session surface.
- **BF-4 parser corpus hardening** — the 3b stream parser's real-corpus coverage (alt-screen repaint model,
  unhandled-OSC drop) for the now-honest SGR bytes → the Phase-5 Session scrollback.
- **The live wall-clock R10 legs** — BF-5 stall→respawn (its own fast-policy daemon lane) + BF-6 Inbox
  appear/auto-clear → the Phase-5 Session/Inbox surfaces (the frontend fold+render is already proven in app
  `dock.test.tsx`; the R10 spec comment records the unblocking).

**YAGNI (not added):** an explicit `mode_override: Option<PlanMode>` on `CreateGoal` — homed to the Phase-5
New-goal surface, which will know whether the user "brought a plan" vs "a direction"; the auto-detect on the
real `planning_seed` is sufficient until then.
