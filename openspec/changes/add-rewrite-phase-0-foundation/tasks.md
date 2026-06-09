# Tasks — Phase 0: Bootstrap the rewrite foundation

> **Delete-first ordering (per user decision).** §1 removes the entire v1 system before any new code is
> written — a true direct cutover with no parallel runtime, no shims, and no broken half-state tolerated as
> a "supported" mode. The repo intentionally has no working Orc between §1 and the green walking skeleton
> (§6); v1 lives only in git history. After §1, §3 and §5 can proceed in parallel; §4 depends on §3; the
> FE half of §6 can start against the generated `protocol/` types as soon as §4 lands.

## 1. Clean-slate cutover (FIRST)
- [x] 1.1 Delete v1 implementation: `packages/cli`, `packages/commands`, `packages/personas`, the empty `packages/{api,core,hub,ui,web,tui,desktop-mobile,shared-types}` stubs, `config.toml`/`config.local.toml` (v1 schema), `docs/*` (v1), and legacy command dirs (e.g. `.windsurf`).
- [x] 1.2 Retire the 14 v1 capability specs under `openspec/specs/*` and the stale `add-worktree-setup-hook` change (wholesale retirement — no per-requirement deltas).
- [x] 1.3 Delete the parked `recovery/orcd-prior-rewrite` branch (user-confirmed).
- [x] 1.4 Rewrite `README.md`, `CLAUDE.md`, and `migrations/` to describe the new daemon + web-app architecture (no stale "outdated" banners; sourced from the high-level plan).

## 2. Workspace foundation
- [x] 2.1 Create the monorepo layout: `daemon/` (Rust cargo workspace: `supervisor/ engine/ store/ cost/ api/`), `protocol/`, `app/`, `shell-native/`, `personas/`, `harness/`, `e2e/`, `docs/`.
- [x] 2.2 Pin the Rust toolchain (`rust-toolchain.toml`) and the TS toolchain (pnpm workspace + Node/Bun version pin); single `build`/`test`/`lint` entry per side.
- [x] 2.3 Stand up the layered CI lanes (unit · integration · contract · component · e2e).
- [x] 2.4 Implement the **`no-v1-survivors` gate** as *enforcing* (v1 is already gone): fail on any retired v1 path, the bash CLI, a `packages/*` stub, a surviving v1 spec dir, or a `v2`-named product artifact. (Exempt the temporary `v2-specs/` planning staging.)
- [x] 2.5 Add the **wire-drift gate** to CI (no-op until `protocol/` exists in §4).
- [x] 2.6 Create `./docs/adr/` and seed ADR-001…ADR-014 as titled, status-bearing stubs that **link to the authoritative OpenSpec specs** (specs are the source of truth; ADRs are supplementary).

## 3. Domain model (authored before the wire)
- [x] 3.1 Define the typed entity hierarchy (Workspace→Project→Goal/Captain→Bead) + ephemeral agents (Scout/Board/Reviewer/Conflict-resolver) as discriminated unions.
- [x] 3.2 Define `RunState` × `DomainStatus` and enumerate the **legal** combination matrix so illegal states are unrepresentable/rejected.
- [x] 3.3 Define the 9 conditions as **data-driven descriptors** (`needs_you`, `auto_resolve_on`, KIND label, routing) and the 8 lifecycle phases as a **configurable data structure**.
- [x] 3.4 Define the **parametric supervised-worker protocol** (one definition, instantiated per tier).
- [x] 3.5 Define command-kind and event-kind unions (skeleton-level; expanded in later phases).
- [x] 3.6 Unit-test exhaustiveness (no catch-all; `never`-default) and the legal-state matrix.

## 4. Wire protocol (derived from §3)
- [x] 4.1 Define the typed envelope: `Command` (correlated req/resp + idempotency key), `Query` (snapshot), `Subscribe`/`Event` (snapshot-then-delta) as discriminated unions.
- [x] 4.2 Generate the TS types from the Rust source of truth via `ts-rs`; commit generated output to `protocol/`; flip the §2.5 drift gate to enforcing.
- [x] 4.3 Add **round-trip** + **`never`-default** serialization tests both directions.
- [x] 4.4 Implement per-topic **monotonic sequence** = resume cursor; reconnect-resume test (no loss/dup).
- [x] 4.5 Implement **command idempotency** (duplicate applied once) + test.
- [x] 4.6 Implement **multi-client fan-out** (per-client cursors) + **backpressure** (bounded buffers / flow control); slow-client-doesn't-stall-others test.
- [x] 4.7 Bind `127.0.0.1` only + origin/token **auth handshake**; reject non-localhost / bad-token test.

## 5. Test harness + fake-agent (before features)
- [ ] 5.1 Build the `fake-agent` TTY binary: alternate-screen TUI, bracketed-paste (+ a no-`?2004h` mode), ticking counters/spinners, per-harness permission/question prompts, idle/hang/crash/BEL on script cue; Claude profile emits hooks + transcript JSONL.
- [ ] 5.2 Launch `fake-agent` through the **same adapter path** a real harness will use.
- [ ] 5.3 Real-collaborator fixtures: real tmux (private socket), real git (temp repos), real SQLite (temp dbs); setup/teardown helpers.
- [ ] 5.4 Engine **pure-fold** test scaffold: `(state, event) → (state', commands)` with zero I/O; table-driven.
- [ ] 5.5 **Virtualized time** + `wait_until` helpers (no sleeps); zero retries on unit/integration/contract lanes.
- [ ] 5.6 Failure-mode catalogue: scripts + assertions that induce + detect hung / zombie / stalled / orphaned / unanswered.

## 6. Walking skeleton (threads every layer)
- [ ] 6.1 Minimal daemon boot sequence: migrate → reconcile against the live tmux fleet → resume; restart re-discovers panes from `@orc_*` options (no loss/dup).
- [ ] 6.2 WS server up; UI connects; one **idempotent command** round-trips end to end.
- [ ] 6.3 Launch one `fake-agent` in a tmux pane; stream its output through the daemon to the UI (single streamed pane — no product surface).
- [ ] 6.4 An **e2e test** (Playwright against the localhost web build + real daemon + `fake-agent`) asserts the full slice green.

## 7. Validation
- [ ] 7.1 `openspec validate add-rewrite-phase-0-foundation --strict` passes.
- [ ] 7.2 All CI lanes + both gates (`no-v1-survivors`, wire-drift) green on a fresh checkout.
- [ ] 7.3 Update the ADR stubs touched by Phase 0 (010 backend, 011 wire, 006 engine split, 013 harness, 014 cutover) from stub → decided, each linking its authoritative spec.
