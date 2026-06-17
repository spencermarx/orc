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

_None. BF-1…6 were closed by `add-phase5-backend-predecessors` — see **CLOSED** below._

---

## DECIDED — resolved by decision, no backend change

### BF-D1 — backend lag-signal for dropped AgentStream (considered, declined)
- The Phase-4 board (R8) considered a server→client lag signal for silently-dropped AgentStream bytes.
  **Decision:** client-side `Seq` gap-detection + an **honest "reconnected" seam** is the chosen recovery
  (AgentStream is ephemeral/non-resumable by design). `Resync` already covers the durable Fleet topic. No
  backend lag-signal is added unless a concrete need re-surfaces. **Status: DECIDED.**

---

## SOFT — homed to a phase, mechanism not yet scaffolded (low risk)

- **Config-write seam** (editing budget caps / config from the UI) → **Phase-5 Settings surface + a
  config-write seam**. The deployed `config-resolution` re-resolve entry point already backs it; only the
  write mechanism + UI are deferred. (`add-ui-read-projections` reads config; it never claimed to write it.)
- **`AutoResolveTrigger` 1:1-per-kind consolidation** → a **future refactor** (a modeling smell logged in
  `add-ui-read-projections` design + ADRs; existing code is correct — this is cleanup, not a gap).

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
