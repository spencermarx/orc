# Design — Phase-5 backend predecessor sweep (BF-1…6)

This change closes six escalated backend gaps before the Phase-5 operator screens. It was grounded
against the deployed daemon and resolved by the architecture board (lead architect, lead backend
engineer, lead AI engineer, Fowler). This document records the grounding corrections, the board's
per-fork rulings, and the risks the spec/tests must cover.

## Grounding corrections (what the deep read changed)

Two ledger premises were stated against an incomplete trace; the deep grounding corrected them:

1. **BF-2 — the seed already flows; it is the goal *name* that is overloaded.** `launch_roster`
   (`daemon/api/src/server.rs:1905`) already reads a seed, runs `detect_plan_mode(&seed)`, and threads
   Draft/Extend/Critique framing + the scout investigation into each member's kickoff. But
   `let seed = inner.engine.orch.goal_name(goal)` overloads the goal's **display label** as the planning
   input — so a one-line name can never be a `Critique` of a pasted plan, and a pasted plan would pollute
   the name. The fix is a **dedicated `planning_seed`**, not a board-kickoff rewrite. Separately, the
   ledger's "co-plan toggle" is **already** the deployed `InvolveOverrides.plan`
   (`Always` = shape-with-me / `Never` = just-plan-it / `Conditional`) — adding a second toggle would be
   two sources of truth for one decision. **Cut it.**

2. **BF-6 — the mechanism already exists in the store seam.** The liveness→`QUESTION` mapping is **not**
   in the engine fold (the fold's `AwaitingInput` arm only publishes the event); it is the **store-seam
   post-commit mapping** (`daemon/store/src/seam.rs:606`): `AgentAwaitingInput{Question|Unknown}` →
   emit-once `QUESTION` on `run_entity_tx(run)`, auto-clearing on the resume run-state change. That
   mapping has **no entity-kind guard**, `entity_from_parts` resolves `'Project'`, and `apply_spawn` binds
   *any* inhabited entity — so a bare fleet run inhabiting `proj-system` **already** raises + clears an
   Inbox `QUESTION` for a `Question`/`Unknown` await. `ConditionKind::Question` is `(needs_you, Inbox)`.
   The 4b R10 lane only observed "no condition" because it drove a **Permission** await (correctly emits
   none; `Menu` was BF-1-blocked). So BF-6 needs **no new fold arm and no edge translation** — only the
   `fake-agent` question-await path the lane can exercise, a locking test for the project-inhabiting case,
   and a spec clarification that the inhabited entity may be a project. The board's fold-vs-edge debate is
   moot; the mapping already lives in the architecturally-correct place (the imperative shell, post-commit).

## Fork decisions

### A — BF-1: menu options (`AwaitingDetail`)

**Decision.** Introduce `AwaitingDetail` carried by the `AgentAwaitingInput` event, the `LivenessFact`,
and the `AgentObservation`:

```rust
pub struct MenuOption { pub index: u32, pub label: String }      // index pairs with PromptAnswer::Choice

pub enum AwaitingDetail {                                        // illegal states unrepresentable
    Permission,
    Question,
    Menu { options: Vec<MenuOption> },                          // options live ONLY here
    Unknown,
}
impl AwaitingDetail { pub const fn kind(&self) -> AwaitingKind { /* total */ } }
```

`AwaitingKind` (the 4-variant `Copy` discriminant at `protocol/src/domain/liveness.rs:16`) is **untouched**
— it stays the classifier output, the `is_answerable()` carrier, and the `PaneLifecycle::Awaiting{kind}`
discriminant. The carrier types upgrade to `AwaitingDetail`; the health fold reads only `detail.kind()`
for the stall/transition decision (Fowler's constraint: no presentation data on the health *logic*; the
fact legitimately carries what the supervisor *observed* at the pane) **but forwards the whole `detail`
into the published `AgentAwaitingInput{run, detail}`** — collapsing it to `kind` at the publish site
(`daemon/engine/src/fold.rs:571`) would silently strand the options before they reach the wire. A drift
test pins `AwaitingDetail::kind()` total (one arm each) so the two never fork.

**Where options come from.** The adapter — which already signature-matches a **recorded cassette**
(`classify_capture`, `daemon/supervisor/src/adapter.rs:299`) or reads the Claude transcript hook — extracts
the option labels/indices from the recorded grammar (a recorded option pattern on the menu
`PromptCassette`, symmetric with the already-recorded *answer* grammar). This stays classicist: options
are recorded from a real CLI run, replayed deterministically. **Fail-safe (load-bearing):** if extraction
yields zero options, the adapter emits `Unknown` (→ human, with the raw pane), **never** a fabricated
option and **never** a free-text box in place of a menu — honoring "never a blind auto-answer". A
`Menu{options: []}` is therefore never constructed.

**Blast radius.** ~10 exhaustive-match sites over `AwaitingInput`/`AgentAwaitingInput` become compile
errors until updated (the type system doing its job). Direct cutover: the old `{kind}` shape is deleted.

### B — BF-2: the planning seed

**Decision.** `CreateGoal` and `GoalCreated` gain `planning_seed: Option<String>` (distinct from `name`),
persisted on `goal.planning_seed` (v9 migration). `launch_roster` reads the seed (falling back to `None`
⇒ Draft); the `goal_name`-as-seed read is **deleted**. `detect_plan_mode` stays an **edge** heuristic
(imperative shell), now running on the real seed — `PlanMode` does **not** go on the wire (carry the
*input*, derive the mode in one place; derived-data-on-the-wire is a smell). The co-plan engagement is the
existing `InvolveOverrides.plan` — **no new toggle**. An explicit `mode_override: Option<PlanMode>` is
YAGNI and **homed to the Phase-5 New-goal surface** (it will know whether the user "brought a plan" vs "a
direction").

### C — BF-3: `RecentActivity` cold seed

**Decision.** A **distinct** `QueryKind::RecentActivity{project, limit}` (a bounded *tail*, genuinely not
a special case of resume-from-cursor — `read_since(0)` is unbounded genesis-replay and conflates resume
with backfill). It returns `Vec<ActivityRow>` where `ActivityRow{topic, seq, event, caused_by}` (derive `PartialEq`, **not
`Eq`** — it carries `EventKind`, transitively `f64`, like `Delta`/`QueryResultKind`) mirrors the
live `Delta`'s payload (minus the redundant project) so the gateway folds the cold seed through the **same
War-Log reducer** as live deltas — distinct *query*, **one** projection (Fowler's DRY constraint). The
read is **Fleet-topic-filtered** (the War-Log source; `AgentStream` is ephemeral and never in the log) and
carries the per-`(project, Fleet)` **`seq`** (not `log_seq`) so the gateway dedups the cold/live overlap by
`(topic, seq)`. Store read: `WHERE project_id=?1 AND topic='fleet' ORDER BY seq DESC LIMIT ?2`, then
reversed to oldest→newest for fold order. The gateway-issue-on-subscribe wiring rides with the Phase-5 dock.

### D — BF-4: the raw terminal stream

**Decision.** Two readers of the pane, two purposes: **`capture-pane` stays the classification source**
(`classify_capture` needs the normalized rendered frame, not raw bytes — re-deriving screen state from a
CSI stream would mean embedding a terminal emulator in the supervisor, i.e. "becoming the harness"); the
**stream view moves to the raw `pipe-pane <run>.log` tail** (the byte-honest SGR/alt-screen source the 3b
parser was built for, already opened at pane birth and currently tailed by nothing). The tail is a
**supervisor effect, not an api-layer fs read** (the api owns no tmux/process/fs effects): a new
`AgentHost::read_output_tail(run, from) -> (Vec<u8>, u64)` reads the durable `<run>.log` via
`DurableSignals::log_path`, and `supervise_pane` drives it with a per-run **byte offset** + **partial-UTF-8
carry buffer** (only advance to the last valid UTF-8 boundary; retain the remainder) so every emitted chunk
is valid UTF-8 and no byte is dropped — then hands the valid prefix to `publish_output` (which keeps only
its broadcast role). The `capture-pane → AgentOutput` broadcast is **deleted** (direct cutover).

**Type honesty (Fowler).** The field's meaning changes (normalized text → raw VT bytes incl. SGR) and a
meaning-change without a type-change is a dishonest wire (and a banner is forbidden). So
`AgentOutput.chunk: String` → `AgentOutput.bytes: TerminalBytes`, a **branded newtype** documented as "raw
terminal output bytes incl. SGR/CSI; render through a VT parser; UTF-8-safe by construction". The rename
forces every consumer to acknowledge the new semantics at the drift gate. `AgentStream` stays **ephemeral
/ non-resumable** (BF-D1): a late subscriber tails from now; the offset resets on pane (re)birth — the
respawn × offset interaction (does `open_durable_log` truncate or append on respawn?) is pinned by a test.

### E — BF-6: the bare-fleet unanswered question

**Decision.** No logic change (see grounding correction #2). The deployed store-seam mapping already
raises + auto-clears an Inbox `QUESTION` for a bare fleet run's `Question`/`Unknown` await on its inhabited
project. This change **makes the coverage explicit** in `condition-lifecycle` (the inhabited entity may be
a project — the zero-unanswered invariant holds for *every* run), **locks it with a test** for the
project-inhabiting case (the deployed test exercises a bead-inhabiting run), and **enables the R10 lane** by
exercising a `fake-agent` question-await on a bare fleet run. `Permission`/`Menu` correctly emit **no**
condition (answerable from the write path; surfacing every permission prompt would drown the operator).

### BF-5 — boot-time health override

**Decision.** Resolve `HealthPolicy` at boot from `ORC_HEALTH_STALL_MS` / `ORC_HEALTH_RESTART_MS` /
`ORC_HEALTH_MAX_RESPAWNS` (parsed in `DaemonConfig::from_env` exactly like `ORC_PORT`/`ORC_TOKEN`), threaded
through `ServeConfig` → `serve()` → a policy-bearing `FleetState` constructor (combining `reconciled` +
`with_policy`). **Production defaults are unchanged** (`HealthPolicy::default()` = 15 min / 30 min / 3) —
only an explicit env var overrides them, so the e2e daemon can run a fast policy and drive stall→respawn
end-to-end in wall-clock.

## Risks the spec/tests must cover

1. **A — `AwaitingDetail` non-representability + no half-migrated world.** Tests: round-trip +
   never-default for `AwaitingDetail` incl. `Menu{options}` with ≥2 options; a compile-level proof that
   `Permission`/`Question`/`Unknown` cannot carry options; `AwaitingDetail::kind()` totality; the
   adapter degrades to `Unknown` (not a fabricated option) when the recorded grammar yields none. Direct
   cutover: no orphaned `{kind}` carrier survives.
2. **D — UTF-8/SGR boundary corruption + the capture/stream split.** Tests (real tmux private socket +
   real `pipe-pane` + fake-agent emitting SGR + a multibyte glyph straddling a tick boundary): the
   reassembled stream is byte-exact against `<run>.log`, every emitted `TerminalBytes` is valid UTF-8,
   SGR now arrives (it could not via `capture-pane -p` without `-e`), `classify_capture` still fires off
   capture-pane (channel independence), and the capture-pane→`AgentOutput` path is **gone**. Pin the
   respawn × offset reset rule.
3. **E — auto-clear must not strand.** Tests (real SQLite, the deployed seam-test style): a bare fleet
   (project-inhabiting) run's `Question` await → exactly one open Inbox `QUESTION` on the project;
   resume → resolved once; re-await → one again (idempotent, `open_exists`-guarded); `Permission`/`Menu` →
   no condition.
4. **C — seq alignment.** Test (real SQLite temp DB): append N Fleet events, `RecentActivity{limit:K}`
   returns the last K oldest→newest carrying the **`seq`** the live `Delta`/`read_since` would yield (not
   `log_seq`), `caused_by` preserved, the Fleet filter applied.
5. **B — seed/name separation + the regression lock.** Test (real SQLite + fake-agent board): a goal with
   a multi-paragraph `planning_seed` keeps a clean `name` and delivers the **full seed** (not the name) to
   each board member's kickoff with the correct mode framing; an empty seed ⇒ Draft.
6. **Cross-cutting wire gates.** Every wire change regenerates `protocol/bindings/` **in this change**
   (the drift gate fails otherwise); `QueryTag::ALL`/`QueryResultTag::ALL` gain `RecentActivity` and the
   hardcoded `12` in `exhaustiveness.rs` bumps to `13` (`EventTag::ALL` stays 22 — the field reshapes add
   no tags); the **existing** `wire_contract.rs` samples for `AgentOutput` (was `chunk`) and
   `AgentAwaitingInput` (was `kind`) are updated (make the latter a `Menu{options}`), plus a round-trip +
   never-default sample for `ActivityRow` + the new query/result. And because the field renames are direct
   cutovers, the existing **frontend** consumers + fixtures are re-pointed in this change (see the proposal's
   cutover-maintenance note) so `pnpm -r build` stays green — only new *rendering* defers.

## Why one change

These six share the Phase-5 deadline and interlock on the same files: A's `AwaitingDetail` and E's
question-await both touch the await path; C and the live subscription share the War-Log reducer contract;
B, C, and D all touch the wire (one drift-gate pass). Splitting would force A's wire change to land twice
or gate E, and open partial-cutover windows. Fowler's framing — **answer-loop completeness** (A, B, E),
**operator read surfaces** (C, D), **health config** (BF-5) — is the internal structure, not a split.
