# Tasks — Phase 2: State engine + domain persistence

> Additive on the deployed Phase-0/1 store, domain, and pure fold. §1 lands the schema + data spine + ops;
> §2 the transactional command seam (and retires the in-memory log/idempotency — direct cutover); §3
> conditions/Inbox; §4 git topology; §5 work-tracking; §6 projections + wire. Real collaborators throughout
> (real SQLite in temp dbs, real git in temp repos); **no sleeps** (injected `Clock`); zero retries on
> L1–L3. Regenerate `ts-rs` after wire changes so the drift gate stays green.

## 1. State store: schema v2 + data spine + ops envelope
- [x] 1.1 Schema **v2** write-model tables (each scoped by a **`project_id` FK**): `workspace`; `project` (+ `autonomy`); `goal` (+ `branch`, `phase`); `bead` (+ `status`, nullable `assignee`/`run`); `bead_dependency` (edge; cycle-rejected at write time); **`bead_review`** (`round`, `domain_status`, `run_state` — the authoritative round-counter home); `condition` (kind, `on`/EntityRef, detail, `auto_resolve_on`, open/resolved state + `resolved_seq`).
- [x] 1.2 The append-only **`activity_log`**: `(project_id, topic, seq INTEGER/i64, log_seq INTEGER/i64 total-order, event, ts)` with a unique `(project_id, topic, seq)`; append-only, **retained in full** (no compaction). Terminal bytes excluded.
- [x] 1.3 Wire the **authoritative columns**: the review-round counter lives on `bead_review`; escalation reads it from the column (never recomputed from a projection).
- [x] 1.4 The **durable resume cursor**: derive the per-`(project_id, topic)` `seq` from the total order; extend the cursor table with `project_id`; it is durably persisted and **survives restart** (resume with no gap/dup).
- [x] 1.5 The **data spine**: ULID/UUIDv7 id minting; an **injected `Clock`** for the store's timestamps (the pure fold keeps `now_ms` **data**); `project_id` isolation enforced on every table **and** query.
- [x] 1.6 **Ops envelope**: a **versioned-step migration runner** (ordered steps, each in one transaction, able to alter/backfill — not only `CREATE IF NOT EXISTS`; advances `schema_migrations`); read/projection versions tracked **separately**; the boot order **migrate-write → integrity-check (fail-fast on corruption) → migrate/rebuild-read → reconcile → resume**; a WAL-safe **backup** entry point; document the `synchronous=NORMAL` power-loss window in `migrations/CHANGELOG.md`.

## 2. Command seam (the transactional path)
- [x] 2.1 **Entity-lifecycle commands + events**: `CommandKind` {`CreateProject`, `CreateGoal`, `CreateBead`, `SetGoalPhase`, `AddBeadDependency`, `AssignBead`, `SetBeadStatus`, `EmitCondition`, `ResolveCondition`} + a matching `EventKind`/activity event each; every variant gets its companion `*Tag` + `tag()` arm + `ALL` array.
- [x] 2.2 The **transactional seam**: one SQLite transaction per command — (a) durable idempotency check/write → (b) write-model mutation → (c) `activity_log` append (assign per-topic seq from the total order) → (d) live-promise projection update — commit, then **broadcast to the Hub only after commit**.
- [x] 2.3 **RETIRE the in-memory `TopicLog` + `IdempotencyRegistry`** (direct cutover): the durable `activity_log` is the source of sequence and history; subscriptions read it.
- [x] 2.4 **Durable idempotency** table `(idempotency_key PRIMARY KEY, command_outcome, applied_at)`; a re-delivered key — **including across a restart** — returns the original outcome with no second effect.
- [x] 2.5 **Run→entity binding** persisted **atomically at spawn** (decision (c) — extend the spawn path, no `BindRun`): the `Launch`/`AgentSpawned` path carries the `EntityRef` the run inhabits; a run is never unbound.

## 3. Condition lifecycle + Inbox projection
- [x] 3.1 **Emit + persist** a `Condition` with its **resolution key** (`auto_resolve_on` + `on`); routing/needs-you derive from `ConditionKind::descriptor()` — no per-condition branching.
- [x] 3.2 The **resolution key**: add the `AutoResolveTrigger`-class **resolve events** (carrying `(trigger, EntityRef)`); resolve = keyed `UPDATE … WHERE auto_resolve_on=? AND on=? AND state='open'`, **idempotent on the condition id**, in one transaction, writing a `RESOLVED` log entry. (Two open Questions on different beads → a keyed trigger resolves exactly one.)
- [x] 3.3 **Read ≠ resolved** rollup.
- [x] 3.4 The **Inbox queue projection** (auto-clears synchronously on resolve).
- [x] 3.5 **Liveness→QUESTION map**: `AwaitingInput{Question|Unknown}` → **emit-once** `QUESTION` on the run's entity (via the §2.5 binding), only on the transition **into** Awaiting with no open same-kind condition; `Permission|Menu` answered by the write path emit none; auto-resolve on transition out of Awaiting. (`BLOCKED` is emitted via `EmitCondition` by Phase-3 orchestration, not mapped here.)
- [x] 3.6 **Capacity map** (decision (d)): the deployed `EngineCommand::Capacity` effect maps mechanically to a `Capacity` (FYI/ambient) condition, analogous to §3.5.

## 4. Git topology (real git)
- [x] 4.1 **Branch topology**: goal branch off main; per-bead branches off the goal branch with per-bead worktrees.
- [x] 4.2 **Serialized fast-forward merge**: a per-goal-branch merge queue; tested with concurrent approved beads.
- [x] 4.3 **Rebase + conflict-detection primitives**; ff-merge **fails fast** (never force) on non-fast-forward/conflict.
- [x] 4.4 **Reconcilable cross-system merge**: record `merging` intent (command txn) → git op → record `merged` keyed on the resulting **commit sha**; **boot reconcile** by sha completes/rolls-forward an interrupted merge.
- [x] 4.5 **Never merge to main** unasked.

## 5. Work-tracking (SQLite, behind a trait)
- [x] 5.1 A `WorkTracking` trait with a **SQLite** impl (beads + `status` + `assignee`); Dolt/Beads dropped, no mirror.
- [x] 5.2 The dependency **DAG** with **write-time cycle rejection**.
- [x] 5.3 The **`ready`** query: `assignee IS NULL` + all deps `done` (status `Done` **and** merge recorded per §4.4).

## 6. Read projections + wire
- [x] 6.1 Projections are **pure folds over the single total order**; the store materializes them (the engine fold stays zero-I/O).
- [x] 6.2 **Rebuild == incremental** property test (in total order); **projection versioning** → rebuild on boot.
- [x] 6.3 Wire: new **`QueryKind`** variants (read-model snapshots: project/goal/bead state, the Inbox queue) + `QueryResultKind`, **giving `QueryKind`/`QueryResultKind` their FIRST `QueryTag`/`QueryResultTag` + `tag()` + `ALL` companions** (matching the `CommandTag`/`EventTag` convention); plus the new activity-event `EventKind` deltas.
- [x] 6.4 Regenerate TS via `ts-rs`; **drift + round-trip + `never`-default** gates green (both directions); snapshot-then-delta resume holds **across restart**.

## 7. Validation
- [x] 7.1 `openspec validate add-rewrite-phase-2-state-engine --strict` passes.
- [x] 7.2 `cargo fmt --check` + `clippy -D warnings` clean; all Rust + TS lanes + the wire-drift + `no-v1-survivors` gates green.
- [x] 7.3 Update `migrations/CHANGELOG.md` (schema v2 + power-loss note) and the ADRs touched (ADR-001 CQRS-lite, ADR-002 work-tracking, ADR-011 sequence/versioning) → link the now-deployed Phase-2 specs.
