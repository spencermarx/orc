# Close the Phase-5 backend predecessors (BF-1…6)

## Why

Six backend gaps were **escalated rather than faked** during the Phase-4 frontend work and recorded in
the durable ledger `v2-specs/_planning/backend-follow-ups.md` (BF-1…6). Each names a Phase-5 operator
surface it blocks. Per the established predecessor pattern — `add-ui-read-projections` preceded the
Phase-4 read surfaces, `close-homeless-backend-gaps` swept the homeless gaps — this change closes the
batch in **one cohesive backend change** *before* the Phase-5 Session / New-goal / Hub-Project surfaces
are built. Nothing here may float: every item below names the surface it unblocks.

The change was grounded against the deployed daemon and vetted by the architecture board (lead architect,
lead backend engineer, lead AI engineer, Fowler). Grounding **corrected two ledger premises** — recorded
in `design.md` — which sharpened (and in one case shrank) the work:

- **BF-2** is narrower than logged: the co-planning edge (`launch_roster`) already auto-detects the plan
  mode and threads a seed into each board member's kickoff — but the "seed" is the goal's **display name**
  (`goal_name`), overloaded. The real gap is a *dedicated* `planning_seed` field distinct from the name.
  The "co-plan toggle" the ledger names is **already** expressed by the deployed `InvolveOverrides.plan`
  (`Always` = "shape the plan with me"); no new toggle is added.
- **BF-6** is largely a **phantom**: the deployed store-seam mapping (`AgentAwaitingInput{Question|Unknown}`
  → emit-once `QUESTION` on the entity the run inhabits, auto-clearing on resume) has **no entity-kind
  guard** and `run_entity` resolves a bare fleet run to `EntityRef::Project(proj-system)`. So a bare fleet
  run's *question* await **already** raises + clears an Inbox condition. The 4b R10 lane only saw "no
  condition" because it drove a **Permission** await (which correctly emits none, Menu being BF-1-blocked).
  BF-6's real deliverable is therefore **test-enablement + a locking test + a spec clarification**, not a
  new routing arm.

## What Changes

Five behavioral closures + one configuration knob, sequenced **B → A → E** (the answer-loop spine) **→
C, D** (the operator read surfaces) **→ BF-5** (health config, rides along):

- **BF-1 — menu options on the await (A).** Introduce `AwaitingDetail { Permission | Question |
  Menu{options: Vec<MenuOption{index,label}>} | Unknown }` carried by the `AgentAwaitingInput` event (and
  the `LivenessFact`/`AgentObservation` that feed it); `AwaitingKind` stays the narrow `Copy` discriminant
  (classification, `is_answerable`). Options are **unrepresentable** off `Menu`. The adapter extracts them
  from the **recorded cassette grammar** (classicist); extraction-failure degrades to `Unknown` → human,
  never a fabricated option or a free-text box. **Unblocks the Phase-5 Session `Menu` await.**
- **BF-2 — the planning seed (B).** Add `planning_seed: Option<String>` to `CreateGoal`/`GoalCreated`,
  persist it (`goal.planning_seed`), and have `launch_roster` read **it** instead of the goal name (direct
  cutover of the `goal_name`-as-seed overload). Mode stays edge-derived (`detect_plan_mode`) on the real
  seed. No new co-plan toggle (`InvolveOverrides.plan` is it). **Unblocks the Phase-5 New-goal surface and
  fixes the already-shipped co-planning board's seed fidelity.**
- **BF-6 — the bare-fleet unanswered question (E).** Make explicit + lock that the liveness→`QUESTION`
  mapping covers a **project-inhabiting (bare fleet) run** (the headline invariant holds for *every* run,
  orchestrated or not), and enable the `fake-agent` question-await scenario the R10 lane needs. No
  fold/seam logic change. **Unblocks the live R10 Inbox-appear/auto-clear leg against a bare fleet run.**
- **BF-3 — the War-Log cold seed (C).** Add `QueryKind::RecentActivity{project, limit}` →
  `QueryResultKind::RecentActivity{items: Vec<ActivityRow>}`, a **bounded Fleet-topic tail** of the
  `activity_log` returned **Delta-shaped** (carrying the per-`(project, Fleet)` `seq`) so the gateway folds
  it through the **same War-Log reducer** as live deltas and dedups against the live subscription.
  **Unblocks the Phase-5 Hub/Project `OrchestratorSurface` dock** (the gateway-issue wiring rides with that
  surface, per the predecessor pattern).
- **BF-4 — the raw terminal stream (D).** Stream the agent's **raw PTY bytes** by incrementally tailing
  the durable `pipe-pane <run>.log` (byte-offset + partial-UTF-8 carry buffer) onto `Topic::AgentStream`;
  **keep `capture-pane` as the classification source** (two readers, two purposes); **delete** the
  `capture-pane → AgentOutput` snapshot broadcast (direct cutover). The meaning-change (clean text → raw
  SGR bytes) is made **type-honest**: `AgentOutput.chunk: String` → `AgentOutput.bytes: TerminalBytes`
  (branded, valid-UTF-8-by-construction). **Unblocks faithful colored terminal rendering** (the bead-card
  mini-terminal tones + the Phase-5 Session scrollback).
- **BF-5 — boot-time health override.** Resolve the engine `HealthPolicy` at boot from `ORC_HEALTH_STALL_MS`
  / `ORC_HEALTH_RESTART_MS` / `ORC_HEALTH_MAX_RESPAWNS` (wired through `ServeConfig` the way `ORC_PORT`/
  `ORC_TOKEN` already wire it); **production defaults unchanged** (15 min / 30 min / 3). **Unblocks the live
  wall-clock stall→respawn leg of the R10 lane** (and any future browser e2e of health transitions).

The `fake-agent` gains a **menu-with-options** prompt (BF-1), **SGR-color emission** recorded into the raw
log (BF-4), and the **bare-fleet question-await** path is exercised (BF-6) — all recorded from the binary
per the classicist doctrine, never hand-authored.

### Frontend cutover-maintenance lands here; new rendering is homed

The wire-field renames (A: `AgentAwaitingInput.kind → detail`; D: `AgentOutput.chunk → bytes`) are direct
cutovers, so the **existing** TypeScript consumers (`gateway/fold.ts`, `gateway/war-log.ts`,
`domain/war-log-row.ts`, `hooks/use-agent-stream.ts`, `hooks/ansi/parser.ts` + their fixtures) are
re-pointed to the renamed fields **in this change** — a renamed field cannot coexist with a deferred
consumer in the same typechecked build. That is cutover-maintenance (preserve behavior), not new feature
work.

### Out of scope (homed, not floated)

- **The genuinely-new frontend consumption** of each backend addition lands with the Phase-5 surface that
  consumes it (the predecessor pattern): the gateway issuing `RecentActivity` on subscribe + folding it
  (BF-3 → the Hub/Project dock), the `Composer` **rendering** real `Menu` options from `detail` (BF-1 → the
  Session surface), and the 3b stream parser's **real-corpus coverage hardening** (alt-screen repaint model,
  unhandled-OSC drop) for the now-honest SGR bytes (BF-4 → the Session scrollback).
- **An explicit `mode_override: Option<PlanMode>`** on `CreateGoal` (YAGNI now) — homed to the Phase-5
  New-goal surface, which will know its own affordances; the auto-detect on the real seed is sufficient
  until then.

## Impact

- **Affected specs:** `domain-model`, `wire-protocol`, `agent-observation`, `command-seam`,
  `co-planning-board`, `read-projections`, `state-store`, `condition-lifecycle`, `health-policy`,
  `agent-test-harness`.
- **Affected code:** `protocol/` (the wire types + regenerated `bindings/`), `daemon/supervisor/`
  (observation: menu-option extraction, raw-log tail), `daemon/api/` (`publish_output`, the boot
  `serve`/`ServeConfig` policy wiring, `launch_roster`), `daemon/orcd/` (`DaemonConfig::from_env`),
  `daemon/store/` (the v9 migration, `recent_activity`, the seam), `harness/` (fake-agent scenarios +
  cassette grammar), and `app/` (cutover-maintenance: re-pointing the existing stream/await consumers +
  fixtures to the renamed `bytes`/`detail` fields). The BF-4 raw-log tail is a **supervisor effect** (a new
  `AgentHost::read_output_tail`), never an api-layer fs read. Direct cutover: the `goal_name`-as-seed read,
  the `capture-pane → AgentOutput` broadcast, and `AgentOutput.chunk` are **deleted**, not dual-kept.
- **Gates:** the wire drift gate (`scripts/check-wire-drift.sh` — regenerated `bindings/` committed in
  this change), `exhaustiveness.rs` (`QueryTag::ALL` gains `RecentActivity`), `wire_contract.rs`
  (round-trip + never-default for `AwaitingDetail`, `MenuOption`, `TerminalBytes`, `ActivityRow`, the new
  query/result + the `planning_seed`/`bytes` field shapes), `clippy -D warnings`, `no-v1-survivors`.
- **Migration:** one additive contiguous step `v8 → v9` (`goal.planning_seed` nullable). The `activity_log`
  already carries every column `RecentActivity` reads — no migration for BF-3.
