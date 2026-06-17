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

### BF-1 — `AgentAwaitingInput` carries no Menu options
- **Gap.** `EventKind::AgentAwaitingInput { run, kind: AwaitingKind }` (and `AwaitingKind = Permission |
  Question | Menu | Unknown`) carries only the *kind*, not the **menu's actual options**. So a `Menu` await is
  unrenderable: the UI knows it's a menu but not the choices.
- **Why it matters.** The `Composer`'s `AwaitingChoice` arm (R3) must surface typed `AnswerPrompt` affordances.
  `Permission` → `Approve/Deny` is derivable client-side. **`Menu` options are not on the wire** — and we must
  NOT fabricate options or degrade a Menu to a free-text box (R3).
- **Needed.** Surface the menu's options (labels + indices) on the await fact (extend `AgentAwaitingInput` /
  the await projection) so `AwaitingChoice.answers` can be populated with real `Choice{index}` entries.
- **Blocks.** The Phase-5 **Session** surface rendering a live `Menu` await. (Permission awaits render now.)
- **Discovered by.** `add-frontend-view-primitives` (3a). **Status: OPEN.**

### BF-2 — `CreateGoal` carries no planning-seed, mode, or co-plan toggle
- **Gap.** `EntityCommand::CreateGoal { project, name, branch, phase, involve }` has **no field for the user's
  planning seed** (the "direction" or pasted full plan that drives `PlanMode::{Draft|Extend|Critique}`) and
  **no co-plan toggle**. `PlanMode` lives only on the board-internal `Plan` value. Archived 3b `tasks.md` §2.2
  states it outright: *"the edge delivers a generic deliberation kickoff. Remaining: auto-detect the mode from
  the goal input + deliver the direction/pasted-plan seed (vs the generic kickoff)."*
- **Why it matters.** As deployed, the co-planning board deliberates from a **generic kickoff** — the user's
  actual goal direction / pasted plan never reaches the daemon, so Draft/Extend/Critique cannot be
  input-driven. This is an **acknowledged-incomplete backend feature**, not merely a UI data-need: the
  co-planning board does not yet do what `co-planning-board` intends (seed-driven deliberation).
- **Needed.** A `planning_seed` (text) + `PlanMode` (or auto-detect input) + co-plan toggle on `CreateGoal`
  (or a companion command), threaded to the board kickoff so the seed/mode drive deliberation.
- **Blocks.** The Phase-5 **New-goal** surface (§14: "bring a plan or a direction" + "shape the plan with me"
  toggle) AND the correct behavior of the already-shipped co-planning board.
- **Discovered by.** the Phase-4 gap-coverage sweep (2026-06-16); rooted in archived 3b §2.2 "Remaining".
  **Status: OPEN.**

### BF-3 — no War-Log / RecentActivity cold-seed query
- **Gap.** `QueryKind` has no activity-history query. The War-Log is **delta-only** — it accrues solely from
  `Topic::Fleet` deltas arriving *after* subscribe (the gateway folds them into `warLog`). There is no cold
  seed for it (unlike Inbox/Goals/Beads/Cost/Plan/Roster/GoalHistory/ConditionHistory, which all have a
  cold query).
- **Why it matters.** On a cold load (or fresh `Gateway`), the **Hub/Project `OrchestratorSurface` dock**
  shows an **empty War-Log until new activity occurs** — no backfill of recent history.
- **Needed.** A `RecentActivity{project, limit}` cold-seed query the gateway issues on subscribe to seed
  `warLog.entries` (preferred) — OR an explicit decision to accept "live-only, no history" for the dock.
- **Blocks.** The Phase-5 **Hub/Project (OrchestratorSurface) dock** (NOT change 3b — the Dock is Phase-5).
- **Discovered by.** the change-3b board (2026-06-16). **Status: OPEN.**

### BF-4 — AgentStream delivers `capture-pane` plain-text screen snapshots, not the raw ANSI byte stream the parser assumes
- **Gap.** `publish_output` broadcasts the result of `tmux capture-pane -p -J` (daemon `orcd/src/lib.rs`)
  as each `AgentOutput.chunk` — i.e. the **already-rendered visible screen as plain text**: full terminal
  height (content rows + blank padding), **SGR/escape sequences stripped** (no `-e`), and **re-sent each
  capture** (a snapshot history, not an incremental delta of new bytes).
- **Why it matters.** The `frontend-stream-parser` spec (3b) assumes `chunks` are a **raw ANSI byte
  stream** and builds a hand-rolled SGR/CSI/alt-screen parser on it (SGR→`Treatment` tones, alt-screen
  `?1049h/l`, incremental tail-fold). Against the deployed capture-pane delivery: **no SGR tones ever
  arrive** (stripped), the alt-screen/cursor escapes are absent (already applied by tmux), and the
  "incremental tail" appends *whole-screen snapshots* rather than new bytes. The parser still renders the
  visible text correctly (the lead-glyph lexer + trailing-blank trim handle the snapshot shape, and the
  golden tests prove the full ANSI contract for when raw bytes *are* streamed), but the **tone/intensity
  fidelity the spec intends is unreachable** until the wire carries raw bytes.
- **Needed.** Stream the agent's **raw PTY bytes** for the terminal view — either tail the existing durable
  `pipe-pane` raw log (`<run>.log`, already opened at pane birth) onto `Topic::AgentStream`, or
  `capture-pane -e -p` deltas — so the frontend parser receives the SGR/alt-screen stream it is built for.
  (Preferred: the `pipe-pane` raw tail — it is the byte-honest source and already persisted.)
- **Blocks.** Faithful **colored** live terminal rendering (the bead-card mini-terminal's SGR tones + the
  Phase-5 **Session** scrollback). The *text* renders today; only the SGR/escape fidelity is blocked.
- **Discovered by.** `add-frontend-hooks-and-stream` (3b) — the R10 scripted browser lane surfaced the
  capture-pane delivery. **Status: OPEN.**

### BF-5 — no boot-time `HealthPolicy` override (stall/restart timers hardcoded 15/30 min)
- **Gap.** `orcd` boots the engine with `FleetState::reconciled(runs)` → the `HealthPolicy` **`Default`**
  (`daemon/engine/src/fold.rs`: `stall_ms = 15·60_000`, `restart_ms = 30·60_000`, `max_respawns = 3`);
  `daemon/api/src/server.rs` `serve()` passes no policy and the policy is **read-only** at runtime
  ("editing the policy is a Phase-5 Settings + config-write concern; this only reads"). No env var
  (alongside the existing `ORC_PORT`/`ORC_TOKEN`/… in `orcd/src/lib.rs`) overrides the timers at boot.
- **Why it matters.** A **wall-clock** browser e2e (the R10 lane) cannot deterministically induce
  **Stalled → auto-respawn**: a hung fake-agent only stalls after 15 real minutes. The frontend fold +
  render of the stall→respawn chain (the `Composer` `Stalled` arm via `composerStateFor`, the quiet
  respawn seam) IS proven deterministically in the vitest/RTL lane (`dock.test.tsx` injects
  `AgentRunStateChanged{Stalled}` → `AgentRespawned` Fleet deltas) — but the **live wall-clock** leg of
  R10 is blocked.
- **Needed.** A boot-time override (e.g. `ORC_HEALTH_STALL_MS` / `ORC_HEALTH_RESTART_MS` / `ORC_HEALTH_MAX_RESPAWNS`
  wiring the existing `HealthPolicy` fields the way `ORC_PORT` etc. already wire `ServeConfig`), so the
  e2e daemon can run a fast policy and the live R10 lane can drive stall→respawn end-to-end.
- **Blocks.** The **live wall-clock** stall→respawn leg of the R10 lane (and any future browser e2e of
  health transitions). NOT the production policy (15/30 min is correct for real agents).
- **Discovered by.** `add-frontend-shell-resilience` (4b) — the R10 lane. **Status: OPEN.**

### BF-6 — a bare fleet run raises no routing-Inbox condition (Inbox conditions are orchestration-level)
- **Gap.** A fleet run launched directly (`AgentControl::Launch` inhabiting `proj-system`, no goal/bead)
  that hits an `AgentAwaitingInput{Question|Permission}` does **not** emit a routing-`Inbox`
  `ConditionEmitted`. The conditions that reach the Inbox (`Escalation`/`BudgetAlert`/`Capacity`/
  `GoalComplete`, `daemon/api/src/server.rs`) are emitted by **orchestration** over a goal/bead — and
  goal/bead creation from the UI is itself **BF-2-blocked** (`CreateGoal` carries no planning-seed).
- **Why it matters.** The R10 lane cannot drive an **Inbox condition appear + auto-clear** against a bare
  fleet run in a wall-clock browser window. The frontend fold + render of that chain (the dock
  OrchestratorSurface "Needs you" increment via `useInbox`, decrement on resolve) IS proven in the
  vitest/RTL lane (`dock.test.tsx` injects the `Inbox` `QueryResult` appear/clear) — but the **live**
  leg of R10 is blocked, downstream of BF-2.
- **Needed.** Either the BF-2 planning-seed (so the e2e can create a goal+bead and drive an orchestrated
  Question/PlanReview condition), or a minimal seam to elicit a routing-Inbox condition for a fleet run.
- **Blocks.** The **live** Inbox-appear/auto-clear leg of the R10 lane. (Depends on BF-2.)
- **Discovered by.** `add-frontend-shell-resilience` (4b) — the R10 lane. **Status: OPEN.**

> **Homing.** BF-1 + BF-2 + BF-3 + BF-4 + BF-5 + BF-6 are Phase-5 prerequisites. Scaffold a small **Phase-5
> backend predecessor** change (sibling to `add-ui-read-projections`) that closes this batch **before** the
> Phase-5 Session / New-goal surfaces are built. BF-5 + BF-6 additionally unblock the **live wall-clock**
> stall→respawn + Inbox legs of the R10 lane (proven in the 4b RTL lane meanwhile). Any further escalations
> discovered while scaffolding 3b/3c/4 append here.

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
