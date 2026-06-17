# ADR-024: The Phase-5 backend predecessor sweep (BF-1…6) — option-bearing awaits, the raw pipe-pane stream, the planning seed, the War-Log cold seed, the boot health knob

- **Status:** **Accepted**
- **Source of truth:** [`domain-model`](../../openspec/specs/domain-model/spec.md), [`wire-protocol`](../../openspec/specs/wire-protocol/spec.md), [`agent-observation`](../../openspec/specs/agent-observation/spec.md), [`command-seam`](../../openspec/specs/command-seam/spec.md), [`co-planning-board`](../../openspec/specs/co-planning-board/spec.md), [`read-projections`](../../openspec/specs/read-projections/spec.md), [`state-store`](../../openspec/specs/state-store/spec.md), [`condition-lifecycle`](../../openspec/specs/condition-lifecycle/spec.md), [`health-policy`](../../openspec/specs/health-policy/spec.md), [`agent-test-harness`](../../openspec/specs/agent-test-harness/spec.md) (the `add-phase5-backend-predecessors` change, archived 2026-06-17)
- **Supplements / extends:** [ADR-006](ADR-006-liveness-facts-vs-health-policy.md) (the supervisor emits raw facts; the engine's `HealthPolicy` folds them — extended with a boot-resolved policy + the option-bearing await `detail` whose `kind()` the health logic reads), [ADR-011](ADR-011-wire-resume-monotonic-sequence.md) (the cold `RecentActivity` tail carries the per-`(project, Fleet)` `seq` so it dedups the live overlap by `(topic, seq)`), [ADR-023](ADR-023-degraded-shell-render-map-live-dock.md) (closes the BF-5/BF-6 backend predecessors that ADR-023 escalated for the R10 lane; the live wall-clock legs now ride the Phase-5 surfaces). Closes the durable `backend-follow-ups.md` BF-1…6 ledger.

## Context
Six backend gaps were **escalated rather than faked** during the Phase-4 frontend work (BF-1…6 in
`backend-follow-ups.md`), each naming a Phase-5 operator surface it blocks. Per the established predecessor
pattern (`add-ui-read-projections` preceded the Phase-4 read surfaces), this change closes the batch in one
cohesive backend change **before** the Phase-5 Session / New-goal / Hub-Project surfaces are built. A
grounding deep-read against the deployed daemon **corrected two ledger premises**: BF-2 was narrower than
logged (the co-planning edge already threaded a seed — but it overloaded the goal *name*), and BF-6 was a
**phantom** (the store-seam liveness→`QUESTION` mapping already covers a project-inhabiting run). Tempting
wrong answers the grounding ruled out: a parallel-empty `options` vector on every await; an api-layer fs read
for the raw stream; a second co-plan toggle duplicating `InvolveOverrides.plan`; a new fold/seam arm for the
bare-fleet question; `PlanMode` on the wire.

## Decision
**BF-1 — options live only on `Menu`, never fabricated.** `AwaitingDetail { Permission | Question |
Menu{options: Vec<MenuOption{index,label}>} | Unknown }` carries *what* an agent is awaiting; options on a
non-`Menu` await are **unrepresentable** (not a runtime-validated empty vector). The narrow `AwaitingKind`
stays the `Copy` classification discriminant, recovered via a **total** `detail.kind()` (drift-pinned). The
adapter extracts options from the **recorded cassette grammar** (`parse_menu_options`) or the structured
transcript; zero options **fail safe to `Unknown`** (→ human, raw pane) — never a fabricated option or a
free-text box. The health fold reads `detail.kind()` for the stall/transition decision but **forwards the
full `detail`** to the wire (collapsing it to `kind` would strand the options).

**BF-4 — the live stream is the raw `pipe-pane` byte tail, a supervisor effect.** Two readers of the pane,
two purposes: **`capture-pane` stays the classification source** (`classify_capture` needs the normalized
frame; re-deriving screen state from a CSI stream would mean embedding a terminal emulator), and the **stream
view moves to the raw `<run>.log` tail** (`AgentHost::read_output_tail`, a supervisor effect — the api owns no
fs/tmux reads). A per-run **byte offset + partial-UTF-8 carry buffer** advance only to the last valid UTF-8
boundary, so every emitted chunk is valid UTF-8 and no byte is dropped/duplicated. The meaning-change
(normalized text → raw VT bytes) is made **type-honest**: `AgentOutput.chunk: String` →
`bytes: TerminalBytes` (branded, valid-UTF-8 by construction). The `capture-pane → AgentOutput` snapshot
broadcast is **deleted** (direct cutover). The durable log was **decoupled from the optional transcripts dir**
into an always-on `logs_dir` — closing a latent gap where production never opened the log at all.

**BF-2 — a dedicated planning seed, mode derived at the edge.** `planning_seed: Option<String>` on
`CreateGoal`/`GoalCreated` (v9 `goal.planning_seed`), distinct from `name`, read by `launch_roster` (the
`goal_name`-as-seed read **deleted**). `PlanMode` is **auto-detected at the edge** (`detect_plan_mode` on the
real seed) and stays **off the wire** (carry the input, derive the mode in one place). The co-plan engagement
is the deployed `InvolveOverrides.plan` — **no new toggle** (two sources of truth for one decision).

**BF-3 — one War-Log reducer, two entry points.** A *distinct* `QueryKind::RecentActivity{project, limit}` →
`Vec<ActivityRow>` (mirroring the live `Delta` payload, `PartialEq` not `Eq`), a bounded Fleet-topic tail of
`activity_log` carrying the per-`(project, Fleet)` `seq` (not `log_seq`), oldest→newest — so the gateway folds
the cold seed through the **same** reducer as the live stream and dedups the overlap by `(topic, seq)`.
Genuinely not `read_since(0)` (unbounded genesis-replay conflates resume with backfill). No migration.

**BF-5 — the health policy resolves from the environment at boot.** `ORC_HEALTH_STALL_MS` /
`ORC_HEALTH_RESTART_MS` / `ORC_HEALTH_MAX_RESPAWNS` parsed in `DaemonConfig::from_env` (exactly as
`ORC_PORT`), threaded `ServeConfig` → `serve()` into a policy-bearing `FleetState::reconciled_with_policy`.
**Production defaults unchanged** (15 min / 30 min / 3) — only an explicit env var overrides them.

**BF-6 — the zero-unanswered invariant holds for *every* run (phantom; a coverage lock).** The
liveness→`QUESTION` mapping lives in the **store seam** (post-commit), has **no entity-kind guard**, and
`run_entity_tx` resolves a bare fleet run to `EntityRef::Project(proj-system)` — so a bare fleet run's
`Question`/`Unknown` await **already** raises + auto-clears an Inbox `QUESTION` on its project. No new fold or
seam arm: the change is a `condition-lifecycle` clarification (the inhabited entity may be a project) + a
locking test, and enabling the `fake-agent` question-await path.

## Realization
Landed in the **`add-phase5-backend-predecessors` change** (the Phase-5 backend predecessor). Direct cutover
throughout: the `goal_name`-as-seed read, the `capture-pane → AgentOutput` broadcast, `AgentOutput.chunk`, and
the `{kind}`-only await carrier are **deleted**, not dual-kept. The wire regenerated `protocol/bindings/`
(drift + round-trip + never-default green; `QueryTag::ALL`/`QueryResultTag::ALL` 12 → 13). The field renames
being direct cutovers, the existing TypeScript consumers (`gateway/fold.ts`, `domain/war-log-row.ts` +
fixtures) were re-pointed to `bytes`/`detail` in the same change so `pnpm -r build` stayed green — only the
genuinely-new *rendering* (the Composer's `Menu` options, the gateway issuing/folding `RecentActivity`, the
SGR-colored Session scrollback, the live wall-clock R10 stall→respawn + Inbox legs) is **homed to its Phase-5
surface** (the predecessor pattern). Proven by classicist tests with `fake-agent` through the real adapter
path: a menu-with-options + the unsegmentable→`Unknown` fail-safe, a bare-fleet question-await raising + the
auto-clear, a byte-exact SGR + multibyte-boundary terminal tail vs `<run>.log`, the `RecentActivity` seq
alignment, the `planning_seed`/`name` separation, and the `from_env` health knobs. The `fake-agent` gained a
menu-with-options prompt + SGR-color emission recorded into the raw log. **This unblocks Phase 5 (the operator
screens).**

> OpenSpec specs are the canonical decision record. This ADR is supplementary and links to the
> authoritative spec; it does not restate it as a competing source of truth.
