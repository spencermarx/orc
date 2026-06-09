# Change: Bootstrap the Orc greenfield-rewrite foundation (Phase 0)

## Why

Orc is being rewritten as a **direct cutover** from a bash CLI + tmux-pane TUI to a local-first web app
sitting on a long-running Rust daemon (see `v2-specs/_planning/orc-rewrite-high-level-plan.md`). Phase 0
establishes the foundation every later phase depends on and de-risks the whole build: a clean monorepo +
toolchains, a **single typed domain model from which the wire protocol is generated**, the **test harness
+ a deterministic agent simulator stood up before any feature work**, an **end-to-end walking skeleton**
that threads every layer, and the **clean-slate teardown of all v1 artifacts**. Getting these right lets
the backend and frontend proceed as parallel streams against one drift-gated contract.

## What Changes

- **ADD `workspace-foundation`** — the canonical monorepo layout (`daemon/`, `protocol/`, `app/`,
  `shell-native/`, `personas/`, `harness/`, `e2e/`, `docs/`), pinned Rust + TypeScript toolchains, the
  layered CI lanes, and OpenSpec specs as the source of truth for decisions with a **supplementary** ADR
  register (ADR-001…ADR-014) under `./docs/adr/`.
- **ADD `domain-model`** — one typed source-of-truth domain model (node/entity hierarchy, run-state ×
  domain-status, the 9 conditions as data-driven descriptors, the 8 lifecycle phases as data, the
  parametric supervised-worker protocol) that the wire types are generated from.
- **ADD `wire-protocol`** — the typed daemon↔UI envelope (Command / Query / Subscribe·Event) as
  discriminated unions, generated TS via `ts-rs` with drift + round-trip + never-default gates, monotonic
  resume cursors, command idempotency, multi-client fan-out + backpressure, and a localhost-only auth
  handshake.
- **ADD `agent-test-harness`** — the deterministic `fake-agent` TTY binary at the real-CLI fidelity bar,
  real tmux/git/SQLite fixtures, the engine pure-fold test scaffold, virtualized time, and deterministic
  coverage of every problematic session state.
- **ADD `walking-skeleton`** — a runnable end-to-end vertical slice (daemon boot + reconcile → WS up → UI
  connects → idempotent command round-trip → `fake-agent` in tmux streams to the UI), covered by an e2e
  test.
- **ADD `clean-slate-cutover`** — **BREAKING**: delete all v1 implementation (bash CLI, command/persona
  packages, `packages/*` stubs, v1 config, v1 `docs/*`), rewrite `README`/`CLAUDE.md`/`migrations`, retire
  the 14 v1 capability specs + the stale `add-worktree-setup-hook` change, delete the parked
  `recovery/orcd-prior-rewrite` branch, and enforce a `no-v1-survivors` CI gate.

## Impact

- **New capabilities (specs):** `workspace-foundation`, `domain-model`, `wire-protocol`,
  `agent-test-harness`, `walking-skeleton`, `clean-slate-cutover`.
- **Removed (direct cutover, BREAKING):** the entire v1 system — `packages/cli`, `packages/commands`,
  `packages/personas`, the empty `packages/{api,core,hub,ui,web,tui,desktop-mobile,shared-types}` stubs,
  `config.toml`/`config.local.toml` (v1 schema), `docs/*` (v1), and the 14 v1 capability specs +
  `add-worktree-setup-hook`. The old code remains only in **git history**.
- **Affected code:** new `daemon/`, `protocol/`, `app/`, `shell-native/`, `personas/`, `harness/`, `e2e/`,
  `docs/`; rewritten `README.md`, `CLAUDE.md`, `migrations/`.
- **Decisions (resolved with the user):** backend = Rust (D1); v1 specs retired **wholesale**; cutover is
  **delete-first** (the v1 system is removed before any new code); **OpenSpec specs are the source of
  truth**, with a supplementary ADR register under `./docs/adr/`. See `design.md` → "Decisions".
- **Out of scope (later phases):** the real supervision substrate (Phase 1), the full state engine +
  orchestration (Phases 2–3), the design system + operator surfaces (Phases 4–5). Phase 0 ships only the
  thin vertical slice + harness, not the product features.
