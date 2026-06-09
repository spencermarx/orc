# Research — Orc Testing Pyramid & Harnesses

> Greenfield rewrite. Tauri 2 + React/TS UI ↔ Rust daemon (`orcd`) ↔ many interactive
> agent CLIs (Claude Code etc.) in **tmux** ↔ **git worktrees** + **SQLite**.
> Doctrine: Khorikov **classical (Detroit) school** — test observable **behavior** through
> **public surfaces** with **real collaborators** (real tmux, git, SQLite); mock **only** true
> out-of-process externals we don't control (the LLM provider, GitHub). Never mock internal
> types; never assert on implementation details.
> Date of research: June 2026.

---

## 0. TL;DR doctrine

The classical school inverts the "lots of tiny mocked unit tests" pyramid. A *unit of behavior*
may span several classes/modules; what makes a test a **unit** test is that it is **fast**,
**isolated from other tests**, and verifies **one unit of behavior** through the public API
(Khorikov, *Unit Testing Principles, Practices, and Patterns*). Because our domain value lives
almost entirely **at the seams** (tmux PTY relay, git worktree topology, SQLite read-model,
the typed wire), Orc's centre of gravity is the **integration layer with real collaborators**,
not mock-heavy micro-units. The shape is therefore a **"trophy/diamond"** more than a tall
classic pyramid: a solid base of pure-logic unit tests, a **fat integration middle**, a thin
but non-negotiable contract band, a component band, and a deliberately tiny e2e cap.

---

## 1. The Layers

Rough proportions (by count, not by value): **Unit ~35% · Integration ~40% · Contract ~5% ·
Component ~15% · E2E ~5%**. Integration carries the most *behavioral* weight despite a similar
count to unit, because each integration test exercises a whole vertical slice.

### L1 — Unit (pure domain / projection logic) — Rust + TS, no I/O

**What belongs here:** only logic that is genuinely pure and has no out-of-process collaborator
to be "real" with. These run in-process, sub-millisecond, fully parallel.

- **Rust (`orcd`):** the lifecycle state machine (the 8-phase `Investigate→…→Deliver`
  sequence, §24); condition derivation (the nine condition types and their auto-resolve
  predicates, §26); the **projection/reducer** that folds the event/outbox stream into the
  read-model rows; cost roll-up math (session→bead→goal→project, §27); health classification
  (Stalled vs Restart vs Dead vs Capacity thresholds, §28); branch-topology decisions
  (ff-merge eligible? rebase? conflict?); approval-gate evaluation (ask/auto + YOLO mapping,
  §25); pane-overflow/layout math (min_pane_width/height).
- **TS (UI):** pure selectors and view-model derivations (e.g. "Needs you" count excludes
  GOAL_COMPLETE/CAPACITY/PLAN_INVALIDATED per §26); cost formatting + honest-availability
  states ("cost unavailable" never `$0`, §27); the state-driven composer's allowed-actions
  reducer; lifecycle-rail done/current/future node computation.

**Strong-typing rule:** model these as Rust `enum`s / newtypes and TS discriminated unions
(no stringly state). Test the **transitions and outputs**, never private fields.

**Tooling:** Rust `#[test]` / `#[tokio::test]`; for time-dependent logic (stall/restart
timers) use `tokio::time::pause()` + `advance()` so timers fire deterministically in ms, never
wall-clock sleeps. TS: **Vitest** (node env) for pure functions.

### L2 — Integration (daemon ↔ real tmux / SQLite / git) — Rust, the fat middle

This is where Orc's correctness actually lives. **Use the real collaborators.** Each test
spins a throwaway environment and drives `orcd`'s public surface (its command handlers / the
WS+IPC API), asserting on observable outcomes (DB read-model rows, tmux pane state, git refs,
emitted wire events).

- **SQLite:** real on-disk temp DB per test (a `tempfile::TempDir`), migrations applied, seeded
  from fixture SQL. Prefer file-backed temp over `:memory:` so WAL/concurrency behave like prod;
  `:memory:` only for the pure projection unit tests. One DB per test = isolation.
- **git:** create **throwaway fixture repos** in a `TempDir` (`git init`, a couple of commits),
  then exercise the real worktree lifecycle: goal branch off main, bead worktree off goal
  branch, ff-merge back, divergence→rebase, and a **deliberately conflicting** fixture to drive
  the conflict-resolver path (§24). Assert with real `git` plumbing (`rev-parse`,
  `merge-base`, `status --porcelain`).
- **tmux:** a real headless `tmux` server bound to a **per-test socket**
  (`tmux -L orc-test-$PID -f /dev/null`) so tests never touch the user's server and run in
  parallel. Drive `new-session -d`, `send-keys`, `capture-pane -p`, `list-panes`. The daemon's
  **PTY relay / `PtyTapRegistry`** is exercised end-to-end against a **fake agent CLI** (§2)
  instead of a real LLM. Assert pane titles, overflow-window creation, teardown.

Each test is a **vertical slice**: e.g. "dispatch a bead → worktree+pane created → fake agent
signals review → reviewer pane appears → approve → ff-merge → worktree torn down" asserted via
DB + git + tmux, not via internal mocks.

**Tooling:** `#[tokio::test(flavor = "multi_thread")]` to surface races; inspect spawned-task
`JoinHandle`s so panics don't vanish; `tokio::time::timeout` on every wait to catch deadlocks;
a `TestHarness` builder yielding `{ orc_root, tmux_socket, db_path, fixture_repo }` with `Drop`
that kills the tmux server and removes temp dirs.

### L3 — Contract (the typed wire between `orcd` and UI) — enforced, not hand-written

The wire is a tagged discriminated union mirrored across Rust (`#[serde(tag="type",
rename_all="snake_case")]`) and TS (union on the same `type` tag). **Single source of truth =
the Rust types.** Generate the TS types from them and **fail CI on drift**.

- **Generator:** `ts-rs` (v12+, June 2026) — derive `TS` + `#[ts(export)]`; serde-compat parses
  `rename`/`rename_all`/`tag`/`content`/`untagged` so the emitted TS matches the *serialized*
  shape, not the Rust field names. `cargo test` regenerates the `.ts` bindings.
- **Drift gate (the enforcement):** CI runs the export then `git diff --exit-code` over the
  generated bindings dir — uncommitted regeneration = red build. This is the cheap, reliable
  guarantee that Rust and TS never silently diverge.
- **Behavioral contract tests (not just shape):** golden **round-trip** tests — a corpus of
  representative JSON envelopes (one per condition type, per WS message kind) that Rust
  serializes and the TS side parses+narrows exhaustively (a `switch` with a `never` default).
  Catches enum-variant additions that compile but aren't handled. The TS narrowing test is the
  classical "behavior through public surface" check on the boundary.
- Consider **schema snapshots** (commit the generated `.ts` / a JSON-schema) as reviewable
  artifacts so wire changes are visible in PR diffs.

### L4 — Component (React) — RTL + Vitest Browser Mode + Storybook + axe

- **Runner:** **Vitest Browser Mode** (the 2026 recommended path) rendering in a **real
  browser** (Playwright provider, Chromium) via `vitest-browser-react`. Use `userEvent` from
  `vitest/browser` (real CDP-driven events) over `@testing-library/user-event` (simulated).
  RTL queries via `page.elementLocator()` bridge. Auto-retrying locators kill a class of
  flake. This matters because Tauri ships a **WKWebView** on macOS, not Chromium — component
  tests in a real browser catch far more than jsdom, though final truth is the e2e layer.
- **Storybook 9** as the component workbench: every component in the §30 inventory gets stories
  (status families, lifecycle rail states, bead bento, dependency graph, composer states,
  inbox rows). **Stories ARE test fixtures** — drive them from both Storybook and Vitest.
- **Accessibility:** Storybook 9 `@storybook/addon-a11y` (Deque **axe-core**) runs a11y checks
  on **every story** automatically and integrates with the Vitest addon, so a11y runs alongside
  component tests. Catches ~57% of WCAG issues mechanically; the rest is the manual layer (§3.B).
- **What to assert:** observable behavior through the rendered DOM (a row appears, a gate
  prompt shows the right copy, cost renders neutral-mono never green/red per §27) — never
  component internals/props. Mock **only** the IPC/WS boundary (the out-of-process daemon),
  using the L3 contract fixtures so component tests and the real wire can't drift.

### L5 — E2E (Playwright/WebdriverIO against the running Tauri app + real `orcd`)

Deliberately thin — only **critical full-stack journeys** that no lower layer can prove:
launch app → create a goal → co-planning loop approve → dispatch → fake agent builds → review
approve → goal branch presented (manual mode) or delivery executes. Real `orcd`, real tmux,
real git fixtures, **fake agent CLI** (never a live LLM). See §3 for the macOS toolchain.

---

## 2. THE HARD PROBLEM — Deterministic agent-in-the-loop testing

Real-LLM calls are nondeterministic, slow, costly, and rate-limited — disqualified from the
default suite. We make the agent a **substitutable, scripted, out-of-process collaborator** and
keep it **real in every respect that `orcd` observes** (it's a real process on a real PTY in a
real tmux pane) while being **deterministic in what it emits**. This is exactly the classical
rule: tmux/PTY are real; only the thing we don't control (the model) is faked — but faked as a
*real binary*, not an internal mock.

### 2.1 `fake-agent` — a deterministic scripted TTY program

A small Rust binary (`fake-agent`) that **mimics Claude Code's interactive TTY behavior** and is
launched by `orcd` through the **identical adapter/launch path** as the real `claude` CLI
(same argv, same env, same tmux `send-keys` input route, same PTY). `orcd`'s tmux driver and
`PtyTapRegistry` tests **cannot tell it apart** — they spawn "the agent CLI" and assert on pane
output and status signals exactly as in prod. Swap is via config (`agent_cli = "fake-agent"`)
or an env override (`ORC_AGENT_CLI`), so there is **one** code path under test, not a test fork.

**It is a real TTY app:**
- Detects a tty; renders a minimal but representative **TUI** (a banner, a prompt line, a
  spinner glyph, a scrolling transcript region) using a terminal lib so `capture-pane` returns
  realistic frames. Built on **`portable-pty`**-style PTY handling; `ratatui` optional for the
  frame. Patterns proven by `ratatui-testlib` / `agent-tui` (run TUI in PTY, assert on
  captured frames, wait for text/stability).
- Reads prompts from stdin exactly as a human types via `tmux send-keys` (the same path `orcd`
  uses to talk to the real CLI). No special back-channel.

**It is deterministic & scripted:**
- Behavior driven by a **script file** (`--script <path.jsonl>` or `ORC_FAKE_SCRIPT`): an
  ordered list of steps. Step kinds (a tagged union, mirrored in Rust):
  - `emit_output` — print scripted text/markdown to the transcript.
  - `tool_use` / `permission_prompt` — render a permission/tool/yes-no prompt
    ("Allow edit to src/x.rs? [y/N]") and **block** until input arrives on the PTY, then branch
    on the answer. Exercises `orcd`'s approval-gate plumbing (§25) deterministically.
  - `ask_question` — emit a QUESTION condition trigger (write the status signal) and await an
    answer.
  - `write_status` — write the worker status signal (`review` / `blocked` / `done`) to the
    exact file/marker `orcd` watches, so the review loop and condition emitters fire.
  - `sleep_input_idle` — go quiet (no output) to simulate **IDLE / AWAITING-INPUT**.
  - `hang` — stop emitting and stop responding to input past the stall threshold to simulate
    **STALE/HUNG** (drives §28 stall→restart). Paired with `tokio::time` control on the daemon
    side so the stall timer fires in ms.
  - `crash {code}` / `exit {code}` — terminate the process to simulate **DEAD** (and
    respawn-failure when scripted to crash again on relaunch).
  - `await_keys "<pattern>"` — gate the next step on receiving specific input, so multi-turn
    flows are reproducible.
- A **seeded** mode for any "looks live" jitter (typing cadence) so frames are byte-stable for
  snapshot diffing; default is instant.

### 2.2 Reproducing the v1 failure modes deterministically

| v1 failure | `fake-agent` script | What it proves in `orcd` |
|---|---|---|
| **Stale** | `emit_output` then `hang` past stall timeout | health classifier flips to Stalled, signal raised at the right surfaces (§28) |
| **Blocked** | `write_status blocked` + reason | BLOCKED condition emitted, routes to Inbox, auto-resolves when block clears (§26) |
| **Unanswered** | `ask_question` / `permission_prompt`, never answered | QUESTION condition persists; "Needs you" increments; resolves only on answer |
| **Dead** | `crash 1`, then on respawn `crash 1` again | Restart attempt, then Dead classification + escalation; worktree NOT auto-torn-down (§28) |
| **Idle/awaiting** | `sleep_input_idle` | distinguished from Stale (no false stall) |

Because the script is data, each failure mode is a **fixture** the integration suite (L2) and
e2e suite (L5) replay verbatim — no flakiness, no real model.

### 2.3 Opt-in real-`claude` smoke suite (gated, non-CI-blocking)

A **tiny** suite (a handful of tests) that launches the **real** `claude` CLI to guard against
adapter/argv/PTY-contract drift the fake can't catch (e.g. Claude changes its prompt format).

- **Gated:** runs only when `ORC_REAL_AGENT_SMOKE=1` **and** an API key is present; otherwise
  `#[ignore]` (Rust) / `test.skip` (TS). **Never blocks CI**; runs nightly / on-demand /
  pre-release.
- **Assertions are loose & structural:** "the CLI started, accepted a `send-keys` prompt,
  produced *some* output, and `orcd` parsed a status transition" — never exact text.
- **Recorded-transcript fixtures:** record real `claude` PTY sessions once (capture-pane dumps
  + the status-signal timeline) into versioned `fixtures/transcripts/*.cast`-style files
  (asciinema-compatible). A **replay mode** of `fake-agent` (`--replay <transcript>`) emits a
  *real* recorded transcript at recorded cadence — higher-fidelity than hand-written scripts,
  still fully deterministic. This is the VCR/cassette pattern (cf. Docker Cagent, vcr-langchain,
  agent-vcr) applied to the **PTY transcript** rather than HTTP. Re-record deliberately when the
  CLI changes; the gated smoke run is what tells us to.

---

## 3. E2E for Tauri 2 + the manual agent-browser layer

### 3.A Automated e2e on macOS (the constraint)

Tauri's WebView is the **OS WebView** (WKWebView on macOS, WebView2/Edge on Windows,
WebKitGTK on Linux) — **not** Chromium — so standard Playwright/CDP does not attach on macOS or
Linux. Official Tauri WebDriver supports **only Windows + Linux**; macOS has historically had
**no desktop WebDriver client**. State of play June 2026:

- **Official `tauri-driver` + WebdriverIO** — works on **Linux** (WebKitWebDriver /
  `webkit2gtk-driver`) and **Windows** (`msedgedriver`). This is the cheapest CI path → run the
  bulk of automated e2e **headless on Linux CI**. (Tauri Tests docs; `develop/tests/webdriver/`.)
- **macOS — `tauri-webdriver` (danielraffel, Feb 2026, open-source, recommended):** a Rust
  plugin embeds an HTTP server + JS bridge inside the app; a `tauri-wd` CLI on **port 4444**
  translates **W3C WebDriver v1** → plugin API. Works with **WebdriverIO / Selenium / any W3C
  runner**, ships an **MCP server** so AI agents (Claude) can drive the app. Debug-build only;
  covers most (not 100%) of the spec. Repo: github.com/danielraffel/tauri-webdriver. **This is
  what unblocks macOS e2e for us.**
- **`@crabnebula/tauri-driver` + `tauri-plugin-automation`** — fork of official driver adding
  macOS via CrabNebula's backend, WebdriverIO-based. **macOS backend requires a paid
  subscription** → keep as a fallback, prefer the open-source one.
- **`tauri-plugin-playwright`** — Playwright-compatible API over the native webview; but real
  Playwright/CDP only attaches on **Windows/WebView2**. Don't bank on it for macOS.

**Recommendation:** standardize e2e on **WebdriverIO** (one runner across all OSes via the
WebDriver protocol). Run the **gating** e2e job **headless on Linux CI**; run a **smaller
macOS e2e** job on a macOS runner with `tauri-webdriver` as a **non-blocking nightly**
(macOS-specific WKWebView regressions). Always build the app in **debug** with the
automation/webdriver plugin behind `#[cfg(debug_assertions)]` so it never ships in release.
Drive a **real `orcd`** + **fake-agent** + git/tmux fixtures behind it.

Tauri's own **unit/integration** guidance (mock runtime, `mockIPC`) is for testing Tauri
*command* glue without a webview — fine for the thin Tauri command shell, but our daemon logic
lives in `orcd`, tested at L2, not via Tauri's mock runtime.

### 3.B Manual / agent-driven visual-verification layer (`web-browser` skill)

Automated e2e proves **behavior**; it does **not** prove the §1–§7 visual contract (anti-slop
rules: no glow, no box-in-box, no pill inflation, seams-over-shadows, neutral-mono cost, the
lifecycle-rail halo/spinner, density). Slot in the **`web-browser` skill** (`agent-browser`,
CDP-driven Chromium) as a **manual/agent-driven visual band** beside Playwright/WebdriverIO:

- **Where it attaches:** the UI is a localhost web app (the design spec calls Orc "a
  local-first … web app (runs on localhost)"). For visual checks, serve the **same React build
  in plain Chromium** (the dev server / the localhost surface) and point `agent-browser` at it —
  this sidesteps the WKWebView/CDP limitation entirely for *visual* review (pixel-level WebView
  fidelity remains the macOS WebdriverIO job's domain).
- **How the agent uses it (deterministic inputs, judgement output):** boot `orcd` with seeded
  SQLite + git fixtures + scripted **fake-agent** so the screens render **known** states, then:
  `agent-browser open <localhost>` → `snapshot -i` (a11y tree, the LLM-friendly read) →
  `screenshot --full` per screen/state → `diff screenshot --baseline` for visual regression →
  `diff snapshot --baseline` for structural regression. The agent renders an opinion against
  the design spec's hard rules (anti-slop checklist, status-color semantics, density, dark/light
  via `set media dark`, responsive via `set viewport` for the §29 mobile parity matrix).
- **Human-in-the-loop:** `AGENT_BROWSER_HEADED=true` + `stream enable` to hand a live session to
  a human for sign-off on ambiguous visual calls (the skill's handoff pattern).
- **Status:** **manual/on-demand and advisory** — NOT a CI gate (it's judgement-based, would be
  flaky as a hard gate). It complements: axe (L4) = mechanical a11y; WebdriverIO (L5) = WebView
  behavior; `agent-browser` = holistic visual/design-spec conformance + agent-driven exploratory
  QA. Pin `AGENT_BROWSER_ALLOWED_DOMAINS=localhost` and never commit browser state.

---

## 4. CI gating & infra

### 4.1 Fixtures (deterministic inputs)
- **Seeded SQLite:** versioned SQL fixture scripts (composable, à la `#[sqlx::test]` fixtures)
  representing canonical states: empty project, YOLO project mid-build, interactive project at a
  plan-review gate, a goal with a stalled+blocked+dead worker, an inbox with all six "needs-you"
  conditions. A `TestHarness` applies migrations + a chosen fixture into a `TempDir` DB.
- **Throwaway git repos:** built fresh per test in a `TempDir` (`git init` + seed commits +,
  where needed, a pre-staged conflict). Never reuse the real repo. Set deterministic
  author/date env so commit hashes are stable where asserted.
- **Recorded transcripts:** `fixtures/transcripts/*.cast` (asciinema-format) for `fake-agent
  --replay`; re-recorded only when the real CLI contract changes (caught by the gated smoke job).
- **Wire envelopes:** `fixtures/wire/*.json` shared by L3 round-trip tests and L4 component
  mocks — one corpus, no drift.

### 4.2 tmux / PTY in CI (headless, timing)
- tmux runs **headless** fine (it is its own server; no display needed). Bind a **per-test
  socket** (`-L orc-test-<pid-or-uuid>`, `-f /dev/null`) for isolation + parallelism; `Drop`
  kills the server.
- PTY: allocate a real PTY (`portable-pty`); set a fixed `TERM` (e.g. `xterm-256color`) and
  fixed `COLUMNS/LINES` so `capture-pane` frames are byte-stable for snapshot assertions.
- Ensure `tmux` and `git` are installed on runners (apt on Linux; preinstalled/brew on macOS
  runners). `claude` is **not** required except in the gated smoke job.

### 4.3 Flakiness controls — **no sleeps, wait-for conditions only**
- **Never `sleep N`.** Poll with a deadline: `wait_until(predicate, timeout, interval)` against
  a real signal — DB row present, git ref exists, `capture-pane` contains expected text **and**
  the frame is stable (unchanged for ~100ms, the known tmux-testing technique), worker status
  file written. Every wait has a hard `tokio::time::timeout` that fails loud on deadlock.
- **Control time, don't wait on it:** for stall/restart/timeout logic use `tokio::time::pause()`
  + `advance()` so timers fire instantly and deterministically.
- `#[tokio::test(flavor="multi_thread")]` to expose races; check spawned-task `JoinHandle`s so
  task panics surface.
- Retries: **zero** auto-retries on L1–L3 (a flake there is a real bug). A capped retry is
  tolerable only on the macOS WKWebView e2e nightly, and any retry that flips is filed.
- Determinism knobs: fixed `TZ`, fixed locale, seeded RNG, frozen clock, fixed terminal size,
  deterministic git author/committer.

### 4.4 CI topology & gates
- **PR-gating (fast, hermetic, must be green):** Rust L1+L2 (`cargo test`, real
  tmux/git/SQLite, fake-agent) → TS L1 (Vitest) → **L3 wire-drift gate** (`git diff
  --exit-code` on generated bindings) + round-trip tests → L4 component (Vitest Browser
  Mode/Chromium) + axe → **L5 e2e headless on Linux** (WebdriverIO + real `orcd` + fake-agent).
- **Nightly / non-blocking:** macOS WKWebView e2e (`tauri-webdriver`); gated real-`claude`
  smoke (`ORC_REAL_AGENT_SMOKE=1`); `agent-browser` visual-diff/design-conformance pass
  (advisory).
- Cache cargo + pnpm; run Rust and TS lanes in parallel.

### 4.5 Stand-up order (harness BEFORE features — this is the ask)
1. **`TestHarness` + fixtures first.** Rust harness builder (`TempDir` orc-root, per-test tmux
   socket, temp SQLite + migrations + seed, throwaway git repo) and `wait_until`/time-control
   helpers. Nothing else is trustworthy without this.
2. **`fake-agent` binary + script format** (incl. the five failure-mode scripts and replay
   mode). The single most leveraged harness piece — every L2/L5 test depends on it.
3. **L3 wire pipeline + drift gate.** `ts-rs` export + `git diff --exit-code` CI step +
   round-trip fixtures. Lock the boundary before either side grows.
4. **L1 unit scaffolds** (Rust + Vitest) wired into CI.
5. **L4 component:** Vitest Browser Mode + Storybook 9 + axe; seed the wire-fixture mocks.
6. **L5 e2e skeleton:** one WebdriverIO journey (Linux headless) against real `orcd` +
   fake-agent — a walking skeleton proving the whole stack before feature build-out.
7. **Nightly lanes:** macOS `tauri-webdriver`, gated real-`claude` smoke, `agent-browser` visual.
8. **Then** build features test-first into the standing harness.

---

## 5. Tooling summary (recommended, June 2026)

| Layer | Tool | Note |
|---|---|---|
| Rust unit/integration | `cargo test`, `#[tokio::test(multi_thread)]`, `tokio::time` pause/advance, `tempfile`, `portable-pty` | real tmux/git/SQLite |
| Fake agent | custom `fake-agent` (Rust, `portable-pty` [+ `ratatui`]); patterns from `ratatui-testlib`, `agent-tui` | scripted TTY + transcript replay |
| Wire contract | **`ts-rs` v12+** (serde-compat) + `git diff --exit-code` gate | Rust = source of truth |
| TS unit | **Vitest** | pure logic |
| Component | **Vitest Browser Mode** + `vitest-browser-react` + RTL bridge + **Storybook 9** + **`@storybook/addon-a11y`** (axe-core) | real Chromium |
| E2E | **WebdriverIO** + official `tauri-driver` (Linux/Win) + **`tauri-webdriver`** (macOS, open-source) | `@crabnebula` fallback (paid) |
| Visual/manual | **`web-browser` skill** (`agent-browser`, CDP) | advisory, not a gate |
| Transcript fixtures | asciinema `.cast` (VCR/cassette pattern) | record vs real `claude`, gated |

---

## 6. Citations (URLs)

- Tauri Tests (official): https://v2.tauri.app/develop/tests/
- Tauri WebDriver (official, Win/Linux only; macOS unsupported): https://v2.tauri.app/develop/tests/webdriver/
- tauri-webdriver (macOS WKWebView, open-source, Feb 2026): https://github.com/danielraffel/tauri-webdriver and https://danielraffel.me/2026/02/14/i-built-a-webdriver-for-wkwebview-tauri-apps-on-macos/
- CrabNebula tauri-driver / tauri-plugin-automation (macOS, paid): https://docs.crabnebula.dev/plugins/tauri-e2e-tests/ and https://www.npmjs.com/package/@crabnebula/tauri-driver
- tauri-plugin-playwright (CDP only on Windows): https://crates.io/crates/tauri-plugin-playwright
- Playwright-CDP for Tauri/WebView2: https://github.com/Haprog/playwright-cdp
- ts-rs (Rust→TS bindings, serde-compat): https://docs.rs/ts-rs and https://github.com/Aleph-Alpha/ts-rs
- Vitest Browser Mode / component testing: https://vitest.dev/guide/browser/ and https://vitest.dev/guide/browser/component-testing
- vitest-browser-react: https://github.com/vitest-community/vitest-browser-react
- Storybook accessibility (axe-core, SB9): https://storybook.js.org/docs/writing-tests/accessibility-testing and https://storybook.js.org/blog/automate-accessibility-tests-with-storybook/
- Storybook test-runner: https://github.com/storybookjs/test-runner
- Tokio testing (time pause/advance, multi_thread): https://tokio.rs/tokio/topics/testing and https://docs.rs/tokio/latest/tokio/attr.test.html
- Rust integration tests (2026): https://oneuptime.com/blog/post/2026-01-26-rust-integration-tests/view
- sqlx::test (isolated DB-per-test, fixtures): https://docs.rs/sqlx/latest/sqlx/attr.test.html
- tmux for testing console apps (capture-pane, frame-stability wait): https://drmaciver.com/2015/05/using-tmux-to-test-your-console-applications/
- libtmux pane interaction / wait-for-completion polling: https://libtmux.git-pull.com/topics/pane_interaction.html
- ratatui-testlib (PTY-based TUI integration testing): https://github.com/raibid-labs/ratatui-testlib and https://crates.io/crates/ratatui-testlib
- agent-tui (PTY emulation, wait conditions, JSON): https://lib.rs/crates/agent-tui
- portable-pty PTY capture in Rust: https://developerlife.com/2025/08/10/pty-rust-osc-seq/
- LLM record/replay (VCR/cassette): https://github.com/amosjyng/vcr-langchain and https://anaynayak.medium.com/eliminating-flaky-tests-using-vcr-tests-for-llms-a3feabf90bc5
- Docker Cagent deterministic agent testing (2026): https://www.infoq.com/news/2026/01/cagent-testing/
- Agent VCR (MCP record/replay): https://pypi.org/project/agent-vcr/
- Khorikov, Unit Testing Principles, Practices, and Patterns (classical school, unit-of-behavior): https://www.manning.com/books/unit-testing and https://techleadjournal.dev/episodes/58/
- web-browser skill (`agent-browser`): https://github.com/vercel-labs/agent-browser
