# CLAUDE.md

This file provides guidance to Claude Code (claude.ai/code) when working with code in this repository.

<!-- OPENSPEC:START -->
# OpenSpec Instructions

These instructions are for AI assistants working in this project.

Always open `@/openspec/AGENTS.md` when the request:
- Mentions planning or proposals (words like proposal, spec, change, plan)
- Introduces new capabilities, breaking changes, architecture shifts, or big performance/security work
- Sounds ambiguous and you need the authoritative spec before coding

Use `@/openspec/AGENTS.md` to learn:
- How to create and apply change proposals
- Spec format and conventions
- Project structure and guidelines

Keep this managed block so 'openspec update' can refresh the instructions.

<!-- OPENSPEC:END -->

## What Orc Is

Orc is a lightweight SDLC framework that orchestrates a hierarchy of AI coding agents (Claude Code,
OpenCode, Codex, Gemini) across the **plan → build → review → deliver** lifecycle. It is a **local-first
web application sitting on a long-running Rust daemon**. The daemon owns a private tmux server, launches
each agent CLI as a **long-lived interactive session inside a tmux pane** (never `claude -p`), drives it
by sending prompts over tmux, observes it through each harness's richest signal, tracks every process's
health, persists state in **SQLite**, and pushes typed live updates to the UI over a **localhost
WebSocket**. The UI is a **React + TanStack + Tailwind v4** single-page app, wrapped by **Tauri 2** for
native desktop (and a responsive mobile companion).

Three things define the product:

1. **Reliability is the product.** No agent session may ever silently become hung, zombie, stalled,
   orphaned, or left with an unanswered question. Every process is, at all times, in a known typed state
   with a defined exit. This invariant is engine-enforced and proven by tests that deterministically
   induce each failure mode.
2. **One surface, two faces.** Conversation and live agent output are the same stream; the human is
   inserted only where judgment matters.
3. **Harness-agnostic.** Orc drives an underlying agent CLI; it never becomes one. Agents run in tmux
   rather than coupling to any single vendor's SDK — but each adapter observes its agent through that
   harness's richest channel.

The authoritative architecture is `v2-specs/_planning/orc-rewrite-high-level-plan.md`; the design source
of truth for any UI is `v2-specs/Orc Design Specification.md`.

## Architecture

One daemon (`orcd`) with four internal modules and a **one-way dependency graph**
(`supervisor → engine`, `api → store → engine`), built as a Rust cargo workspace:

```
  Tauri 2 shell (native)          ┌──────────── ORC DAEMON (orcd) ─────────────┐
  ┌───────────────────────┐       │  api/        WS + HTTP, multi-client,       │
  │  Web UI (React SPA)    │◄────► │              backpressure, auth handshake   │
  │  TanStack + Tailwind4  │  WS   │  store/      SQLite write model + activity/ │
  │  one localhost socket  │ 127.  │              outbox log + read projections  │
  └───────────────────────┘ 0.0.1 │  engine/     PURE FOLD (state,event)→        │
       desktop + mobile           │              (state',commands); all judgment │
                                  │  supervisor/ EFFECTS: private tmux server,   │
                                  │              panes, adapters, liveness facts  │
                                  └────────────────────│───────────────────────┘
                                                       ▼  one pane = one agent
                                              tmux panes (interactive agent CLIs,
                                              each in its own git worktree)
```

- **The engine is a pure fold** `(state, event) → (state', commands)` that touches no tmux/SQLite/WS and
  is therefore exhaustively testable without I/O. Effects live **only** in `supervisor/` and `api/`.
- **Supervision emits raw typed `LivenessFact`s**; the engine's `HealthPolicy` folds facts + per-project
  timeouts into domain health (Working ↔ Idle/Awaiting → Stalled → auto-respawn → Dead). The supervisor
  never decides "Stalled."
- **State is CQRS-lite, not full event sourcing**: a normalized typed write model is the system of
  record; an append-only `activity_log`/outbox table captures domain events (the War Log + the WS delta
  source). Correctness-critical state (review-round counter, condition state) lives in authoritative
  columns; any read model affecting a live UI promise is updated synchronously in the same transaction.
- **The domain model is the single source of truth; the wire protocol is generated from it** via `ts-rs`,
  guarded by a drift gate + round-trip + `never`-default tests. OpenSpec specs are the canonical decision
  record; ADRs in `./docs/adr/` are supplementary and link to the specs.
- **Personas stay markdown** (system-prompt-layered) and **config stays natural-language hooks** routed at
  lifecycle moments, never parsed. The engine reifies only deterministic orchestration as typed code.

## Repository Structure

```
orc/
├─ daemon/                 # orc daemon — Rust cargo workspace
│   ├─ supervisor/         # EFFECTS: tmux server, panes, adapters, write path, liveness facts
│   ├─ engine/             # PURE FOLD: lifecycle, gates, conditions, health policy, review loop
│   ├─ store/              # SQLite write model + activity/outbox log + projections
│   ├─ cost/               # cost bounded context (telemetry ingest, rollups, availability union)
│   └─ api/                # WS/HTTP server, multi-client fan-out, backpressure, auth handshake
├─ protocol/               # single-source-of-truth wire schema + generated TS (ts-rs)
├─ app/                    # React SPA (TanStack + Tailwind v4); shared core + two layout shells
├─ shell-native/           # Tauri 2 project (wraps app/, packaging, OS integration)
├─ personas/               # markdown personas (control plane)
├─ harness/                # fake-agent, fixtures, behavioral-contract suite, helpers
├─ e2e/                    # Playwright (web build) + nightly native-shell lane
├─ docs/                   # architecture, ADRs (./docs/adr/), t-specs
└─ openspec/               # change proposals and specifications (source of truth for decisions)
```

## Tech Stack

| Component | Technology |
|-----------|------------|
| Backend daemon | Rust (tokio + axum + rusqlite single-writer actor + portable-pty fallback) |
| Wire codegen | `ts-rs` (Rust domain model → generated TypeScript, drift-gated) |
| Frontend | React + Vite + TanStack Router + TanStack Query v5 + Zustand |
| Styling | Tailwind v4 (`@theme` tokens, `cva` variants, `@custom-variant` dark; no raw CSS) |
| Native shell | Tauri 2 (desktop + responsive mobile companion) |
| Transport | localhost WebSocket (`ws://127.0.0.1:<port>`), origin/token handshake |
| Process host | tmux (private socket) — invisible transport + human-attach surface |
| State | SQLite (WAL) — typed write model + append-only activity/outbox log |
| Personas | Pure markdown (system-prompt-layered) |
| Test harness | `fake-agent` deterministic TTY binary; real tmux/git/SQLite collaborators |
| E2E | Playwright against the localhost web build |
| Monorepo | Cargo workspace (Rust) + pnpm workspace (TypeScript) |

## Build & Development Commands

```bash
# Rust daemon (single entry per verb)
cargo build --workspace          # build the daemon
cargo test  --workspace          # unit + integration lanes
cargo clippy --workspace -- -D warnings   # lint
cargo fmt --all                  # format

# TypeScript app (pnpm workspace)
pnpm install
pnpm -r build                    # build app + protocol
pnpm -r test                     # component lane (Vitest)
pnpm -r lint                     # eslint
pnpm e2e                         # Playwright against the localhost web build
```

## Code Conventions

- **Strong typing always.** Discriminated unions mirrored across the wire (Rust serde ↔ generated TS),
  exhaustive `match`/`switch` with a `never`/no-catch-all default, branded primitives. Never a
  stringly-typed/`any` blob where a precise type is knowable.
- **Functional core, imperative shell.** The engine is a pure fold with zero I/O; effects live only in
  `supervisor/` and `api/`. Illegal states are unrepresentable (or rejected by a validating constructor).
- **DRY.** One definition per concept — the parametric supervised-worker protocol is modeled once and
  instantiated per tier; conditions and lifecycle phases are data-driven descriptors, not scattered
  conditionals.
- **Direct cutover, no dead code.** Every replaced artifact is deleted in the same change that replaces
  it. No migration shims, dual-writes, compat flags, shadow stores, or `*-old`/`*-legacy` files. Docs are
  rewritten, not annotated. The `no-v1-survivors` CI gate enforces this and fails on any `v2`-named
  product artifact.
- **The domain model is the source of truth; the wire is generated from it.** Never hand-author a wire
  type independently of the model.
- **React render/logic separation + Storybook-first.** Presentational components (no logic) / hooks /
  plain-TS domain / anti-corruption gateways; verify shared components in Storybook before wiring to data.
- **Tailwind v4 only.** Utilities + `@theme` tokens + `cva` variants; `styles.css` holds only
  `@theme`/`@keyframes`/`@layer base`. No hand-rolled class definitions or `[data-*]` cascade overrides.
- Conventional commits: `<type>(<scope>): <description>` (feat, fix, docs, test, chore, build, ci, refactor).
- Naming: kebab-case files, camelCase TS identifiers, snake_case Rust; **no `v2` in any product naming**
  (daemon `orcd`, wire schema `protocol`, app `app`, native shell `shell-native`).

## Testing

Khorikov classical/Detroit school: **real collaborators** (real tmux on a private socket, real git in
temp repos, real SQLite in temp DBs); mock only true externals. Shape ≈ Unit 35% · Integration 40% ·
Contract 5% · Component 15% · E2E 5%.

- **`fake-agent` is the keystone**: a deterministic TTY binary held to the real-CLI fidelity bar
  (alt-screen, bracketed-paste, ticking counters, permission menus, hang/crash/BEL; Claude profile emits
  hooks + transcript JSONL), launched through the same adapter path a real harness uses.
- **No sleeps anywhere** — use `wait_until` + virtualized time; zero retries on the unit/integration/
  contract lanes.
- **Contract tests:** wire schema is the single source of truth → drift gate + round-trip +
  `never`-default tests.
- **The engine (pure fold) gets exhaustive table-driven tests** with zero I/O.
- **E2E:** Playwright against the real localhost web build + real daemon + `fake-agent` fleet.

## Architecture Decision Records

OpenSpec capability specs are the canonical decision record. A supplementary ADR register lives under
`./docs/adr/` (ADR-001…ADR-014); each record is a titled, status-bearing stub that **links to** the
authoritative spec rather than restating it.

<!-- OCR:START -->
# Open Code Review Instructions

These instructions are for AI assistants handling code review in this project.

Always open `.ocr/skills/SKILL.md` when the request:
- Asks for code review, PR review, or feedback on changes
- Mentions "review my code" or similar phrases
- Wants multi-perspective analysis of code quality
- Asks to map, organize, or navigate a large changeset

Use `.ocr/skills/SKILL.md` to learn:
- How to run the 8-phase review workflow
- How to generate a Code Review Map for large changesets
- Available reviewer personas and their focus areas
- Session management and output format

Keep this managed block so 'ocr init' can refresh the instructions.

<!-- OCR:END -->
