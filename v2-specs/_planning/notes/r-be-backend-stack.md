# Research — Backend Orchestration Daemon Stack

> **Question.** What technology should the Orc backend orchestration daemon (`orcd`) be written in?
> **Date.** 2026-06-09. **Evaluation stance.** Fresh, no-incumbent-bias. The prior abandoned attempt used Rust; that history carries **zero weight** here. Judged purely on merits for this problem.
> **Candidates.** (a) Rust — tokio + axum/tower + rusqlite/sqlx + portable-pty + ts-rs/typeshare. (b) Go — goroutines + chi/net-http + coder/websocket + go-sqlite3/sqlc + creack/pty. (c) Node/TS or Bun — ws + better-sqlite3/bun:sqlite + node-pty.

---

## 1. The problem, restated as engineering constraints

The daemon is a **local-first, single-machine supervisor**. From the design spec (`v2-specs/Orc Design Specification.md`) and the CLAUDE.md architecture, its hard requirements are:

1. **Supervise MANY long-lived interactive agent CLIs** (Claude Code, OpenCode, Codex, Gemini) wrapped in **tmux**, each in an isolated git worktree. Drive them (inject keys) and read them (PTY byte stream / tmux capture).
2. **Persist state in SQLite**, modeled as commands → events → read-model projections (event-sourcing-ish), or a justified simpler alternative.
3. **Push live updates** to a Tauri + React + TS UI over **WebSocket**, plus serve request/response. The UI renders a live interleaved terminal+conversation stream (§9, §18) — so the daemon is a **byte-stream relay**, not just a JSON API.
4. **Robustly detect stale / blocked / dead / unanswered agents** — explicitly the #1 reliability goal and the **v1 failure mode**. Spec §28 makes this *orchestrator-owned* (stall timeout → mark stalled; restart timeout → respawn in existing worktree; dead = unrecoverable, never auto-torn-down).
5. **Integrate git** (worktrees, diffs) and **work-tracking** (currently Beads/Dolt).
6. Runs **locally on macOS primarily**, alongside a **Tauri** app (whose core is Rust).

**Critical architectural observation.** Two of these dominate the language choice and pull in *opposite* directions:

- The **wire protocol is a discriminated-union firehose.** Nine condition types (§26), lifecycle phases (§24), composer states (§10), worker health states (§28), command/event/projection types. Both ends must narrow exhaustively. CLAUDE.md mandates this: "Mirror discriminated unions across the wire (Rust `#[serde(tag=…)]` ↔ TS union on the same tag) so both sides narrow exhaustively." This is a **type-system problem** that favors Rust and TS, and actively punishes Go.
- The **frontend is TypeScript.** A single shared type system end-to-end (option c) is genuinely attractive and would be the deciding factor *if the daemon's work were I/O-light glue*. It is not — it is process supervision + a byte relay + a state engine.

---

## 2. Dimension-by-dimension comparison

### 2.1 Concurrency model for many supervised child processes

| | Rust (tokio) | Go (goroutines) | Node/Bun |
|---|---|---|---|
| Primitive | async tasks on a work-stealing runtime | goroutines + channels | single event loop + libuv threadpool |
| Per-child cost | task + a few FDs | goroutine (~2–8KB stack) + FDs | event-loop handle |
| Mental model | `select!` over PTY read / stdin / timer / shutdown per child; structured-concurrency via `JoinSet`/`tokio::select!` | one goroutine per read pump, `select` over channels; the *canonical* fit for "N blocking readers" | every PTY read is a callback/async iterator; CPU-bound parsing blocks the loop |

**Verdict.** Go's goroutine-per-reader model is the textbook ergonomic fit for "supervise N processes, each with a blocking read loop" — this is Go's home turf. Rust/tokio is equally capable and arguably *safer* (the borrow checker + `Send`/`Sync` make data races on shared supervisor state a compile error), but more ceremony. Node/Bun is the weakest: a single event loop means a runaway ANSI-parse or a synchronous SQLite call can stall *all* agents' relays; you fight the loop rather than ride it. For tens-to-low-hundreds of agents on one machine, all three *work*; Go is most natural, Rust is most defensible, Node is the riskiest under load.

**Edge:** Go (ergonomics) ≈ Rust (safety) > Node.

### 2.2 PTY / tmux ergonomics

The spec says agents are **wrapped in tmux**. That reframes the problem: the daemon's primary lever is **tmux control mode (`-CC`)** — a line-oriented text protocol where tmux emits `%output`, `%window-add`, `%layout-change`, etc., and accepts commands on stdin ([tmux Control Mode wiki](https://github.com/tmux/tmux/wiki/Control-Mode)). A *single* PTY to one `tmux -CC` process multiplexes every pane. Raw per-agent PTY spawning (`portable-pty`/`creack/pty`/`node-pty`) is the fallback / direct-attach path, not the main one.

- **tmux control mode** is language-agnostic: any language that can spawn a process and read/write a pipe can drive it. The work is *parsing the control protocol* and *managing layout state* — again a discriminated-union parsing problem (favors Rust/TS).
- **Raw PTY libs:**
  - **Rust `portable-pty`** (part of [WezTerm](https://deepwiki.com/wezterm/wezterm/4.5-pty-and-process-management)) is **battle-tested in a shipping production terminal emulator**, cross-platform (Unix + Windows ConPTY), supports spawn/read/write/resize/lifecycle. Strongest of the three. ([docs.rs](https://docs.rs/portable-pty))
  - **Go `creack/pty`** is the de-facto standard, widely used, but its README explicitly warns the *examples* are not production-grade — you write your own supervision wrapper (normal for Go). Unix-focused; Windows is weaker. ([github](https://github.com/creack/pty))
  - **Node `node-pty`** (Microsoft, powers VS Code) is capable **but a native-addon maintenance hazard**: recurring prebuild/ABI breakage across Node/Electron versions, open issues into 2025–2026, N-API rebuild pain. ([npm](https://www.npmjs.com/package/node-pty), [issue #728](https://github.com/microsoft/node-pty/issues/728)). Bun's node-pty compatibility is additionally uneven.

**Edge:** Rust (portable-pty is the gold standard) > Go (solid, DIY supervision) > Node (works but native-addon fragility; Bun worse).

### 2.3 SQLite driver maturity (WAL, concurrency)

The correct SQLite concurrency model for *every* language is identical and non-negotiable: **WAL mode + `synchronous=NORMAL`, one writer, many readers** ([SQLite forum](https://www.sqliteforum.com/p/event-sourcing-with-sqlite), [shivekkhurana](https://shivekkhurana.com/blog/sqlite-in-production/)). SQLite serializes writes itself; the app's job is to not fight it (single writer connection / writer actor; a read pool).

> **Correction of a common myth:** a search summary claimed rusqlite "can corrupt the DB on concurrent writes." **False.** SQLite + WAL safely serializes writers; rusqlite is simply *synchronous* (no async), so you pair it with a dedicated writer thread/connection or a pool — a pattern, not a defect.

| | Driver(s) | Notes |
|---|---|---|
| Rust | **rusqlite** (sync, thin libsqlite3 binding, extremely mature) or **sqlx** (async, compile-time-checked queries) | For a local event store the **single-writer-actor + rusqlite** pattern is ideal: append events on one thread, project on read connections. sqlx adds compile-time query verification but async-over-SQLite is mostly ceremony (SQLite is sync I/O). Both excellent. ([sqlx](https://github.com/launchbadge/sqlx)) |
| Go | **mattn/go-sqlite3** (cgo, fastest, full-featured) or **modernc.org/sqlite** (pure-Go, no cgo, easy cross-compile, slightly slower) | Mature. cgo vs pure-Go is a real tradeoff: cgo complicates cross-compile but is faster; modernc trades speed for build simplicity. `sqlc` gives typed query codegen. ([cvilsmeier bench](https://github.com/cvilsmeier/go-sqlite-bench)) |
| Node/Bun | **better-sqlite3** (sync, the Node standard) or **bun:sqlite** (built-in, ~3–6× faster than better-sqlite3 in Bun's benches by avoiding N-API marshaling) | better-sqlite3 is a native addon (same prebuild class of pain as node-pty, though more stable). bun:sqlite is excellent **but locks you to Bun**. Both sync APIs (correct for SQLite). ([Bun docs](https://bun.com/docs/runtime/sqlite), [bench discussion](https://github.com/WiseLibs/better-sqlite3/discussions/1057)) |

**Edge:** Roughly **even on capability** — all three have mature, correct SQLite stories. Rust (rusqlite) and Bun (bun:sqlite) are the cleanest (no separate native-addon build step). Tiebreak goes to whichever language wins elsewhere.

### 2.4 WebSocket server maturity

- **Rust:** `axum` (on tokio/hyper, by the tokio team) has first-class WS support via `axum::extract::ws`; `tower` gives composable middleware. Mature, widely deployed; the main critique is docs spread across crates ([Aarambh 2026](https://aarambhdevhub.medium.com/rust-web-frameworks-in-2026-axum-vs-actix-web-vs-rocket-vs-warp-vs-salvo-which-one-should-you-2db3792c79a2)). For a **localhost single-origin** daemon, WS needs are modest (one client, the Tauri webview).
- **Go:** `coder/websocket` (formerly nhooyr) is the modern, idiomatic, context-aware choice; std `net/http` + `chi` for routing. Very mature, minimal. ([websocket.org](https://websocket.org/guides/languages/go/))
- **Node/Bun:** `ws` is the most battle-tested WS library in existence (everyone uses it). Bun has a built-in high-performance WS server. Maximum maturity here.

**Edge:** All three are more than adequate for a single-client localhost socket. Node/Bun nominally most mature, but the requirement is so light that this dimension is **near-neutral**. Slight edge Node by raw maturity; irrelevant in practice.

### 2.5 Type-safety & shared wire types staying in sync with the TS frontend

**This is the most decisive dimension**, because the protocol is discriminated-unions-everywhere and CLAUDE.md demands exhaustive cross-wire narrowing.

- **Rust → TS:** `ts-rs` (1.8k★, v12 released **Jan 2026**, actively maintained) derives TS from Rust types with **full serde-attribute support** including `tag` / `content` — i.e. Rust internally/adjacently-tagged enums become **proper TS discriminated unions** that narrow on the tag. `typeshare` (1Password) is the alternative. Rust's `enum` is a *real sum type*; the discriminated union is the **native, idiomatic** representation on both sides. One source of truth, codegen on build, both ends `match`/`switch` exhaustively with a `never` default. ([ts-rs](https://github.com/Aleph-Alpha/ts-rs), [ts-rs wiki](https://github.com/Aleph-Alpha/ts-rs/wiki/Deriving-the-TS-trait))
- **Node/TS or Bun → TS:** **The types are literally the same types.** One `@orc/shared-types` package imported by daemon and frontend. Zero codegen, zero drift, zod at the boundary. This is the **theoretical maximum** of type-sharing and the single strongest argument for option (c).
- **Go → TS:** **The weak link.** Go has **no native sum/union type.** Modeling a discriminated union requires interfaces + sealed types + **manual two-pass JSON parsing** (decode the tag, then re-decode into the concrete struct) ([Daniel Schmidt](https://danielmschmidt.de/posts/2024-07-22-discriminated-union-pattern-in-go/)). Generators (`tygo`) handle const-enums and structs but **do not cleanly produce tagged unions** from idiomatic Go; you hand-roll the discrimination. The whole project's #1 engineering principle (strongest typing, discriminated unions across the wire) is **fought, not supported,** by Go.

**Edge:** **Node/Bun (same types, zero drift) ≈ Rust (native sum types + mature codegen) >> Go (no sum types; manual, drift-prone).** Go is materially disadvantaged here, and this is a stated core principle, not a nice-to-have.

### 2.6 Testability with REAL collaborators (real tmux / git / sqlite)

CLAUDE.md mandates the Khorikov classical school: real collaborators, mock only true out-of-process externals you don't control. tmux/git/sqlite are all **real binaries/files** — every candidate shells out or links the same way, so behavior tests look similar across languages.

- **Go:** famously fast, no-ceremony test tooling; `testing` + table tests; spawning real `tmux`/`git` in a temp dir is trivial. Best-in-class *iteration speed*.
- **Rust:** `cargo test` + `assert_cmd`/`tempfile`; real-collaborator integration tests are straightforward; compile times are the tax on iteration speed.
- **Node/Bun:** `vitest`/`bun test` are fast and ergonomic; spawning real tmux/git is easy. Bun's built-in runner is very fast.

**Edge:** Go and Bun fastest to iterate; Rust strong but slower compile loop. **Near-even**, slight edge to Go/Bun on iteration speed.

### 2.7 Performance / footprint for a local daemon

- **Rust:** smallest steady-state RAM, no GC pauses, single static-ish binary (~5–15MB), lowest idle CPU. Ideal for an always-on background daemon that must be invisible. **Best.**
- **Go:** single static binary, low footprint, GC is fine at this scale, fast startup. **Very good** (modernc build is larger; cgo build needs a C toolchain).
- **Node:** needs the Node runtime bundled (~tens of MB) or a sidecar pkg; higher idle RAM; native addons (node-pty, better-sqlite3) reintroduce per-platform binary builds — undercutting the "one language" simplicity. **Bun** is a single fast binary and much better here than Node, but you adopt a younger runtime.

**Edge:** Rust > Go > Bun > Node.

### 2.8 Ecosystem maturity & developer "lovability"

- **Rust:** crates for everything needed are first-tier (tokio, axum, rusqlite/sqlx, portable-pty, serde, ts-rs). Lovability is high *once past the borrow-checker tax*; the type system is a joy for state machines and protocols (exactly this domain). Compile times and async learning curve are the cost.
- **Go:** maximally pragmatic, fast to write, easy to onboard, boring-in-a-good-way. The lovability ceiling is capped by `if err != nil`, the absence of sum types, and `interface{}` escape hatches that fight the "strongest typing" principle.
- **Node/Bun:** largest ecosystem, fastest prototyping, the team already writes TS for the frontend (one mental model). Bun is delightful but younger/less proven for a long-lived supervisory daemon; native-addon supply chain is the soft underbelly.

**Edge:** subjective; Rust and TS both "lovable" for different reasons; Go is "respectable." For *this* protocol-heavy, state-machine-heavy domain, Rust's type system is the most *fit-for-purpose* lovability.

### 2.9 Synergy with the Tauri app (Tauri core is Rust)

This is the dimension most prone to **superficial reasoning**, so judge it carefully.

- **The superficial argument:** "Tauri is Rust, so the daemon should be Rust." By itself this is weak — a sidecar communicates over a socket regardless of language; the Tauri shell doesn't care what the sidecar is written in.
- **The *real* synergy, however, is substantial and specific to this project:**
  1. **One shared-types crate, consumed three ways.** Rust daemon + Rust Tauri core both `use orc_types::*`; the same crate emits TS via `ts-rs` for the React frontend. **A single source of truth feeds the daemon, the Tauri Rust core, and the TS UI** — Go/Node can only feed two of the three (and Node can't feed the Tauri Rust core at all).
  2. **Collapsible boundary.** If Orc later wants to *embed* the daemon directly in the Tauri process (no separate sidecar) for the simplest single-binary deployment the spec calls for ("single-binary web app", §1), a Rust daemon can become a Tauri-managed `tokio` task / in-process module with **zero rewrite**. A Go or Node daemon is *permanently* a separate process. This is a genuine architectural option only Rust preserves.
  3. **Shared toolchain/build/CI** with the Tauri core (one `cargo`, one dependency set, shared error/serde conventions).

  This is **real, not superficial** — but note it is contingent on actually wanting (1)/(2). If the daemon will *always* be a fully independent service with only a JSON/WS contract, the synergy shrinks toward superficial.

**Edge:** **Rust**, decisively, *for this project specifically* (single-binary spec + Tauri-Rust core + tri-consumer shared types).

---

## 3. Comparison matrix

Weights reflect the stated priorities (#1 = reliability/health detection; strong typing is a core principle; single-binary local daemon).

| Dimension (weight) | Rust | Go | Node/Bun |
|---|:--:|:--:|:--:|
| Concurrency for N supervised procs (H) | ●●●● | ●●●●● | ●●● |
| PTY / tmux ergonomics (H) | ●●●●● | ●●●● | ●●● |
| SQLite maturity (WAL/concurrency) (M) | ●●●●● | ●●●● | ●●●●(Bun ●●●●●) |
| WebSocket server maturity (L) | ●●●● | ●●●● | ●●●●● |
| Shared wire types / discriminated unions (H, core principle) | ●●●●● | ●● | ●●●●● |
| Testability w/ real collaborators (M) | ●●●● | ●●●●● | ●●●● |
| Perf / footprint, always-on daemon (M) | ●●●●● | ●●●● | ●●(Bun ●●●●) |
| Ecosystem maturity & lovability (M) | ●●●● | ●●●● | ●●●●● |
| Tauri synergy (real, for single-binary spec) (H) | ●●●●● | ●● | ●● |
| **Health/stale/dead detection fit** (HIGHEST) | ●●●●● | ●●●● | ●●● |

**On the highest-weighted item (health detection, the v1 failure mode):** mechanism is language-agnostic (per-agent watchdog: last-output-byte timestamp + tmux `%output` activity + process-liveness + the agent's own emitted conditions → state machine `Idle→Stalled→Restart→Dead`, §28). But the *implementation* is a **multi-state, per-worker state machine with timers** — precisely what Rust enums + `tokio::select!` + exhaustive `match` express most safely (illegal transitions become compile errors). Go does this fine with channels but with stringly-typed states; Node does it on a single loop where a stall in one relay can mask another's heartbeat. Reliability-by-construction favors **Rust**.

---

## 4. Work-tracking: keep Beads (Dolt) separate, or consolidate into SQLite?

**Beads (`bd`)** is a Dolt-backed (MySQL-compatible, version-controlled, cell-level-merge, git-syncable) dependency-aware issue tracker purpose-built for AI agents — hash IDs (`bd-a1b2`) that avoid multi-branch merge collisions, `bd ready` for auto-ready detection, JSON output, MCP plugin. Actively maintained (v1.x, mid-2026). ([beads](https://github.com/gastownhall/beads), [docs](https://gastownhall.github.io/beads/))

**Trade-offs:**

| Keep Beads (Dolt) separate | Consolidate all state into SQLite |
|---|---|
| ✅ Purpose-built graph/dep model + `bd ready`; don't rebuild it | ✅ One store, one backup, one transaction domain, one query surface |
| ✅ Dolt branching/merge mirrors the git-worktree-per-bead topology (cell-level merge across agent branches) — a real fit | ✅ No second DB engine (Dolt) to ship/run/version on the user's machine |
| ✅ Already an external tool the agents/CLIs use directly | ✅ Event-sourced read model could *project* bead state natively |
| ❌ Two database engines (Dolt + SQLite) bundled in a "single-binary" local app — fights §1 | ❌ Must reimplement dep-graph + ready-detection + collision-safe IDs |
| ❌ Cross-store consistency (orc events vs bead state) is now a distributed-ish problem | ❌ Lose Dolt's branch/merge semantics that map cleanly onto multi-agent branches |
| ❌ Dolt is a heavier dependency than SQLite for a local app | ❌ Rebuild = real effort + risk on a solved problem |

**Recommendation (M confidence): treat Beads as the work-tracking *system of record*, accessed behind a narrow `WorkTracking` trait/interface, but project a read-only mirror of bead state into the orc SQLite read model for UI queries.** Rationale: (1) Beads' multi-branch collision-safe graph genuinely matches Orc's worktree-per-bead topology — that's not worth reimplementing; (2) but the UI must render bead state interleaved with orc events live over WS, so a **projected read-mirror** in SQLite avoids querying Dolt on every UI frame and keeps the WS firehose single-sourced. Writes go to Beads (system of record); Orc subscribes/polls `bd` and projects. The trait boundary means a *future* full-SQLite consolidation stays open if Dolt-on-device proves too heavy. **Do NOT** try to make Dolt the daemon's primary store, and **do NOT** dual-write the same facts to both — Beads owns bead facts, SQLite owns orc events + projections (including a bead mirror).

*Open question:* does shipping Dolt alongside the daemon violate the "single-binary local app" pillar enough to justify the reimplementation cost? Needs a footprint/packaging spike (§6).

---

## 5. Sidecar vs standalone service

**Tauri sidecar** = a binary bundled in the `.app`, spawned/managed by the Tauri Rust core, addressed via stdio or `localhost:PORT` ([Tauri sidecar docs](https://v2.tauri.app/develop/sidecar/)).

**Findings on sidecar lifecycle (important):** Tauri sidecar lifecycle is **error-prone** — zombie processes, occupied ports, sidecars surviving app close (macOS keeps the app alive when the last window closes), no built-in auto-restart. The community is building plugins for exactly this (auto-restart w/ backoff, SIGTERM-then-SIGKILL on exit). ([tauri#1896](https://github.com/tauri-apps/tauri/issues/1896), [plugins-workspace#3062](https://github.com/tauri-apps/plugins-workspace/issues/3062)).

**The deciding tension:** Orc's whole value is **agents that keep running while you're away** (YOLO posture, §25). If the daemon dies when the UI window closes, the fleet dies — unacceptable. But a sidecar's lifecycle is bound to the app by default.

**Recommendation (H confidence): standalone, OS-managed background service (launchd on macOS) that the Tauri app connects to as a client — NOT a window-lifetime sidecar.** The daemon must **outlive the UI**: agents keep working, health-monitoring keeps running, the UI attaches/detaches as a pure WS+HTTP client. This matches the spec's "local-first single-binary web app on localhost" (the daemon *is* the localhost server; the Tauri app and any browser are clients). Use Tauri's sidecar *packaging* (bundle the binary in the app) but install/run it as a **persistent service**, not a child killed on window close. The Tauri core's job is reduced to: ensure the service is installed + running, then connect. *(This is independent of language — but a **Rust** daemon keeps open the option to also embed an in-process copy for a zero-dependency dev mode.)*

---

## 6. Primary recommendation, secondary, switch conditions, risks

### Primary: **Rust** (tokio + axum + rusqlite[single-writer-actor] + portable-pty + tmux control-mode + ts-rs)

**Rationale (evidence-weighted):**
1. **The #1 goal — reliable health/stale/dead detection — is a multi-state per-worker timer state machine.** Rust enums + exhaustive `match` (no catch-all) + `tokio::select!` make illegal states/transitions *compile errors*. This is reliability-by-construction for the exact thing v1 got wrong. (CLAUDE.md: "no stringly-typed state.")
2. **The wire protocol is discriminated-unions-everywhere, and that is a stated core principle.** Rust sum types ↔ `ts-rs`-generated TS discriminated unions = one source of truth, exhaustive narrowing both ends. Go cannot do this without manual two-pass parsing; this principle is non-negotiable per CLAUDE.md.
3. **Real, project-specific Tauri synergy:** one shared-types crate feeds the daemon, the Tauri Rust core, *and* (via ts-rs) the TS UI — three consumers, one source. Preserves the single-binary embed option the spec's §1 calls for. Go/Node can feed at most two and never the Tauri core.
4. **Best-in-class PTY** (`portable-pty`, proven in WezTerm) and **smallest always-on footprint** (no GC, tiny binary) for an invisible background daemon.

### Secondary: **Node/TypeScript (or Bun)**

The *only* reason to pick (c): collapse the **entire** stack onto one TS type system shared verbatim with the frontend — zero codegen, fastest prototyping, the team's existing language. Choose this **if** delivery speed and one-language simplicity outweigh runtime robustness, and you accept: single-event-loop relay risk under many agents, native-addon (node-pty/better-sqlite3) build fragility, and **losing the Tauri-Rust-core type sharing entirely**. Prefer **Bun** over Node if going this route (single fast binary, built-in WS + sqlite, far better footprint) — at the cost of a younger runtime under a long-lived daemon.

### Go is **not** recommended

Despite the best goroutine concurrency story, Go's **lack of native sum types** directly fights the project's stated #1 engineering principle (strong typing / discriminated unions across the wire) and produces a drift-prone, hand-rolled wire contract with the TS frontend. It also captures none of the Tauri-Rust synergy. Strong language, wrong fit for *this* protocol-and-state-machine-heavy, Tauri-adjacent problem.

### Conditions under which I'd switch
- **→ Node/Bun** if: the daemon's scope shrinks to thin I/O glue (most logic moves into agents/tmux), OR the team has no Rust capacity and time-to-first-demo dominates, OR one-language-everything is declared a hard product constraint.
- **→ Go** if: the project *drops* the strict discriminated-union-across-the-wire principle AND scales to genuinely hundreds+ of concurrent supervised processes where goroutine ergonomics + a hard ops-simplicity mandate outweigh type fidelity.
- **Stay Rust** if reliability of health detection and end-to-end type fidelity remain the top priorities (they are, per the spec).

### Top risks (Rust path) and mitigations
1. **Compile-time / iteration drag** slows the build-review loop. → Workspace split (fast `cargo check`), `mold`/`lld` linker, keep crates small.
2. **Async learning curve / `tokio::select!` cancellation-safety footguns** in the relay/watchdog. → Encapsulate each worker as a self-contained actor task with a typed command channel; test cancellation paths with real child processes.
3. **`ts-rs` codegen drift if not wired into CI** → fail the build if generated TS differs from committed (a `--check` step).
4. **Dolt-on-device footprint** (orthogonal to language) may clash with single-binary goal → packaging spike before committing to keeping Beads separate (§4 open question).
5. **portable-pty lives in the WezTerm monorepo** (not a standalone repo) and has minor Windows ConPTY quirks → low risk on macOS-primary; pin version, vendor if needed.

---

## 7. Citations

- Orc design spec: `v2-specs/Orc Design Specification.md` (§1 single-binary, §10 composer states, §24–§28 lifecycle/conditions/health).
- tmux control mode — https://github.com/tmux/tmux/wiki/Control-Mode ; https://deepwiki.com/tmux/tmux/7.1-control-mode
- portable-pty / WezTerm — https://deepwiki.com/wezterm/wezterm/4.5-pty-and-process-management ; https://docs.rs/portable-pty
- creack/pty — https://github.com/creack/pty
- node-pty maintenance/prebuild issues — https://www.npmjs.com/package/node-pty ; https://github.com/microsoft/node-pty/issues/728
- rusqlite vs sqlx (+ combining; libsqlite3-sys link conflict) — https://github.com/launchbadge/sqlx ; https://github.com/launchbadge/sqlx/discussions/3295
- Go SQLite (mattn cgo vs modernc pure-Go) — https://github.com/cvilsmeier/go-sqlite-bench ; https://github.com/multiprocessio/sqlite-cgo-no-cgo
- Bun sqlite vs better-sqlite3 — https://bun.com/docs/runtime/sqlite ; https://github.com/WiseLibs/better-sqlite3/discussions/1057
- SQLite WAL / event-sourcing in production — https://shivekkhurana.com/blog/sqlite-in-production/ ; https://www.sqliteforum.com/p/event-sourcing-with-sqlite
- ts-rs (serde tag/content → TS discriminated unions, v12 Jan 2026) — https://github.com/Aleph-Alpha/ts-rs ; https://github.com/Aleph-Alpha/ts-rs/wiki/Deriving-the-TS-trait
- Go discriminated-union pattern (manual two-pass) — https://danielmschmidt.de/posts/2024-07-22-discriminated-union-pattern-in-go/ ; tygo — https://github.com/gzuidhof/tygo
- axum/Rust WS frameworks 2026 — https://aarambhdevhub.medium.com/rust-web-frameworks-in-2026-axum-vs-actix-web-vs-rocket-vs-warp-vs-salvo-which-one-should-you-2db3792c79a2
- Go coder/websocket — https://websocket.org/guides/languages/go/
- Tauri sidecar — https://v2.tauri.app/develop/sidecar/ ; lifecycle pitfalls — https://github.com/tauri-apps/tauri/issues/1896 ; https://github.com/tauri-apps/plugins-workspace/issues/3062
- Watchdog/heartbeat supervision patterns — https://hubble.com/community/guides/how-to-implement-watchdog-patterns-for-field-reliability/ ; https://github.com/diffstorm/processWatchdog
- Beads (Dolt-backed AI work tracker) — https://github.com/gastownhall/beads ; https://gastownhall.github.io/beads/
