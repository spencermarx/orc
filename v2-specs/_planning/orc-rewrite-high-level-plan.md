# Orc — Greenfield Rewrite · High-Level Technical Plan

> **Status:** Draft **v1.3** for user review (pre-decomposition). Revised after an adversarial multi-agent
> architecture review board (§17), then updated with the user's decisions: **Rust confirmed (D1)**;
> **remote/network-exposed mobile out of v1 scope, but the UI is built mobile-responsive from day one (D4)**;
> **deferral set confirmed (D6)**. Two user mandates are now first-class: a layered render/logic-separated
> React architecture with Storybook-first verification (§5.5, ADR-012), and a zero-tolerance invariant
> against hung/zombie/stalled/orphaned/unanswered sessions via tmux lifecycle + per-harness state
> strategies (§7, ADR-013). v1.3 makes the **full direct-cutover discipline explicit throughout (§1.1)**.
> Board findings traced in §18.
> **Nature:** **Full direct-cutover rewrite — NOTHING of the old Orc survives.** Pure greenfield. No
> migration, no parallel run, no compatibility layer, and **no deprecated code, modules, directories, docs,
> commands, personas, or config kept "just in case."** No shadow stores, dual-writes, compat-flags, or
> strangler-gradualism; every replaced artifact is **deleted in the same change that replaces it**. No `v2`
> in any product naming. The prior Rust/desktop rewrite is **deliberately not consulted** (user decision)
> and is removed from the working tree; this plan owes it nothing. See **§1.1**.
> **Authoritative inputs:** `../Orc Design Specification.md` (governs UI/layout/interaction/visual),
> the desktop + mobile mockups, the design workspace, the shipped v1 product semantics, and the
> validated research in `notes/`.

---

## 0. How to read this document

The design spec defines **what Orc looks like and how it behaves on screen**. It is explicit that the
**orchestration-model companion doc is absent and there is no backend spec.** This plan authors the
missing half and reconciles it with v1's proven semantics.

- §1–§2: the rewrite and the product north star.
- §3: the fundamental architecture change.
- §4: validated research and the decisions it drives.
- §5–§9: the architecture (topology, transport, data, wire, frontend, backend language, domain,
  reliability, testing, repo).
- **§10: the phase sequence** — the thing that becomes per-phase t-specs.
- §11–§16: cross-cutting concerns, **open decisions needing your sign-off**, naming, next steps, ADRs.
- §17–§18: the review board and how its findings were resolved.

**Three decisions need your explicit sign-off (§14):** the backend language (D1), whether on-the-go
mobile (network-exposed daemon) is in v1 scope (D4), and confirmation of the deferral set (D6). Other
previously-open items (storage shape, work-tracking store, mobile composition) were **resolved by the
board** and are marked as such — override any of them at review.

---

## 1. Executive summary

Orc moves from **a bash CLI that manages tmux panes and a TUI** to **a local-first web application that
sits on top of a long-running orchestration daemon**. The daemon owns a private tmux server, launches
each agent CLI (Claude Code, OpenCode, Codex, Gemini) as a **long-lived interactive session inside a
tmux pane — never `claude -p`**, drives it by **sending prompts via tmux**, observes it through the
**richest signal each harness offers**, tracks every process's health, persists everything in **SQLite**,
and pushes typed live updates to the UI over a **localhost WebSocket**. The UI is a **React + TanStack +
Tailwind v4** single-page app, wrapped by **Tauri 2** for native desktop (and a mobile companion),
faithfully implementing the design spec.

Three things define success:

1. **Reliability is the product.** v1 failed on stale / broken / blocked / unanswered agents. The
   single most important subsystem is a typed, observable, self-healing health model (§7), split cleanly
   between *liveness facts* (the supervisor observes) and *domain health policy* (the engine decides).
2. **One surface, two faces.** Conversation and live agent output are the same stream; the human is
   inserted only where judgment matters. The design spec is law for this, including its anti-slop rules,
   which we make **enforceable**, not aspirational (§5.5, §8).
3. **Harness-agnostic.** Orc drives an underlying agent CLI; it never becomes one. This is why agents
   run in tmux rather than coupling to any single vendor's SDK — but each adapter observes its agent
   through that harness's *richest* channel (§5.2).

The build sequences the **automated testing pyramid + a deterministic agent simulator before feature
work**, and runs backend and frontend as **parallel streams** that meet at one typed wire contract that
is **derived from a domain model authored up front**.

### 1.1 Direct-cutover discipline (non-negotiable, applies to every phase)

> **This is a FULL rewrite. When it is done, NOTHING of the old Orc remains** — not code, not modules, not
> directories, not docs, not slash-commands, not config, not the bash CLI, not the empty `packages/*`
> stubs, not the parked prior-rewrite branch. There is no "old Orc" left to deprecate, because it is gone.

Concretely:
- **Delete-in-the-same-change.** When a phase ships the new thing, it **deletes the old thing it replaces
  in the same change** — never a parallel copy left "until later."
- **No compatibility surface.** No migration path, no dual-write, no shadow store, no compat-flag, no
  feature-gate toggling old-vs-new, no strangler-fig gradualism. Cutover is atomic per area.
- **No dead or deprecated artifacts.** No commented-out code, no `*-old`/`*-legacy` files, no orphaned
  docs describing the bash/TUI system, no unused `packages/*` stubs, no stale config keys, no dangling
  symlinks.
- **Docs are rewritten, not annotated.** `README`, `CLAUDE.md`, `docs/`, `migrations/`, slash-command
  docs, and personas are **replaced** to describe the new architecture — never left stale behind a
  "this is outdated" banner.
- **Verification gate.** A `no-v1-survivors` CI/grep check (ADR-014) fails the build if any retired v1
  path, the bash CLI, a `packages/*` stub, or a `v2`-named artifact still exists once an area has cut over.

The **only** things that legitimately remain are **git history** (the old code is reachable there, never
in the tree) and the temporary `v2-specs/_planning/` staging docs (which name no shipped artifact, and are
themselves retired once the real `docs/` exist). Everything else is rewritten or removed.

---

## 2. Product north star (condensed from the design spec)

Canonical (Standard) vocabulary — "Fantastical" (Hall/Territory/Warchief…) is a labels-only skin
(spec §23) that never reaches data or code:

- **Nodes / roles:** `Root-orc` (workspace) · `Project-orc` (codebase) · `Captain` = goal orchestrator
  · `Engineer` · `Reviewer` · `Conflict-resolver` · `Architecture Board` (Lead Architect, Principal Eng
  ×2, Security, Data — the planning council, **user-shapable**) · `Scouts` (investigation) · `You`.
- **Lifecycle (8 phases, configurable):** Investigate → Plan → Decompose → Dispatch → Setup → Build →
  Review → Deliver. The Goal screen body is always **roster + work**, re-inhabited per phase (spec §15, §24).
- **Conditions (9, auto-resolving), 6 "needs-you":** `PLAN_REVIEW`, `QUESTION`, `BLOCKED`, `GOAL_REVIEW`,
  `DELIVERY`, `ESCALATION` (needs-you) + `PLAN_INVALIDATED`, `CAPACITY`, `GOAL_COMPLETE` (FYI/ack).
  `RESOLVED` is a log entry, never a queue row (spec §26). Read ≠ resolved.
- **Autonomy:** per-**project** posture (YOLO / Interactive); planning involvement per-**goal** at
  creation; two binary gates (Approve dispatch, Approve merge) + NL involvement conditions; a
  **non-disableable hard safety net** that always escalates (spec §25).
- **Health (orchestrator-owned):** Stall timeout → Stalled; Restart timeout → auto-respawn in the
  existing worktree; Dead → escalate, never auto-teardown; Capacity → FYI (spec §28).
- **Cost:** real, metered from agent-CLI telemetry (Claude Code first), neutral mono, honest "cost
  unavailable" for non-telemetry harnesses; budgets are governance (spec §27).
- **Surfaces:** the 3-zone Shell, Hub, Inbox, Project, New-goal flow, Goal/Captain (lifecycle rail +
  co-planning board + bead bento ⇄ dependency graph), Session, ⌘K palette, four Settings pages. Mobile
  is a 1:1 command-and-triage companion (spec §29).

v1 product semantics that **must survive** (the orchestration logic v1 encoded in markdown, not bash):
the three state primitives, the bounded review loop → escalate, the branch topology (goal branch → bead
branches → ff-merge → conflict-resolver), the approval gates, the **two-tier recursion** (the
engineer↔captain protocol equals the captain↔project protocol — model once, instantiate per tier), and
**config-as-natural-language-hooks** the daemon routes but never parses.

---

## 3. The fundamental architecture change

This is a clean replacement, not an evolution: the entire v1 substrate (bash CLI, managed tmux-pane TUI,
file-based state, markdown-encoded orchestration logic) is **removed**, not wrapped or adapted (§1.1).

```
                                  ┌──────────────────────────────────────────────────┐
  Tauri 2 shell (native)          │              ORC DAEMON  (one process)             │
  ┌───────────────────────┐       │  api/  (WS + HTTP, multi-client, backpressure)     │
  │  Web UI (React SPA)    │◄─────►│    ▲  subscribe (snapshot + monotonic deltas)      │
  │  TanStack + Tailwind4  │  WS   │    │                       ▼ commands (idempotent)  │
  │  one localhost socket  │ 127.  │  store/  read models  ◄── engine/  (PURE FOLD:      │
  └───────────────────────┘ 0.0.1 │  (SQLite: write model  ── (state,event)→(state',   │
       desktop + mobile           │   + activity/outbox log)      commands); owns ALL    │
                                  │        ▲ events                judgment, no I/O)      │
                                  │        │ LivenessFact / Observation / telemetry      │
                                  │  supervisor/  (effects at the edge: tmux, git, fs)   │
                                  │        │ owns the private tmux server                │
                                  └────────│─────────────────────────────────────────────┘
                                           ▼
                              ┌───────────────┐ ┌───────────────┐   each pane = one
                              │ tmux pane     │ │ tmux pane     │   interactive agent
                              │ `claude` TUI  │ │ `codex` TUI   │   session in its
                              │ git worktree  │ │ git worktree  │   own git worktree
                              └───────────────┘ └───────────────┘
```

**Dependency direction is one-way** (board-mandated): `supervisor → (typed events) → engine`;
`api → store → engine`. The **engine is a pure fold that touches no tmux/SQLite/WS** and is therefore
exhaustively testable without I/O. Effects live only in `supervisor/` and `api/`.

| v1 (discarded) | Rewrite |
|---|---|
| Orchestration logic in agent-interpreted **markdown** + bash | Deterministic logic is a **typed pure-fold engine**; only genuinely-NL config hooks stay prose routed to agents |
| State = `.worker-status`/`.worker-feedback` **files** + Beads (Dolt) | **SQLite**: normalized typed write model + append-only **activity/outbox log**; work-items **absorbed** (Dolt dropped, §5.3) |
| tmux **panes are the UI** (TUI) | tmux is an **invisible transport + process host + human-attach surface**; the UI reads typed projections |
| Agents observed by **file polling**; stale/dead slip through | A **liveness-fact → health-policy** model with stall/restart/dead/capacity (§7) |
| `claude -p` one-shot | **Long-lived interactive sessions** in tmux, observed via each harness's richest channel (§5.2) |
| Single-machine TUI | Local-first **web app** + native Tauri shell; desktop **and** mobile (shared core, two shells) |

---

## 4. Validated research → decisions

### 4.1 `-p`/headless and the transport — honest finding, plan unchanged, observation **inverted**
- **Finding:** We could **not** confirm `claude -p`/headless is being removed; June-2026 docs still list
  `--print` as the supported automation entry point (the old `--headless` was *renamed* to `--print`)
  (`r-cc`). The stated premise is not corroborated.
- **Why the plan stands:** one-shot `-p` cannot give a multiplexed, always-alive, read-and-write session
  that survives daemon restarts and behaves uniformly across four harnesses. We run agents
  **interactively in tmux regardless of `-p`'s fate** — robust to the uncertainty either way.
- **Observation hierarchy (corrected by the board):** structured agent data is the **substrate**, not an
  afterthought; screen-scraping is the **explicit degraded fallback**. Each adapter satisfies one typed
  `AgentObservation` union from its **richest available source**:
  - **Claude:** hooks (Stop/Notification/Pre|PostToolUse) + transcript JSONL + (optionally) stream-json
    → high-fidelity busy/idle/awaiting/done/cost.
  - **Codex / Gemini / OpenCode:** a durable `pipe-pane` log + `capture-pane -p -J` with **per-harness
    normalization + ready/awaiting/hung signatures derived from a recorded golden-frame corpus**.
  - A published **per-harness fidelity matrix**; the health model **degrades honestly** where signals
    are weaker. Uniformity lives at the **type boundary**, never at the mechanism.
- **Write path (corrected):** disciplined bracketed-paste (`load-buffer` → `paste-buffer -p` →
  *separate* `send-keys Enter`) gated by a **readiness check** (poll until the prompt is present — no
  sleeps), through a **per-pane single-writer queue** (the daemon *and* the human both write the same
  PTY — spec's "queue while live"), journaled for **restart idempotency** (a **send→observed-consumption
  ack**; an unacked prompt is a stale-vector). **Permission/yes-no prompts** get a **per-harness
  permission grammar** + typed `answer(decision)→keystrokes` + post-answer verification; **fail-safe to
  human** — never a blind `Enter` that could pick a destructive default.
- **Agent SDK** considered and rejected as the substrate (Claude-only, breaks harness-agnosticism, loses
  the attachable/restart-surviving terminal); its ideas (stream-json, hooks) are **borrowed inside the
  Claude adapter**, not made foundational.

### 4.2 Other confirmed findings
- **Frontend (`r-fe`):** React 19 + Vite + **TanStack Router** (SPA-only/no-SSR; the real route tree —
  ADR-021) + a **`useSyncExternalStore` gateway bridge** (ADR-019: TanStack *Query* and Zustand are CUT —
  the gateway IS the store + fan-out + reconnect-resume; a tiny `useSyncExternalStore` shell store holds
  ephemeral UI chrome); native `WebSocket`
  to localhost (**not** Tauri IPC); **Tailwind v4** (`@theme`, `cva`, `@custom-variant` dark). The UI is
  a **localhost web app (spec §1)**, so **Playwright tests the real web build directly** in Chromium —
  sidestepping the macOS Tauri-WebDriver gap; native-shell e2e (`tauri-webdriver`/WebdriverIO) + the
  agent web-browser skill are a **nightly, non-blocking** lane.
- **tmux > raw PTY libs (`r-tmux`, empirically validated):** raw PTY would force re-implementing
  persistence, detach/reattach, multiplexing, scrollback, and a VT emulator — i.e. re-implement tmux.
  Build a thin typed wrapper over the tmux CLI + a control-mode `%`-notification parser.
- **Testing (`r-test`):** classical/Detroit, real collaborators; **trophy/diamond** shape (integration
  carries the weight). Keystone: a deterministic **`fake-agent` TTY binary** held to a real-CLI fidelity
  bar (§8).

---

## 5. Key architecture decisions

### 5.1 System topology
- **One daemon** (`orcd` — just "orc daemon", no `v2`) with four internal modules and a **one-way
  dependency graph** (`supervisor → engine`, `api → store → engine`); built as a **crate/module-per-area
  workspace** with an event bus between supervisor and engine, never mutual calls. The **engine is a
  pure fold**; the **supervisor and api hold all effects**.
- **The daemon is a standalone, OS-managed background service** (launchd on macOS), shipped as a single
  bundled binary but **run persistently so the agent fleet outlives the UI** (`r-be`). Note (board): this
  consciously trades away the "embed the engine in-process for one binary" option — acceptable; "single
  binary, run as a service" still satisfies the spec's single-binary pillar.
- **The web UI** is static assets connecting over `ws://127.0.0.1:<port>`. **Tauri 2** provides the
  native window, OS notifications, deep links, tray, packaging; mobile is the same SPA core re-composed.

### 5.2 Agent supervision (the transport) — `supervisor/`
- **One pane per agent** in the daemon's private tmux server. **Identity lives in the event log**
  (`AgentSpawned{run_id, …}`); `@orc_*` pane options are an **opaque, reconcilable reverse-index cache**,
  never the source of truth (board: kills the two-sources-of-truth drift).
- **Launch:** the harness runs **interactively** (no `-p`) in its git worktree; persona via the harness
  system-prompt mechanism; a minted `--session-id` where supported (transcript correlation + `--resume`).
- **Observe (drive-up):** the inverted hierarchy of §4.1 → a typed `AgentObservation` union; a durable
  `pipe-pane` log is opened **at pane birth** (so nothing is lost while the daemon is down).
- **Drive (drive-down):** the readiness-gated, single-writer, journaled, acked write path of §4.1,
  including per-harness permission answering.
- **Harness adapters** behind one trait whose shape is defined by **orchestration needs, not Claude's
  surface**, and verified by a **behavioral contract suite** every adapter must pass against `fake-agent`
  (board: avoids a Claude-shaped, Liskov-violating trait).
- **Resilience (pulled forward to Phase 1):** a defined boot sequence — **migrate → reconcile against the
  live tmux fleet → rebuild liveness from durable signals (never a fresh capture) → resume**; per-agent
  fault isolation (one wedged pane never stalls the daemon); transcript-gap recovery.

### 5.3 State & data — `store/`
- **CQRS-lite, not full event sourcing (board-corrected; ADR-001).** A **normalized typed write model**
  is the system of record; an **append-only `activity_log`/outbox table** captures domain events (the
  War Log + the WS delta source) behind a clean **command→event seam** so full event sourcing is an
  *additive* upgrade adopted only when a named trigger forces it.
- **Correctness-critical state lives in authoritative columns, never as a projection artifact** — the
  **review-round counter** and **condition state** drive the §25 safety net ("max rounds → always
  escalate"); projection lag must never re-/skip-escalate. Any read model that affects a live UI promise
  (spec §12/§26 "resolving clears the row live") is updated **synchronously in the same transaction** —
  **no eventual-consistency on read-after-write**.
- **Terminal bytes stay out of the durable store** (they live in `pipe-pane` logs); the log holds typed
  domain events, not stream deltas (avoids write amplification).
- **Work-tracking — RESOLVED (board, ADR-002): absorb work-items into SQLite; drop Dolt.** A read-only
  *mirror* would reintroduce the cross-store staleness this rewrite exists to kill; Dolt's cell-merge
  solves a problem Orc doesn't have (it branches *source*, not bead-state). The dependency graph +
  `ready` query are small pure-data algorithms. Kept behind a `WorkTracking` trait, SQLite the shipped
  default. *(Override at review if you want Dolt retained.)*
- **Data spine (a t-spec must nail):** ULID/UUIDv7 ids; **one monotonic per-topic sequence** that doubles
  as the **WS resume cursor**; an **injected `Clock`** (virtualized in tests); **command idempotency
  keys**; multi-project isolation = **one SQLite file + `project_id` FK** (not file-per-project);
  the **condition resolution key** binding emit↔resolve; SQLite operational envelope (WAL,
  `synchronous=NORMAL` + its power-loss window, backup cadence, boot integrity-check, a migration tool
  for **both** write model and any read models).
- **Cost is its own bounded context** (`cost/`, ADR-007), consuming typed cost facts off the observation
  channel: a **`Run → Bead → Goal → Project → Workspace`** FK rollup chain (workspace = the monthly-cap
  level), **persisted + restart-idempotent ingestion** (rides the deployed per-run signal cursor; per-turn
  unique-constraint backstop), availability typed as a **`Known | Estimated | Unavailable` union** (never a
  nullable float), and budget enforcement as an **open `ESCALATION{cause:Budget}` condition** a
  `ready()` circuit-breaker consults (autonomous release; not a `GateKind`).

### 5.4 The wire protocol — `api/` + `protocol/`
- **Derived from the domain model (§6), not invented first (board: don't freeze enums over an unmodeled
  domain).** A single typed envelope: `Command` (idempotent, correlated request/response), `Query`
  (snapshot), `Subscribe`/`Event` (snapshot-then-monotonic-delta per topic).
- **Discriminated unions mirrored across the wire** (CLAUDE.md hard rule): node kinds, the 9 conditions +
  typed payloads, lifecycle phases, agent run-states, command kinds, event kinds — **one source of
  truth**, both sides narrow exhaustively. Rust → `ts-rs`-generated TS, or a shared `@orc/protocol`
  package if all-TS. Guarded by a **`git diff --exit-code` drift gate** *plus* **exhaustive round-trip +
  `never`-default tests** (board: the gate proves shape, the tests prove handling).
- **Multi-client, backpressure, auth (board-added, Phase-0 wire/security t-spec):** browser + Tauri +
  (later) mobile are all real clients → fan-out + per-client cursors; **backpressure** via control-mode
  pause/continue + bounded UI buffers; the socket binds `127.0.0.1` with an origin/token handshake.
- **Config NL-hooks cross as opaque strings** — routed, never parsed (core to Orc).

### 5.5 Frontend stack & design enforcement — `app/`
React 19 + Vite + **TanStack Router** (SPA-only/no-SSR — the real route tree, ADR-021) + a native-`WebSocket`
transport singleton bridged into React via **`useSyncExternalStore`** (ADR-019: **TanStack Query and Zustand
are cut** — the gateway already IS the normalized projection + subscriber fan-out + reconnect-with-resume, so
a query/cache library would be a second store duplicating it across a drift-prone seam; a tiny
`useSyncExternalStore` shell store — *not* Zustand — holds the ephemeral UI chrome, ADR-022); **Tailwind v4**
(`@theme` tokens ported from the design workspace — ~90% mechanical per `fd-4` — `cva` variants,
`@custom-variant` dark, `tailwind-merge`); compound components per Kent Dodds and Tanner Linsley.

**Layered architecture — render strictly separated from logic (user mandate; ADR-012)**, following
Fowler/Qiu's *Modularizing React Applications*:
- **View** — humble/presentational components: pure functions of props, no fetching, no business logic;
  the *only* layer that renders. These are the reusable/shared/key components.
- **Hooks** — state, effects, and the bridge between view and domain (subscriptions, derived state).
- **Domain** — plain TypeScript (no React): entities, status/condition logic, transforms, validation;
  unit-tested **without rendering**. The **Strategy pattern** replaces scattered conditionals (and
  mirrors the per-harness backend strategies, §7).
- **Data-access / anti-corruption** — the WS client + typed gateways that adapt the wire `protocol`
  into domain types; nothing else touches raw wire shapes.

This is what makes **Storybook-first visual verification real**: every presentational component is built
and demoed in isolation (with the design's empty/loading/error/awaiting variants as stories) and
**visually verified before it is ever wired to live data or the daemon API** — keeping logic testable
headlessly and components trivially reusable.

Board-mandated design-fidelity additions:
- **Anti-slop is an enforceable contract, not prose (spec §1, 11 rules; ADR-008).** Green-reservation,
  seams-not-borders, no-bubbles, compressed-type, tinted-chip-only, casing law become **typed primitives
  + lint rules + visual regression** that make the wrong thing un-typeable or fail CI.
- **The "one surface, two faces" composer/dock is a modeled state machine**, not a named component: a
  shared `ComposerState` discriminated union (Live/Stopped/Awaiting + reach-mode), wired to the **same
  per-node run-state the health model owns**; "Stop removed, not disabled" and the altitude semantics
  fall out of the union (spec §9, §10, §18).
- **Desktop↔mobile = shared core + two runtime shells, NOT media-query reflow** (board resolved the
  fd-3/fd-4 contradiction; ADR-009). The `LayoutShell` boundary is drawn in **Phase 4**, so Phase 7 is
  *additive*, not a rewrite.
- **Empty / loading / error / reconnect / degraded are first-class** per-surface states (a state matrix
  is a Phase-5 acceptance criterion + Storybook story-states) — *not* deferred with onboarding.
- **Theme-token-purity and the Fantastical label-indirection layer are Phase-4 invariants** even if final
  values/strings defer. Accessible-behavior primitives (Radix vs React Aria vs hand-rolled) is a **real**
  Phase-4 decision (keyboard-first beyond ⌘K), not a footnote.

### 5.6 Backend language — **DECIDED: Rust (D1, confirmed by user)**
Chosen on the merits, evaluated **fresh, with no weight given to the discarded Rust attempt** (board
backend + architect concurred):

- **Recommended: Rust** (tokio + axum + rusqlite single-writer actor + a thin tmux-control-mode wrapper /
  portable-pty fallback + `ts-rs`). The rationale, corrected to be honest:
  1. CLAUDE.md mandates discriminated unions + exhaustive matching; Rust enums make illegal transitions
     in the **health/condition state machines compile errors** — reliability-by-construction, which is
     exactly the v1 failure mode's antidote.
  2. **Best-in-class long-lived-process + PTY supervision** (portable-pty proven in WezTerm).
  3. A shared-types crate can still feed daemon + Tauri core + TS UI via `ts-rs` — but **this synergy is
     partial**, since the standalone-service decision (§5.1) forecloses in-process embedding. *The Rust
     case stands on (1)+(2), not on Tauri synergy.*
  - **Honest costs:** slower compile loop; `tokio::select!` cancellation footguns; team Rust fluency is a
    real input.
- **Alternative: all-TypeScript (Bun + `ws` + `bun:sqlite`/better-sqlite3 + node-pty).** Wins on **one
  language across the whole stack** (the Tauri shell is Rust either way) and velocity; accepts single-loop
  concurrency, native-addon risk, and weaker process-supervision ergonomics.
- **Go: not recommended** (no sum types; fights the #1 typing rule).

> Your "ignore the Rust artifacts" instruction is honored: this rests on the typing mandate + PTY/process
> ergonomics, not on prior code — discarding the old Rust code never precluded the Rust *language*. The
> all-TypeScript alternative (Bun + node-pty) and Go (rejected: no sum types) are recorded in ADR-010 for
> provenance. **Decision: Rust.**

### 5.7 Personas & config remain the control plane
Personas stay **markdown** (system-prompt-layered). Config stays **NL hooks** routed at lifecycle
moments, never parsed. The engine reifies only **deterministic** orchestration (poll, round-counting,
ff-merge, escalation, health policy) as typed code (engine decides *mechanics*; agents decide *meaning*).

---

## 6. Domain model (authored up front; reconciles spec + v1)

Authored as **Phase 0's twin of the wire contract** (board BLOCKER): the contract is *derived* from it.

- **Entities:** Workspace → Project → Goal (Captain) → Bead (Engineer); plus ephemeral agents (Scouts,
  Board members, Reviewer, Conflict-resolver). Each carries a **run-state** (Idle/Working/Awaiting/Stalled/
  Dead) **and** a **domain status** (Building/Reviewing·Rn/Question/Blocked/Resolving/Pending/Paused/Done).
  The **legal run-state × domain-status matrix is enumerated** (board: that matrix is exactly where the v1
  stale/blocked/unanswered leaks lived).
- **Parametric supervised-worker protocol (ADR-004):** the engineer↔captain protocol *equals* the
  captain↔project protocol — modeled **once**, instantiated per tier (kills shotgun surgery on every
  protocol change).
- **Conditions as data-driven typed descriptors (ADR-003):** each of the 9 carries `{needs_you,
  auto_resolve_on, KIND label, routing}` consumed generically — adding one is data, not ~7 edits across
  emitter/projection/UI.
- **Lifecycle phases as data (ADR-005):** the 8-phase rail is a configurable data structure (spec §24
  says "configurable"), even though v1 instantiates the one default list.
- **The co-planning Architecture Board is a first-class, fully-designed state machine (board BLOCKER —
  it is novel, with no v1 prior art):** roster management, **one bounded critique round → Captain
  synthesis → present** (the 3b-hardened shape of "deliberate then present"), the feedback→re-spin loop,
  plan.md/plan.json companion artifacts (plan.json is the versioned value, plan.md its rendering),
  decision-points rail, the **`GateKind::Plan` withhold**, approve-by-version→internal decomposition. This
  is the riskiest *new* domain concept and gets dedicated modeling (see the canonical `co-planning-board` spec).
- **Review loop:** bounded rounds (default 3) → escalate; dev-review always-on, goal-review opt-in;
  the **orchestrator** judges pass/fail (not the reviewer). **Round counter is an authoritative column —
  at both tiers** (the bead round since Phase 2; the goal round lands with the goal-review gate, M2).
- **Branch topology:** goal branch off main; bead branches off goal; approved beads ff-merge; divergence
  rebases; a true conflict spawns the Conflict-resolver. **ff-merge is serialized** (a git-layer concern).
  Real git, real worktrees.
- **Autonomy & gates:** per-project posture + two binary gates + NL involvement + the non-bypassable hard
  safety net, enforced by the **engine** (never by a persona).

---

## 7. Reliability — the split health model (the v1 antidote)

> **Hard invariant (user mandate):** no session may ever silently become hung, zombie, stalled,
> orphaned, or left with an unanswered question. Every agent process is, at all times, in a *known typed
> state* with a *defined exit* from it. This is the product's reason to exist; it is engine-enforced and
> proven by tests that deterministically induce each failure mode (§8).

**Per-harness state strategies (ADR-013).** Each agentic CLI gets its own **Strategy** implementing the
observation + lifecycle contract — how *that* harness signals busy/idle/awaiting-input/done, answers
permission prompts, and reports cost — using its richest channel (Claude: hooks+transcript; others:
normalized capture + signatures). The engine consumes one uniform `LivenessFact`/`AgentObservation`
union regardless, so **health policy is harness-agnostic while detection is harness-precise.**

**tmux lifecycle management (ADR-013).** A pane has one explicit typed lifecycle — spawn → live →
idle/awaiting → stalled → respawn → dead → reaped — with a **watchdog/heartbeat per pane**,
**orphan/zombie reaping** (no leaked panes or child processes survive a goal teardown; orphans from a
prior run are detected and reconciled on the boot sequence, §5.2), and `remain-on-exit` + `pane_dead`
so a crashed agent is never mistaken for a live one.

Its own early t-spec. **Two contexts, cleanly separated (board: Fowler + Hickey + spec §28):**

1. **Supervision emits raw, typed `LivenessFact`s only** — pane-output delta (`window_activity`), hook/
   transcript "turn done", awaiting-input detected, pane dead (+ exit status), heartbeat tick. The
   supervisor **never** says "Stalled."
2. **The engine's `HealthPolicy` folds facts + per-project timeouts into domain health** — Working ↔
   Idle/Awaiting; → **Stalled** (stall timeout; raises red at Hub/sidebar/card); → **auto-respawn** in the
   existing worktree (restart timeout; surfaced quietly in-stream); respawn-failed → **Dead** (escalate,
   never auto-teardown — uncommitted work); over-cap dispatch → **Capacity** (FYI).

- **Unanswered-question safety:** any `QUESTION`/`BLOCKED`/`ESCALATION` always reaches the Inbox and
  always counts toward "Needs you" even when read (read ≠ resolved; spec §12/§26).
- **Daemon self-resilience** (distinct from agent health; §5.2): restart/reconcile boot sequence, durable
  liveness rebuild, per-agent fault isolation.
- **Determinism:** every transition is reproducible against `fake-agent` with **virtualized time** — no
  real waiting to test stall/restart/dead.

---

## 8. Testing pyramid & harness (stood up FIRST)

Khorikov classical school; **real collaborators** (real tmux on a private socket, real git in temp repos,
real SQLite); mock only true externals. Shape ≈ Unit 35% · **Integration 40%** · Contract 5% · Component
15% · E2E 5%.

- **`fake-agent` (keystone), held to a real-CLI fidelity bar (board):** launched through the **same
  adapter path** as a real harness; a JSONL/`.cast` script drives it to render an **alternate-screen TUI**,
  emit/skip **bracketed-paste (`?2004h`)**, show **ticking counters/spinners** (to prove the idle
  detector doesn't churn), raise **per-harness permission menus**, go Idle, **hang**, **crash**, ring
  **BEL**, and (for the Claude profile) emit **hooks + transcript JSONL** — so the supervisor cannot
  distinguish it from the real CLI and the v1 failure modes are reproduced deterministically.
- **Adapter behavioral-contract suite:** every harness adapter passes one checklist against `fake-agent`.
- **Contract tests:** wire schema is the single source of truth; **drift gate + round-trip + `never`-
  default** tests.
- **The engine (pure fold) gets exhaustive table-driven tests** — approval/escalation/YOLO policy
  (safety-net invariant, spec §25), condition emit/resolve, review rounds — with **zero I/O**.
- **Component:** Vitest browser mode + RTL + **Storybook + axe**; **the FE dev loop runs against the
  `fake-agent` behavioral simulator, not a happy-path stub** (board: prevents design/UX drift), and
  exercises empty/loading/error/reconnect/degraded story-states.
- **E2E:** **Playwright against the real localhost web build** + real daemon + `fake-agent` fleet (all
  OSes). Native-shell e2e (`tauri-webdriver`/WebdriverIO) + the agent web-browser skill = nightly,
  non-blocking visual-conformance lane.
- **Real-`claude` smoke:** tiny, gated (`ORC_REAL_AGENT_SMOKE=1`), non-CI-blocking; loose structural
  asserts; recorded transcript fixtures for `fake-agent --replay` (VCR pattern).
- **No sleeps** anywhere — `wait_until` + frame-stability + hard timeouts; zero retries on L1–L3.

The harness, fixtures, `fake-agent`, and the drift gate are **Phase-0 deliverables**.

---

## 9. Repository & workspace structure (clean, no `v2`)

```
orc/
├─ daemon/                 # the orc daemon (Rust crate workspace, OR a TS package if all-TS)
│   ├─ supervisor/         # EFFECTS: tmux server, panes, adapters, write path, liveness facts
│   ├─ engine/             # PURE FOLD: lifecycle, gates, conditions, health policy, review loop
│   ├─ store/              # SQLite write model + activity/outbox log + projections
│   ├─ cost/               # cost bounded context (telemetry ingest, rollups, availability union)
│   └─ api/                # WS/HTTP server, multi-client fan-out, backpressure, auth handshake
├─ protocol/               # single-source-of-truth wire schema + generated TS (ts-rs) / shared TS
├─ app/                    # React SPA (TanStack + Tailwind v4); shared core + two layout shells
│   ├─ design-system/  shell/  surfaces/  components/  ws-client/  layout-shells/
├─ shell-native/           # Tauri 2 project (wraps app/, packaging, OS integration)
├─ personas/               # markdown personas (control plane)
├─ harness/                # fake-agent, fixtures, behavioral-contract suite, helpers
├─ e2e/                    # Playwright (web build) + nightly native-shell lane
└─ docs/                   # this plan, t-specs, ADRs, architecture
```

**Clean-slate bootstrap (Phase 0) deletes every v1 artifact (§1.1):** the bash CLI (`packages/cli`),
slash-command docs (`packages/commands`), v1 personas (`packages/personas` → replaced by the new
`personas/`), the empty `packages/{api,core,hub,ui,web,tui,desktop-mobile,shared-types}` stubs, the v1
`config.toml`/`config.local.toml` schema, the v1 `docs/*` (rewritten for the new architecture), the
`.windsurf`/legacy command dirs, and the parked `recovery/orcd-prior-rewrite` branch (deleted on your
word). `README.md`, `CLAUDE.md`, and `migrations/` are **rewritten**, not annotated. After cutover the
`no-v1-survivors` CI/grep gate (ADR-014) fails the build if any retired path, the bash CLI, a `packages/*`
stub, or a `v2`-named artifact still exists. The old code remains only in **git history** — never in the
tree. The prior Rust rewrite is **not consulted** (user decision) and does not inform any choice here.

---

## 10. The phase sequence

No time component. Ordered by dependency and risk; backend and frontend run as **parallel streams** after
a shared foundation. Each phase → one reviewed t-spec → OpenSpec proposal(s). Every phase entry below
names **what its t-spec must nail** (the board's deferred-detail concerns).

> **Direct-cutover rule — every phase (§1.1):** a phase that replaces a v1 capability **deletes the v1
> code, docs, and config it supersedes in the same change** — no parallel paths, no compat shims, no dead
> code. Each phase's "done" includes that the area it touched leaves **no v1 survivor**.

```
   ┌────────────────────────────── Phase 0 ──────────────────────────────┐
   │ Foundations · DOMAIN MODEL ⇒ wire contract · test harness +          │
   │ fake-agent · multi-client/backpressure/auth · walking skeleton ·     │
   │ resolve D1/D4/D6 · ADR register                                       │
   └───────────────┬──────────────────────────────────┬───────────────────┘
                   │                                  │
        ── BACKEND STREAM ──                ── FRONTEND STREAM (responsive desktop+mobile) ──
        P1 Supervision substrate            P4 Design system + responsive shell (both LayoutShells) + WS client
        P2 State engine + domain            P5 Operator surfaces — built responsively (desktop + mobile)
        P3 Orchestration + cost
                   │                                  │
                   └───────────────┬──────────────────┘
                     P6 Integration & E2E hardening
                     P7 Native mobile packaging (Tauri-mobile spike) + gesture/safe-area polish
                     P8 Packaging · distribution · perf · deferred polish
```

**Phase 0 — Foundations, domain model, wire contract, test harness, walking skeleton.** *(gates all)*
Monorepo + toolchains; **author the domain/orchestration model (§6) FIRST, then derive the wire
contract** + codegen + drift/round-trip gates; the test harness (real tmux/git/sqlite fixtures), the
`fake-agent` simulator at the fidelity bar, the engine pure-fold test scaffold; the **multi-client +
backpressure + auth** wire/security spec; a **walking skeleton** threading every layer (daemon boots →
reconcile → WS up → UI connects → one idempotent command round-trips → one `fake-agent` launches in tmux
and streams to the UI), tested at each level. (D1/D4/D6 already resolved with the user — §13.)
**Clean-slate bootstrap: delete ALL v1 artifacts (bash CLI, command/persona/stub packages, v1 docs +
config; rewrite README/CLAUDE.md/migrations) and stand up the `no-v1-survivors` gate (§1.1, §9).**
**Seed the ADR register.** *t-spec must nail:* the run-state×status matrix, the condition
descriptors, the parametric worker protocol, the board state machine, ids/sequence/clock/idempotency.

**Phase 1 — Supervision substrate (backend, highest-risk → proven early).** Private tmux server; pane
lifecycle; interactive launch (no `-p`); the readiness-gated single-writer journaled **write path** +
**per-harness permission answering**; the inverted **observation** model + per-harness fidelity matrix +
durable `pipe-pane`; harness adapters behind the orchestration-shaped trait + **behavioral contract
suite**; **daemon resilience** (restart/reconcile/boot-sequence/fault-isolation). Tested entirely on
`fake-agent`. *t-spec must nail:* per-harness ready/awaiting/hung signatures + normalization regions,
permission grammars, paste-size limits + submit keys, bracketed-paste verification per harness, restart
write-idempotency.

**Phase 2 — State engine + domain (backend).** CQRS-lite write model + activity/outbox log in SQLite;
the typed domain (entities, run-state×status, the 9 conditions as descriptors, phases-as-data); git
worktree/branch topology + **serialized ff-merge** against real git; condition emit/resolve with the
binding key; the **work-items-in-SQLite** `WorkTracking` impl (dep graph + `ready`). *t-spec must nail:*
authoritative columns (round counter, condition state), synchronous read-after-write projections,
migration tool for write + read models, backup/integrity/boot, multi-project `project_id` isolation.

**Phase 3 — Orchestration engine + cost (backend).** The pure-fold engine: investigate/plan(board)/
decompose/dispatch/setup/build/review/deliver; bounded review loop; gates + non-bypassable safety net;
conflict-resolver; persona layering; the **`cost/` bounded context** (telemetry ingest Claude-first,
availability union, restart-idempotent FK rollups, budgets→pause/escalate). *t-spec must nail:* the
table-driven policy suite; the deterministic phase transitions; cost grain + idempotency key.
*Post-3a execution wave (OpenSpec is the canonical record):* `complete-live-execution-path` ✓ →
`wire-agent-domain-signals` ✓ ∥ `add-config-resolution` ✓ (= **M1**, the headless golden path, green) →
`add-goal-review-gate` ✓ (M2 — the GOAL_REVIEW involve gate + **durable gates-as-data** (`withheld` via the
seam) + the durable goal round + the live goal-tier verdict binding) → **`add-restart-and-resume-
continuity`** ✓ (boot **hydrates** the orchestration state from the durable record — consuming M2's
gate/round records, hence the ordering — and reconciles it with the live fleet so a mid-goal restart
continues the goal; per-`(project, topic)` WS resume completes the deployed wire-protocol requirement for
every project) → **3b (board) ✓ ∥ 3c (cost) ✓** — the LAST backend changes before Phase 4, **both archived**; the two
forks (3b's plan→fold seam + cap accounting) were resolved by a multi-persona architecture-board
deliberation (ADR-015). 3b's PLAN gate = a `GateKind::Plan` withhold on M2's gates-as-data (the Captain
synthesizes a versioned `plan.json` the fold holds; approve-by-version → edge decomposition); 3c's
budget-pause = an open `ESCALATION{cause:Budget}` circuit-breaker `ready()` consults, **not** a
`GateKind` (autonomous release; the deployed no-op fixed). **Backend complete → Phase 4 (frontend).**

**Phase 4 — Design system + shell + WS client (frontend).** Tailwind v4 `@theme` + `cva` port; the
**enforceable anti-slop primitives** + lint/visual gates; component primitives (status atoms, terminal
stream block, **the modeled ComposerState machine**, cards, lifecycle rail, the **dependency-graph layout
spike**); the 3-zone shell + navigation (sidebar/breadcrumb/drill/⌘K); the **responsive `LayoutShell`
boundary** — BOTH the desktop (sidebar + dock + multi-pane) and mobile (bottom-tabs + conversation-bar/
sheet + stacked/segmented) shells over one shared core, **selected by breakpoint from day one** (mobile
is responsive-first, not deferred); the **layered render/logic separation + Storybook-first** workflow
(§5.5); the WS→`useSyncExternalStore` gateway bridge **with reconnect/resume** (ADR-019 — no
TanStack-Query cache; the daemon-side per-`(project, topic)` resume cursors are a Phase-3-wave predecessor —
`add-restart-and-resume-continuity` — Phase 4 only consumes them); Storybook/axe/RTL.
Runs against the **`fake-agent`-driven daemon**, not a stub. *t-spec must nail:* the DAG layout algorithm
acceptance criteria, the a11y-primitive decision, theme-token purity + Fantastical label indirection.

**Phase 5 — Operator surfaces, responsive desktop + mobile (frontend).** Hub, Inbox, Project, New-goal,
Goal/Captain (lifecycle rail + co-planning board + bead bento ⇄ dependency graph), Session (Engineer/
Reviewer/Conflict-resolver/Split↔segmented), ⌘K, the four Settings pages — each built **responsively for
desktop and mobile** against both LayoutShells, **presentational-first in Storybook then wired** to real
projections + commands, with **empty/loading/error/reconnect/degraded as acceptance-gating states**.
Per-surface Playwright e2e at desktop and mobile viewports.

**Phase 6 — Integration & E2E hardening.** Full backend↔frontend join over the real wire; golden-path
Playwright journeys (create→co-plan→dispatch→build→review→deliver; question/blocked/escalation;
stall→restart→dead); multi-agent fleet performance + backpressure under load; **real-CLI launch-fidelity
completion** — adapters apply **`LaunchKnobs.template`** (the user's custom launch command template,
carried + seeded since `config-resolution` but not yet applied; recorded in that change's knob audit).

**Phase 7 — Native mobile packaging + polish.** Because the mobile *layout* ships responsively from
P4–P5, this phase is the **native-platform** work, not "build mobile": the Tauri-mobile (iOS/Android)
go/no-go spike + packaging, mobile gesture/safe-area/haptics polish, and PWA fallback. **Remote/network-
exposed mobile is explicitly out of v1 scope (D4)** — the companion targets a local/desktop-reachable
daemon; secured remote (`wss://` + auth) is a deferred post-v1 item, not built now.

**Phase 8 — Packaging, distribution, perf, deferred polish.** Tauri desktop packaging + the launchd
daemon service; notarization; auto-update; perf passes; then the spec's explicit deferrals (light theme,
onboarding/first-run, tablet breakpoint, inline plan decision-anchors, Fantastical full string map).
Two **backend scaling/protocol-hardening items** are homed here (closed-as-homeless pass): (1)
**activity-log retention/compaction** — the append-only `activity_log`/outbox grows unbounded and boot
hydration is O(full-history); a retention/compaction policy (owner: store) caps it without breaking the
War-Log audit trail. (2) **wire `Seq` u32→u64 widening** — the persisted sequence is i64 but the wire
`Seq` is u32 (~4.3B/pair headroom); widen the wire type (owner: protocol) under the drift gate, with an
interim saturation/wrap guard until then.

---

## 11. Cross-cutting concerns
- **Security / network exposure:** WS binds `127.0.0.1` with an origin/token handshake; Tauri CSP allows
  only `ws://127.0.0.1:*`; YOLO maps to per-harness auto-accept flags but the hard safety net is
  non-bypassable. **Remote/network-exposed mobile is OUT of v1 scope (D4):** the daemon stays
  localhost-trust; a network-exposed mode (auth + `wss://`/tunnel) is a deliberately deferred post-v1
  item, so v1 carries no RCE-by-design surface.
- **Backpressure:** control-mode pause/continue + bounded per-client UI buffers; never let a chatty agent
  fleet overwhelm a slow client.
- **Observability:** structured daemon logs + the activity log as the audit trail (War Log).
- **Distribution:** one bundled binary + native shell; launchd-managed daemon.

## 12. Resolved-by-board (was open) — override at review
- **Storage shape:** CQRS-lite + activity/outbox + authoritative columns (not full ES). [ADR-001]
- **Work-tracking:** absorb into SQLite behind a `WorkTracking` trait; drop Dolt. [ADR-002]
- **Desktop↔mobile:** shared core + two runtime shells; `LayoutShell` boundary in Phase 4. [ADR-009]
- **Health model:** split into supervision liveness-facts vs engine health-policy. [ADR-006]
- **Observation:** structured-data-as-substrate, screen-scrape-as-fallback, per-harness fidelity matrix.

## 13. Decisions — RESOLVED with the user
- **D1 — Backend language:** ✅ **Rust** (§5.6, ADR-010).
- **D4 — Mobile scope:** ✅ remote/network-exposed mobile **out of v1 scope** (no RCE surface); the **UI
  is built mobile-responsive from day one** — responsive shared-core + two LayoutShells across P4–P5;
  native packaging is Phase 7 (§5.5, §10).
- **D6 — Deferral set:** ✅ confirmed — light theme, onboarding/first-run, tablet breakpoint, inline plan
  decision-anchors stay Phase 8. (**Empty/loading/error/reconnect states do NOT defer** — Phase 5.)
- **D5 (minor) — Accessible-behavior primitive:** Radix vs React Aria vs hand-rolled — settled in the
  Phase-4 t-spec.
- §12 board resolutions and the §6 domain model: user **aligned**; no overrides.

## 14. Status: cleared to decompose
All review decisions (D1/D4/D6, §12 resolutions, §6 domain model) are settled with the user, plus two
elevated mandates: layered render/logic separation + Storybook-first (§5.5, ADR-012) and the
zero-problematic-state invariant (§7, ADR-013). Next action: decompose this plan into per-phase t-specs
(Phase 0–8), each reviewed before becoming an OpenSpec proposal (§16).

## 15. Naming
No `v2` anywhere. Working names: daemon `orcd`; wire schema `protocol`; app `app`; native shell
`shell-native`. Product vocabulary recycles proven v1 + design-spec terms. `v2-specs/` is a temporary
planning home (renamable on request); it names no shipped artifact.

## 16. What happens next
1. ✅ **Plan reviewed and vetted** (decisions in §13). 2. I decompose into **per-phase t-specs** (one per
Phase 0–8), each of which **you review** with feedback before finalizing. 3. Approved t-specs become
**OpenSpec change proposals**. 4. Implementation proceeds in **parallel work streams** per the proposals.

## 17. Appendix — Architecture Decision Records (to be authored in Phase 0)
ADR-001 CQRS-lite vs full event sourcing (+ adoption triggers) · ADR-002 work-tracking in SQLite vs Dolt ·
ADR-003 conditions as data-driven descriptors · ADR-004 parametric supervised-worker protocol ·
ADR-005 lifecycle phases as data · ADR-006 supervision liveness-facts vs engine health-policy ·
ADR-007 cost as a bounded context · ADR-008 anti-slop as enforceable typed primitives ·
ADR-009 shared-core + two responsive shells (mobile-responsive from P4) · ADR-010 backend language =
**Rust** (records D1 + the all-TS/Go alternatives) · ADR-011 wire reconnect/resume + per-topic monotonic
sequence + projection versioning · ADR-012 layered React: render/logic separation (view/hooks/domain/
gateway) + Storybook-first verification · ADR-013 per-harness state strategies + tmux lifecycle/reaper
(the zero-problematic-state invariant) · ADR-014 direct-cutover discipline + the `no-v1-survivors` CI gate
(no deprecated code/modules/dirs/docs survive; delete-in-the-same-change).

## 18. Appendix — Review board & resolutions
Adversarial board: lead architect, senior DX/UX/UI, principal backend + data, principal CLI/tmux, Martin
Fowler, Rich Hickey (raw critiques removed once integrated; this resolution trace is the durable record).
Unanimous verdict: **right
direction, fix the over-asserted storage model, invert the observation hierarchy, model the domain up
front, and pull resilience/correctness boundaries forward.** Each convergent finding is integrated above:
observation inversion (§4.1, §5.2) · CQRS-lite + authoritative columns (§5.3, ADR-001) · engine-as-pure-
fold + one-way deps (§3, §5.1) · health split (§7, ADR-006) · identity-in-log (§5.2) · Beads→SQLite
(§5.3, ADR-002) · domain-model-before-wire + board state machine (§6) · daemon resilience + write-path +
permission answering (§5.2, Phase 1) · multi-client/backpressure/auth (§5.4, §11) · cost context (§5.3,
ADR-007) · design enforcement + composer state machine + shared-core/two-shell + first-class empty/error
states (§5.5) · conditions-as-data / parametric recursion / phases-as-data (§6) · wire round-trip tests +
resume cursor + idempotency (§5.4) · corrected Rust rationale (§5.6). The board's one rejected suggestion
— survey the parked prior Rust rewrite — conflicts with your explicit greenfield directive and was
deliberately not actioned.

## 19. Appendix — research inputs
See [`notes/README.md`](notes/README.md) for the indexed evidence base (11 research notes).
