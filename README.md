# Orc

> **orc** */ork/* — a creature known for strength in numbers, brutal efficiency, and an unwavering
> commitment to getting the job done. Also: an **orc**hestration layer for AI agents.

Orc is a lightweight SDLC framework that turns one prompt into a coordinated team of AI coding agents
(Claude Code, OpenCode, Codex, Gemini) that **plan, build, review, and ship** — across multiple projects,
adapted to each project's tools and workflow.

It is a **local-first web application sitting on a long-running Rust daemon**. The daemon owns a private
tmux server, launches each agent CLI as a **long-lived interactive session** inside a tmux pane, drives it
over tmux, observes its health through each harness's richest signal, persists everything in SQLite, and
pushes typed live updates to the UI over a localhost WebSocket. The UI is a React + TanStack + Tailwind v4
single-page app wrapped by Tauri 2 for native desktop and a responsive mobile companion.

> **Status: greenfield rewrite in progress.** Orc is being rebuilt as a direct cutover from the original
> bash CLI + tmux-pane TUI. This repository currently holds **Phase 0** — the foundation (workspace,
> domain model, wire protocol), the test harness, and a thin end-to-end walking skeleton. Product features
> arrive in Phases 1–8. The authoritative plan is
> [`v2-specs/_planning/orc-rewrite-high-level-plan.md`](v2-specs/_planning/orc-rewrite-high-level-plan.md).

## Why

You ask an AI agent to build a feature. It works for 20 minutes, dumps a half-finished diff, and you spend
the afternoon cleaning up. Run three agents at once and you get merge conflicts, duplicated work, and zero
visibility. Agents are powerful, but without structure — a plan, isolated workspaces, code review, a
delivery pipeline, and **reliable supervision** — they're chaos.

Orc gives them structure, and makes reliability the product: **no agent session is ever silently left
hung, zombie, stalled, orphaned, or with an unanswered question.** Every process is, at all times, in a
known typed state with a defined exit.

## Architecture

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
                                                       ▼  one pane = one interactive agent
```

- **The engine is a pure fold** that touches no I/O and is exhaustively testable. Effects live only in
  `supervisor/` (tmux, git, fs) and `api/` (WS/HTTP).
- **CQRS-lite storage**: a normalized typed write model + an append-only activity/outbox log; the wire
  protocol is generated from the single Rust domain model via `ts-rs` and drift-gated.
- **Harness-agnostic**: agents run interactively in tmux; each adapter observes its agent through that
  harness's richest channel (Claude: hooks + transcript JSONL; others: normalized capture + signatures).

## Repository layout

| Path | Purpose |
|------|---------|
| `daemon/` | Rust cargo workspace: `supervisor/ engine/ store/ cost/ api/` |
| `protocol/` | Single-source-of-truth wire schema + generated TypeScript (`ts-rs`) |
| `app/` | React SPA (TanStack + Tailwind v4); shared core + two layout shells |
| `shell-native/` | Tauri 2 project (wraps `app/`, packaging, OS integration) |
| `personas/` | Markdown personas (the control plane) |
| `harness/` | `fake-agent` simulator, real-collaborator fixtures, contract suite |
| `e2e/` | Playwright (localhost web build) + nightly native-shell lane |
| `docs/` | Architecture, ADRs (`docs/adr/`), t-specs |
| `openspec/` | Change proposals and specifications — the source of truth for decisions |

## Prerequisites

- **Rust** (pinned via `rust-toolchain.toml`)
- **Node** + **pnpm** (pinned via the pnpm workspace)
- **tmux** 3.0+
- **git**
- An agent CLI (`claude` / `opencode` / `codex` / `gemini`) for real runs — the test suite uses the
  deterministic `fake-agent` instead.

## Build & test

```bash
# Rust daemon
cargo build --workspace
cargo test  --workspace

# TypeScript app
pnpm install
pnpm -r build
pnpm -r test
pnpm e2e            # Playwright against the localhost web build
```

## Development model

Work is spec-driven via **OpenSpec** (`openspec/`). Each phase is one reviewed change proposal; specs are
the canonical decision record and the wire protocol is generated from the domain model. See
[`CLAUDE.md`](CLAUDE.md) for engineering conventions and [`openspec/AGENTS.md`](openspec/AGENTS.md) for the
proposal/apply workflow.
