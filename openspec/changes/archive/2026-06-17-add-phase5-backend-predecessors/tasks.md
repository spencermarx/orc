# Tasks — Phase-5 backend predecessor sweep (BF-1…6)

Sequenced **B → A → E → C → D → BF-5** (the answer-loop spine first, then the read surfaces, then the
health knob). Every wire change regenerates `protocol/bindings/` **in this change** and keeps the drift /
round-trip / never-default / exhaustiveness / `clippy -D warnings` / `no-v1-survivors` gates green. Tests
use real collaborators (real tmux on a private socket, real git temp repos, real SQLite temp DBs,
`fake-agent` through the real adapter path), `wait_until` + virtual time, no sleeps, zero retries.

## B — BF-2: the planning seed

- [x] 1.1 Add `planning_seed: Option<String>` to `EntityCommand::CreateGoal` and `EventKind::GoalCreated`
  (`protocol/src/domain/command.rs`, `event.rs`); regenerate bindings.
- [x] 1.2 v8→v9 migration: add nullable `goal.planning_seed` (`daemon/store/src/migrate.rs`,
  `target_version()` → 9, `migrations/CHANGELOG.md`); advance the `SCHEMA_VERSION`-dependent tests.
- [x] 1.3 Seam: write `planning_seed` from `CreateGoal`, build it onto `GoalCreated`
  (`daemon/store/src/seam.rs`, `model.rs`); project it so the orchestration state exposes
  `planning_seed(goal)`.
- [x] 1.4 `launch_roster` (`daemon/api/src/server.rs`): read `planning_seed` as the seed; **delete** the
  `goal_name`-as-seed read; run `detect_plan_mode` on the seed (mode stays edge-derived, off the wire).
- [x] 1.5 Test (real SQLite + fake-agent board): a goal with a multi-paragraph `planning_seed` keeps a
  clean `name` and delivers the **full seed** + correct mode framing to each member's kickoff; empty seed ⇒
  Draft (the regression lock for the name-overload bug).

## A — BF-1: menu options on the await (`AwaitingDetail`)

- [x] 2.1 Add `MenuOption{index,label}` and `AwaitingDetail{Permission|Question|Menu{options}|Unknown}` with
  a total `kind()` (`protocol/src/domain/liveness.rs`); keep `AwaitingKind` as the `Copy` discriminant.
- [x] 2.2 Carry `AwaitingDetail` on `LivenessFact::AwaitingInput`, `AgentObservation::AwaitingInput`, and
  `EventKind::AgentAwaitingInput` (replace the `{kind}` shape — direct cutover); update every exhaustive
  match (~10 sites; `AwaitingKind: Copy` derefs become `.clone()` of the now-`Vec`-bearing detail —
  compiler-forced). The health-fold arm (`daemon/engine/src/fold.rs:571`) reads `detail.kind()` for the
  stall/transition decision **but forwards the full `detail`** into the published
  `EventKind::AgentAwaitingInput{run, detail}` — collapsing to `kind` here would silently defeat BF-1 (the
  options would never reach the wire). Regenerate bindings.
- [x] 2.3 Cassette: record a menu **option grammar** on the menu `PromptCassette`
  (`harness/.../cassette`); adapter extracts options in `classify_capture`
  (`daemon/supervisor/src/adapter.rs`) and the Claude transcript path; on zero options emit `Unknown`
  (never fabricate / never a free-text box).
- [x] 2.4 `fake-agent`: add a menu-with-options prompt scenario; record its option grammar.
- [x] 2.5 Tests: round-trip + never-default for `AwaitingDetail` incl. `Menu{options}` with ≥2 options;
  `AwaitingDetail::kind()` totality; a compile-level proof that non-`Menu` kinds cannot carry options;
  real-tmux + fake-agent menu → adapter yields `Menu{options}` with index↔answer-grammar alignment; an
  unsegmentable menu → `Unknown` (fail-safe).

## E — BF-6: the bare-fleet unanswered question (lock + enable)

- [x] 3.1 Confirm (and, if any guard exists, remove it) that the store-seam liveness→`QUESTION` mapping
  (`daemon/store/src/seam.rs`) fires for a run whose `run_entity` resolves to `EntityRef::Project` — no new
  fold/seam logic; this is a coverage lock, not a feature.
- [x] 3.2 Test (real SQLite, deployed seam-test style): a bare fleet run (project-inhabiting)
  `AwaitingInput{Question}` → exactly one open Inbox `QUESTION` on the project; resume → resolved once;
  re-await → one again (idempotent); `Permission`/`Menu` → no condition.
- [x] 3.3 Wire the R10 e2e leg: drive a bare fleet run's question await (the 2.4/3.x fake-agent path) →
  assert the Inbox condition appears + auto-clears in a wall-clock browser window.

## C — BF-3: the War-Log cold seed (`RecentActivity`)

- [x] 4.1 Add `ActivityRow{topic,seq,event,caused_by}` (derive `PartialEq` **not `Eq`** — it carries
  `EventKind`, transitively `f64` cost, matching `Delta`/`QueryResultKind`), `QueryKind::RecentActivity
  {project,limit}`, and `QueryResultKind::RecentActivity{items}` with companion `*Tag::ALL`
  (`protocol/src/wire/envelope.rs`); regenerate bindings; bump the hardcoded `12 → 13` in
  `exhaustiveness.rs:28-29` and add a round-trip + never-default sample in `wire_contract.rs`.
- [x] 4.2 `Db::recent_activity(project, limit)` (`daemon/store/src/query.rs`): `WHERE project_id=?1 AND
  topic='fleet' ORDER BY seq DESC LIMIT ?2`, reversed to oldest→newest, carrying the per-`(project,Fleet)`
  `seq` (not `log_seq`) + `caused_by`.
- [x] 4.3 Dispatch the query in `run_query` (`daemon/api/src/server.rs`).
- [x] 4.4 Test (real SQLite temp DB): append N Fleet events; `RecentActivity{limit:K}` returns the last K
  oldest→newest with live-aligned `seq` + preserved `caused_by`, Fleet-filtered.

## D — BF-4: the raw terminal stream (`TerminalBytes`)

- [x] 5.1 Add the branded `TerminalBytes` newtype (a fresh `String`-backed newtype — **not** via the
  `branded_id!` macro, whose `Hash/Ord/From<&str>` semantics don't fit byte payloads);
  `EventKind::AgentOutput` carries `bytes: TerminalBytes` in place of `chunk: String` (direct cutover)
  (`protocol/src/domain/event.rs`); regenerate bindings; update the existing `wire_contract.rs` AgentOutput
  sample (and make the `AgentAwaitingInput` sample a `Menu{options}`) so the contract stays representative.
- [x] 5.2 The tail is a **supervisor effect, not an api effect** (the api layer owns no tmux/fs/process
  effects): add `fn read_output_tail(&self, run: &str, from: u64) -> Result<(Vec<u8>, u64)>` to the
  `AgentHost` trait (`daemon/api/src/server.rs:97`), implement it in `TmuxAgentHost` reading the durable
  `<run>.log` via `DurableSignals::log_path` (`daemon/orcd/src/lib.rs`). In `supervise_pane`
  (`daemon/api/src/server.rs:2474`) hold a per-run byte offset + partial-UTF-8 carry buffer in `Inner`
  (alongside `output_seq`), call `read_output_tail`, advance the offset only to the last valid UTF-8
  boundary, and broadcast the valid prefix via `publish_output` (which keeps only its broadcast role).
  **Delete** the `capture-pane → AgentOutput` broadcast; keep `capture-pane` for `classify_capture`
  (independent reader, no shared buffer).
- [x] 5.3 Pin the respawn × offset rule: confirm whether `open_durable_log` truncates or appends on respawn
  (`daemon/orcd/src/lib.rs`) and reset/continue the offset to match (offset resets on pane (re)birth).
- [x] 5.4 `fake-agent`: emit SGR-color + alt-screen enter/exit into its pane.
- [x] 5.5 Test (real tmux private socket + real pipe-pane + fake-agent): SGR + a multibyte glyph straddling
  a tick boundary → concatenated `AgentOutput.bytes` is byte-exact vs `<run>.log`, every chunk valid UTF-8,
  SGR present, classification still fires off capture-pane, and the old plain-text broadcast is gone.

## BF-5 — boot-time health override

- [x] 6.1 `DaemonConfig::from_env` (`daemon/orcd/src/lib.rs`): parse `ORC_HEALTH_STALL_MS` /
  `ORC_HEALTH_RESTART_MS` / `ORC_HEALTH_MAX_RESPAWNS` (defaults = `HealthPolicy::default()` — unchanged
  15m/30m/3).
- [x] 6.2 Thread the resolved `HealthPolicy` through `ServeConfig` → `serve()` (`daemon/api/src/server.rs`)
  into a policy-bearing initial `FleetState` (combine `reconciled` + `with_policy`).
- [x] 6.3 Test: `from_env` parses the knobs; the engine boots with the override (fast policy → stall→respawn
  under wall-clock for the e2e); unset env ⇒ unchanged production default.

## F — Frontend cutover-maintenance (mandatory, THIS change)

The wire-field renames (A: `AgentAwaitingInput.kind → detail`; D: `AgentOutput.chunk → bytes`) are direct
cutovers, so the existing TypeScript consumers must be updated **here** (a renamed field cannot coexist with
a deferred consumer in the same typechecked `pnpm -r build`). This is cutover-*maintenance* (re-point to the
renamed field, preserving current behavior), **distinct** from the genuinely-new rendering deferred to
Phase-5 (the `Composer` rendering `detail.Menu.options`; the gateway issuing/folding `RecentActivity`).

- [x] 8.1 Stream: re-point `app/src/gateway/fold.ts` (`event.chunk` → `event.bytes`),
  `app/src/hooks/use-agent-stream.ts` + `app/src/hooks/ansi/parser.ts` (the feed is now honest raw VT
  bytes — the parser already expects them; no behavior change beyond the field name).
- [x] 8.2 Await: re-point `app/src/gateway/war-log.ts` + `app/src/domain/war-log-row.ts` (`event.kind` →
  `event.detail` / `event.detail` discriminant) preserving current behavior; the Composer's `Menu`-options
  *rendering* stays deferred to the Phase-5 Session surface (it currently renders shape-only).
- [x] 8.3 Update the affected component/gateway test fixtures that construct `{event:"AgentOutput", …,
  chunk}` / `{event:"AgentAwaitingInput", …, kind}` (e.g. `fold.test.ts`, `hooks.test.tsx`) to the renamed
  shapes; `tsc --noEmit` + `pnpm -r test` green.

## Close-out

- [x] 7.1 `cargo fmt --all`; `cargo clippy --workspace -- -D warnings`; `cargo test --workspace`;
  `pnpm -r build` (regenerated `protocol/bindings/` committed); the wire drift gate + round-trip +
  exhaustiveness + `no-v1-survivors` green.
- [x] 7.2 `openspec validate add-phase5-backend-predecessors --strict`.
- [x] 7.3 Update `v2-specs/_planning/backend-follow-ups.md`: mark BF-1…6 **CLOSED** (with the BF-2/BF-6
  grounding corrections noted) and the homed frontend-consumption items (BF-3 gateway-issue, BF-1 Composer
  menu render, BF-4 parser corpus hardening, the `mode_override` YAGNI) recorded against their Phase-5
  surfaces.
- [x] 7.4 Archive: `openspec archive add-phase5-backend-predecessors --yes`.
