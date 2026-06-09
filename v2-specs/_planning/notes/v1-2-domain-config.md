# Orc v1 Domain Model, Agent Behaviors & Configuration Surface

> Extraction of the v1 (current bash/tmux/markdown) Orc system, framed as **requirements**
> for the greenfield rewrite (desktop + mobile UI on a long-running daemon, SQLite state,
> tmux-wrapped agents driven via tmux messaging). Source of truth: `packages/personas/*.md`,
> `packages/commands/_canonical/*.md`, `config.toml`, `docs/*.md`.
>
> **Core invariant to preserve:** config is **natural-language "hooks" interpreted by agents.**
> The daemon never parses the semantics of a hook field; it ships the raw NL string to the
> right agent at the right lifecycle moment and lets the agent interpret it. The UI must let
> users author these NL strings and must surface WHO/WHEN/BOUNDARY guidance for each.

---

## 1. Four-Tier Agent Hierarchy + Ephemeral Sub-Agents

### Persistent tiers

| Tier | Identity | Inputs | Outputs | Hard constraints | Hands off to |
|------|----------|--------|---------|------------------|--------------|
| **Root Orchestrator** | "Air traffic controller" across all registered projects. Conversational, optional (skip with `orc <project>`). | `orc status`; user messages; notification counts. | Routes work to project orchestrators via `orc send`; cross-project sequencing; global config/admin help. | NEVER reads source/codebase, assesses architecture, plans goals, manages beads (`bd`), spawns engineers/goal-orchs (`orc spawn*`), triggers reviews, edits config files directly, uses tmux window *indices*. | Project orchestrator (launch `orc <project> --background`, then `orc send`). |
| **Project Orchestrator** | Manages one project's lifecycle. Runs in isolated worktree `.project-orch` on default branch. | User request; project README/CLAUDE.md/git log (project-level files only); scout reports; `[branching]`, `[tickets]` config. | Decomposes request into **goals**; creates goal branches; dispatches goal orchestrators; monitors goal-level `.worker-status`; routes feedback down. | NEVER reads/writes app source (delegates to **scouts**); never debugs; never manages individual engineers; never infers completion (only acts on `.worker-status` = `review`/`done`/`blocked`); never tears down a `working` goal; never tears down without explicit user request; never edits config; never tmux indices. | Goal orchestrator (`orc spawn-goal`, `orc send <project>/<goal>`); Configurator (in setup mode). |
| **Goal Orchestrator** | "Engineering manager" owning ONE goal. Runs in dedicated worktree `goal-<name>` on goal branch, tmux window `<project>/<goal>`. | Goal description + acceptance criteria; scout reports; planner output; ALL `[planning.goal]`, `[dispatch.goal]`, `[review.dev]`, `[review.goal]`, `[delivery.goal]`, `[tickets]`, `max_workers` config; engineer `.worker-status`; `.worker-feedback` from project orch. | Beads (via `bd`) with deps; `.orch-assignment.md` per bead; engineer dispatch; **dev + goal review loops**; ff-merges approved beads to goal branch; delivery; status signals up. | The **red-line test** "Am I orchestrating or engineering?": NEVER reads app source, writes/edits code, debugs root cause, runs app tests, proposes *how* to implement, runs planning tools itself, creates tmux panes directly, launches agent CLIs itself, uses Agent tool for dev-review reviewers, merges to main, edits config. | Engineers (`orc spawn <project> <bead> <goal>`); Planner, Scouts, Reviewer (goal-level) via Agent tool; dev Reviewer via `orc review`. |
| **Engineer** | Autonomous "distinguished engineer" in isolated worktree, one bead. Branch `work/<goal>/<bead>` off goal branch. | `.orch-assignment.md` (bead id/title, acceptance criteria, context, Plan Context excerpts); project README/CLAUDE.md/.claude rules; `.worker-feedback` on rejection; `[worktree] setup_instructions` (run FIRST). | Code in worktree; tests; commits; `.worker-status` signals; `found:` discoveries. | NEVER push/merge/PR; never touch `.beads/`; never leave worktree; never run tmux; never modify `.worker-feedback`/`.orch-assignment.md`; never commit orc signal files; stay in scope (`found:` for out-of-scope, `question:` for ambiguity). | Goal orchestrator via `.worker-status` (`review`/`blocked:`/`question:`/`found:`). |

### Ephemeral sub-agents

| Sub-agent | Spawned by | Spawn mechanism | Job | Returns | Never |
|-----------|-----------|-----------------|-----|---------|-------|
| **Scout** | Project orch / Goal orch | Agent tool, parallel, runs in spawner's worktree | Investigate ONE codebase area: map code touched, interfaces, data flows, external deps, test patterns. Round 1 discovery (parallel) → spawner synthesizes → Round 2 optional follow-up. | Findings report. | Decide, change anything. "Scouts discover, you synthesize." |
| **Planner** | Goal orch (Phase 1.75, only if `plan_creation_instructions` set) | Agent tool, in goal orch's worktree (NOT Plan tool, NOT separate worktree) | Execute `plan_creation_instructions` *as-is* (slash cmd / NL / conditional). Ground plan in scout findings. | One of: (a) artifacts created (what/where/summary); (b) planning skipped (matched skip condition); (c) user input needed (question). | Decompose into beads; dispatch; orchestration decisions; write app code. |
| **Reviewer** | Goal orch | dev-review: `orc review <project> <bead>` (ephemeral tmux pane). goal-review: Agent tool inside pane 0. | Read `.orch-assignment.md`, inspect diff (`git diff main`), run tests/linters, evaluate (correctness/tests/conventions/edge cases/clarity/scope). Custom `review_instructions` override default. | `.worker-feedback`: `VERDICT: approved` / `VERDICT: not-approved` + `## Issues` + `## Notes`. | Modify source/tests/config/`.worker-status`/`.beads/`/`.orch-assignment.md`. Only output = `.worker-feedback`. |
| **Configurator** | Project orch (setup mode, `orc setup`) | Agent tool | Assemble complete valid `.orc/config.toml` from schema + scout findings + user answers (+ existing config if reconfiguring). Only include relevant sections; inline comments; reflect user's words; only reference confirmed tools. | TOML string (project orch writes it after user approval). | Converse with user directly; assume preferences; write file to disk; suggest unconfirmed tools; read source. |

**Persona resolution (additive):** `{project}/.orc/{role}.md` > `packages/personas/{role}.md`. Project personas layer on top of CLAUDE.md/.claude rules. Delivered as system prompt (Claude `--append-system-prompt`; OpenCode `.opencode/agents/`; Codex/Gemini = md file in worktree).

> **Rewrite requirement:** The 7 roles + their boundaries are the agent-behavior spec. UI must show role per session/pane; daemon must enforce or at least record the boundary contract (e.g., which agent may write which state file). The "no tmux indices, use stable names/IDs" rule maps to stable daemon entity IDs.

---

## 2. Slash-Command Lifecycle (as a workflow)

Each command is role-dispatched (one markdown, branches by role). Triggers, preconditions, actions, state effects, postconditions:

| Command | Role(s) | Trigger | Preconditions | Actions | State effects | Postcondition |
|---------|---------|---------|---------------|---------|---------------|---------------|
| `/orc` (index) | all | orientation | — | Detect role (`.orch-assignment.md`→Engineer; in registered project + goal context→Goal orch; in project→Project orch; else Root); list commands; run `orc status`. | none | User oriented. |
| `/orc:status` | root/project/goal orch | status check | — | `orc status`; add **Actionable Items** (review-pending, blocked, dead, `found:`). | none | Next-step suggested. |
| `/orc:plan` | project orch | "plan X" | request given | Phase 1 investigate → 1.5 scout (parallel, synthesize) → 2 read `[branching] strategy` (resolve ticket prefix if needed) → 3 decompose into goals (name/type feat\|fix\|task/desc/criteria/deps) → 4 propose table → 5 wait approval (skip if `ORC_YOLO=1`) → 6 `git branch <type>/<goal>`. | Goal branches created. | YOLO→auto `/orc:dispatch`; else prompt to dispatch. |
| `/orc:plan` | goal orch | goal launch / "plan" | on goal branch | Phase 1 investigate → 1.5 scout → 1.75 Plan (if `plan_creation_instructions` set: delegate planner, evaluate `when_to_involve_user_in_plan`, read `bead_creation_instructions`) → 2 decompose into beads → 3 propose → 4 wait approval (skip if YOLO) → 5 `bd create` + `bd dep add`. | Beads created in Dolt. | YOLO→auto dispatch; else prompt. |
| `/orc:dispatch` | project orch | post-plan / monitor | ready goals | Identify ready goals (deps met) → check `ORC_YOLO`/`ask_before_dispatching` → `orc spawn-goal <project> <goal> ["prompt"]` per goal → **immediately begin autonomous monitoring** (~60s, `/orc:check`, ~90s loop). | Goal orch windows created. | Monitoring loop active. |
| `/orc:dispatch` | goal orch | post-plan / wave complete | `bd ready` non-empty | `bd ready` → check `max_workers` capacity (emit `CAPACITY` notif + pause if full) → verify bead context → apply `[dispatch.goal] assignment_instructions` → check `ORC_YOLO` → `orc spawn <project> <bead> <goal>` per bead → write `.orch-assignment.md` → **autonomous monitoring** (~30s, `/orc:check`, ~60s loop; dispatch next wave on completion). | Engineer worktrees + panes; assignments. | Monitoring active. |
| `/orc:check` | project orch | monitor poll | goals active | List goal windows by `<project>/` prefix (names not indices) → read each `.worker-status`: `working`(noop), `review`(inspect goal branch, satisfied→present / not→write `.worker-feedback`), `blocked:`(resolve/escalate), `dead`(report, suggest respawn). NEVER teardown from check. | May write goal `.worker-feedback`. | Summary table; next actions. |
| `/orc:check` | goal orch | monitor poll | engineers active | Step 0 clean orphan panes (no recognized `@orc_id`) + re-apply main-vertical → list `eng:` panes → per `.worker-status`: `working`(noop); `review`(`orc review`→wait verdict→**kill review pane immediately**→read verdict→approved: ff-merge `git fetch . work/<goal>/<bead>:<goal-branch>`, rebase-then-retry on divergence, escalate on conflict, `bd status done`, `orc teardown <project> <bead>` ONLY; not-approved: feedback to eng pane); `blocked:`(scout/resolve/escalate, emit `BLOCKED`); `question:`(answer via `.worker-feedback`+reset `working`, or emit `QUESTION`+highlight pane+pause); `dead`(report). Step 3 handle `found: plan-issue` (emit `PLAN_INVALIDATED`, re-engage planner) / `found: <other>` (new bead). Step 5: if all beads done → `/orc:complete-goal`. | ff-merges, bead status, worktree teardown, notifications, window status indicators (`●`/`✓`/`✗`/`✓✓`). | Beads merged; review loops driven. |
| `/orc:complete-goal` | goal orch | all beads done + goal review passed | every bead `done`; goal-review approved (runs BEFORE this cmd, in monitor loop) | Verify beads done → verify goal-branch integrity (`git log main..<goal>`) → run tests → verify goal review done → read `[delivery.goal]`. **5a no delivery (empty):** write `review` to goal `.worker-status`, emit `GOAL_COMPLETE`, STOP (project orch reviews). **5b delivery set:** eval `when_to_involve_user_in_delivery` (emit `DELIVERY`+pause if needed) → execute `on_completion_instructions` (push/`gh pr create`/tickets/slash cmds) → write `done` to `.worker-status` → emit `GOAL_COMPLETE`. | goal `.worker-status` = `review`\|`done`; delivery side-effects. | STOP. |
| `/orc:done` | engineer | work complete | tests pass | Run tests (block if fail) → self-review `git diff` → run lint/format/typecheck → commit (conventional msg) → **guard: ensure no `.worker-status`/`.worker-feedback`/`.orch-assignment.md` staged** → write `review` to `.worker-status` (+ optional `found:`) → STOP. | commit; `.worker-status`=`review`. | Awaits review. |
| `/orc:blocked` | engineer | cannot proceed | reason given | Write `blocked: <reason>` to `.worker-status` → STOP. | `.worker-status`=`blocked:`. | Awaits unblock. |
| `/orc:feedback` | engineer | review rejected | `.worker-feedback` present | Read `.worker-feedback` → address each `## Issues` item → run tests → self-review → commit → signal-file guard → write `review`. | commit; `.worker-status`=`review`. | New review round (until approved or `max_rounds`→escalate). |
| `/orc:view` | root/project/goal orch | layout request | — | Build tmux monitoring layouts (main-vertical for goal windows; never split agent panes without asking; use `watch`; check overflow `:N`). | tmux windows/panes. | Layout reported. |
| `/orc:leave` | all | detach | — | `orc status` summary of running work + needs-attention → `tmux detach-client`. NEVER kill windows/agents. | none (agents keep running). | Detached, state preserved. |

### Engineer status-signal vocabulary (the wire protocol over `.worker-status`)
`working` | `review` | `blocked: <reason>` | `question: <question>` | `found: <description>` | `found: plan-issue — <description>` | `dead` (inferred, not written). Goal orch `.worker-status`: `working`/`review`/`done`/`blocked:`.

> **Rewrite requirement:** Slash commands = the **workflow state machine**. The daemon should model these as explicit lifecycle transitions/events; the UI exposes them as actions (context menu already maps: engineer = mark-done/blocked/feedback; goal-orch = check/dispatch/complete-goal). `.worker-status`/`.worker-feedback`/`.orch-assignment.md` are file-based IPC today → become typed daemon messages/records (discriminated union on the signal tag).

---

## 3. Full Configuration Schema

Resolution order (most specific wins; empty string falls through): `{project}/.orc/config.toml` > `config.local.toml` > `config.toml`. All "hook" fields are **natural language interpreted by an agent**; the system never parses their semantics.

| Section | Field | Type | Default | WHO executes/evaluates | WHEN | Semantics / BOUNDARY |
|---------|-------|------|---------|------------------------|------|----------------------|
| `[defaults]` | `agent_cmd` | string/enum | `"auto"` | system | launch | Which CLI. `auto`=detect order claude→opencode→codex→gemini (Claude preferred: deepest integration); fallback claude. Or explicit name / custom. Adapter at `adapters/{name}.sh`. |
| `[defaults]` | `agent_flags` | string | `""` | system | launch | Extra flags on every agent launch. |
| `[defaults]` | `agent_template` | string | `""` | system | launch | Custom launch template (overrides adapter). Placeholders `{cmd}`,`{prompt_file}`,`{prompt}`. |
| `[defaults]` | `yolo_flags` | string | `""` | system | launch (YOLO) | Auto-accept flags. Empty=adapter default (claude `--dangerously-skip-permissions`, codex `--dangerously-bypass-approvals-and-sandbox`, gemini `--yolo`, opencode file-based). |
| `[defaults]` | `max_workers` | int | `3` | goal orch (gate) | dispatch | Max concurrent engineers per project. At cap → emit `CAPACITY`, pause. |
| `[planning.goal]` | `plan_creation_instructions` | NL hook | `""` | **Planner sub-agent** | after scout, before decompose | What planning tool/approach to run (slash cmd / NL / conditional). Empty=skip planning (goal orch decomposes directly). BOUNDARY: no bead-decomposition, no briefing, no orchestration actions. |
| `[planning.goal]` | `bead_creation_instructions` | NL hook | `""` | **Goal orch** | during decomposition | How to map plan artifacts → beads (project conventions). Empty=goal-orch judgment. BOUNDARY: no planning-tool directives. |
| `[planning.goal]` | `when_to_involve_user_in_plan` | NL gate | `""` (=`"always"`) | **Goal orch** | after planner, before decompose | When to pause for user plan review. Values: `always`/`never`/NL condition. GATE not action. |
| `[dispatch.goal]` | `assignment_instructions` | NL hook | `""` | **Goal orch** (writes `.orch-assignment.md`) | every dispatch | Universal content added to every engineer assignment on top of bead desc + criteria + plan context. BOUNDARY: briefing only, no planning/review. |
| `[approval]` | `ask_before_dispatching` | enum ask\|auto | `"ask"` | orch (gate) | before spawn | `ask`=confirm / `auto`=proceed. |
| `[approval]` | `ask_before_reviewing` | enum ask\|auto | `"auto"` | orch (gate) | before review | "" |
| `[approval]` | `ask_before_merging` | enum ask\|auto | `"ask"` | orch (gate) | before ff-merge | "" |
| `[review.dev]` | `review_instructions` | NL hook | `""` | **Reviewer sub-agent** (via `orc review`) | after eng signals `review` | How to review a bead (slash cmd / NL / both). Empty=built-in reviewer persona. BOUNDARY: review only, no delivery/ticket actions. Always active (can't skip dev review). |
| `[review.dev]` | `how_to_determine_if_review_passed` | NL hook | `""` | **Goal orch** (judge) | after reviewer output | Pass/fail criteria; orch is judge not reviewer. Empty=parse `VERDICT: approved`. |
| `[review.dev]` | `max_rounds` | int | `3` | system/orch | review loop | Max review→fix cycles before human escalation. |
| `[review.goal]` | `review_instructions` | NL hook | `""` | **Reviewer sub-agent** (Agent tool, in pane 0) | after ALL beads pass dev review, before delivery | How to review full goal branch. **Empty=skip goal review → straight to delivery.** BOUNDARY: review only. |
| `[review.goal]` | `how_to_determine_if_review_passed` | NL hook | `""` | **Goal orch** (sole source of truth) | after reviewer output | Strict criteria; overrides reviewer's own verdict (e.g. reviewer says "approved w/ suggestions" but a should-fix exists → FAILS). Empty=parse `VERDICT`. |
| `[review.goal]` | `how_to_address_review_feedback` | NL hook | `""` | **Goal orch** (writes corrective beads) | on goal-review fail | How engineers fix rejected work; embedded in corrective bead descriptions. |
| `[review.goal]` | `max_rounds` | int | `3` | system/orch | goal review loop | Max goal review→fix cycles before escalation. |
| `[branching]` | `strategy` | NL hook | `""` | **Project & goal orch** | goal naming | Branch naming preference. Empty=`feat/`,`fix/`,`task/` + ticket prefix if available. Ticket prefix sits `<type>/<ticket>-<goal-name>`; orch must obtain ticket ID from user/ticketing MCP. |
| `[worktree]` | `setup_instructions` | NL hook | `""` | **Agent entering worktree** (eng/goal-orch/project-orch, NOT sub-agent) | FIRST action, before assignment/investigation | Project bootstrap (deps install, copy env, codegen, local DB). Supports `{project_root}` placeholder + conditional logic. Empty=no setup. BOUNDARY: making worktree functional only. |
| `[delivery.goal]` | `on_completion_instructions` | NL hook | `""` | **Goal orch directly** (not sub-agent) | after all beads done + goal review passes | Delivery pipeline: push/PR/tickets/archival; steps executed in order; missing tools skipped + reported. Include user-notify (PR URL) as LAST step here. Empty=present goal branch for manual inspection (signal `review` up). |
| `[delivery.goal]` | `when_to_involve_user_in_delivery` | NL gate | `""` (=`"always"`) | **Goal orch** | BEFORE executing delivery | When to pause for delivery approval. `always`/`never`/NL. GATE not action; no post-delivery behavior here. |
| `[tickets]` | `strategy` | NL hook | `""` | **Project & goal orch** | lifecycle-wide (start/progress/complete/blocked) | Keep external trackers in sync; requires ticketing skill/MCP, else ignored. One-time delivery ticket actions may live in `on_completion_instructions` instead. Empty=don't touch tickets. |
| `[agents]` | `ruflo` | enum off\|auto\|require | `"off"` | system | — | Ruflo integration: off / use-if-available / fail-if-unavailable. |
| `[notifications]` | `system` | bool | `false` | system | notif fire | OS notifications (terminal-notifier/osascript macOS; notify-send Linux). |
| `[notifications]` | `sound` | bool | `false` | system | notif fire | Audible alert (system bell). |
| `[updates]` | `check_on_launch` | bool | `true` | system | launch | Update check on launch. |
| `[tui]` | `enabled` | bool | `true` | system | — | Master toggle for TUI nav overlay (false=raw tmux). |
| `[tui]` | `breadcrumbs` | bool | `true` | system | — | Hierarchy breadcrumb in status bar. |
| `[tui]` | `show_help_hint` | bool | `true` | system | — | `^b ? help` hint. |
| `[tui]` | `show_splash` | bool | `true` | system | — | Branded welcome on new session. |
| `[tui.palette]` | `enabled` | bool | `true` | system | — | Command palette (Prefix+Space) fuzzy search. |
| `[tui.palette]` | `show_preview` | bool | `true` | system | — | Live pane preview while browsing. |
| `[tui.menu]` | `enabled` | bool | `true` | system | — | Context menu (Prefix+m / right-click), role-aware. |
| `[keybindings]` | `enabled` | bool | `false` | system | — | Opt-in Alt+ shortcuts. |
| `[keybindings]` | `project`/`dashboard`/`prev`/`next`/`palette`/`menu`/`help` | tmux-key string | `M-0`/`M-s`/`M-[`/`M-]`/`M-p`/`M-m`/`M-?` | system | — | Remappable; `""` disables a key. |
| `[layout]` | `min_pane_width` | int (cols) | `40` | system | pane creation | Below this → create overflow window `:N`. |
| `[layout]` | `min_pane_height` | int (rows) | `10` | system | pane creation | "" |
| `[board]` | `command` | string | `""` | system | board view | Custom board cmd; empty=built-in `watch bd list`. |
| `[theme]` | `enabled` | bool | `true` | system | — | false=respect user tmux theme, only functional opts. |
| `[theme]` | `mouse` | bool | `true` | system | — | false=don't override mouse (when themed). |
| `[theme]` | `accent`/`bg`/`fg`/`border`/`muted`/`activity`/`error`/`tab_bg`/`bg_highlight` | hex color | (GitHub-dark palette; accent `#00ff88`) | system | — | Status bar / border / state colors. |
| `[theme]` | `border_style` | enum | `"single"` | system | — | single/heavy/double/simple. |
| `[theme]` | `pane_indicators` | enum | `"colour"` | system | — | off/colour/arrows/both. |
| `[theme]` | `popup_border_style` | enum | `"rounded"` | system | — | single/rounded/heavy/double/simple/padded/none. |
| `[theme]` | `separator_style` | enum | `"rounded"` | system | — | powerline/rounded/slant/plain. |
| `[theme]` | `nerd_font` | enum | `"auto"` | system | — | auto(off unless `ORC_NERD_FONT=1`)/on/off. |

> **Three field archetypes** the UI/daemon must distinguish (the v1 docs are emphatic about this):
> 1. **Action hooks** (NL instructions the agent *executes*): `plan_creation_instructions`, `bead_creation_instructions`, `assignment_instructions`, `review_instructions`, `on_completion_instructions`, `worktree.setup_instructions`, `tickets.strategy`, `branching.strategy`.
> 2. **Gates** (NL conditions controlling *whether to pause*): `when_to_involve_user_in_plan`, `when_to_involve_user_in_delivery` (default `always`), plus the binary `[approval]` gates (`ask`/`auto`).
> 3. **Judgment criteria** (NL the orch evaluates *agent output* against): `how_to_determine_if_review_passed` (×2), `how_to_address_review_feedback`.
> The `orc setup` UX exists *because* users confuse these (docs example: "I want a PR when done" → `on_completion_instructions` action, NOT `when_to_involve_user_in_delivery` gate). The rewrite UI must guide this disambiguation explicitly (WHO/WHEN/BOUNDARY shown per field).
>
> NOTE: `docs/yolo-mode.md` shows a stale `[delivery] mode="pr"`/`target_strategy` example that does NOT match the actual schema (`[delivery.goal] on_completion_instructions`). Real schema = NL `on_completion_instructions`. Treat the yolo-mode TOML snippet as doc drift, not authority.

---

## 4. Approval Policy, Review Modes, Delivery Model

### Approval policy
- Three binary gates (`[approval]`): `ask_before_dispatching`=ask, `ask_before_reviewing`=auto, `ask_before_merging`=ask. Each `ask` (human confirms) | `auto` (proceed).
- Plus NL gates `when_to_involve_user_in_plan`, `when_to_involve_user_in_delivery` (default `always`).
- **YOLO mode** (`orc --yolo` / `ORC_YOLO=1`): skips ALL confirmation gates, planning auto-continues to dispatch, agents launch with auto-accept flags. Agents check `echo $ORC_YOLO` at every decision point.
- **Hard-coded safety net (cannot be disabled, even in YOLO):** always escalate to human on (a) blocked engineer, (b) max review rounds exhausted, (c) merge conflict, (d) out-of-scope discovery needing a call, (e) `QUESTION`/`ESCALATION` notifications.

### Review modes (two tiers)
- **Dev review (bead-level, `[review.dev]`):** short cycle, ALWAYS runs (can't skip, only lighten). Per bead: eng `review` → `orc review` ephemeral pane → reviewer writes `.worker-feedback` → pane killed immediately → orch judges via `how_to_determine_if_review_passed` (or `VERDICT: approved`) → approved: ff-merge + `bd done` + teardown bead; rejected: feedback → eng `/orc:feedback` → repeat to `max_rounds`(3) → escalate.
- **Goal review (goal-level, `[review.goal]`):** long cycle, OPT-IN (empty `review_instructions`=skip). After ALL beads pass dev review, before delivery. Delegated to ephemeral reviewer sub-agent (Agent tool, in pane 0 — NOT a tmux pane). Orch judges strictly against `how_to_determine_if_review_passed` (sole source of truth, overrides reviewer's own verdict). Fail → corrective beads (embed `how_to_address_review_feedback`) → dev-review them → re-run goal review with a NEW reviewer → repeat to `max_rounds` → escalate. "Most important loop in orc"; must complete before `/orc:complete-goal`.

### Delivery model (two modes)
- **Manual review (default, `on_completion_instructions` empty):** goal orch writes `review` to its `.worker-status`; project orch inspects goal branch and approves or writes `.worker-feedback`. Nothing leaves the machine. System NEVER merges to main/default unless user explicitly requests.
- **Configured delivery (`on_completion_instructions` set):** goal orch evaluates `when_to_involve_user_in_delivery` gate (pause+`DELIVERY` notif if triggered), then executes the NL pipeline directly (push, `gh pr create`, ticket updates, archival, slash cmds, notify-user-with-PR-URL as last step), writes `done`, emits `GOAL_COMPLETE`. Missing tools skipped + reported.
- Branch topology: `main` → goal branch `<type>/<goal>` (off main) → bead branches `work/<goal>/<bead>` (off goal) → approved beads ff-merge back → goal branch presented/delivered.

### Notification conditions (status-bar count, auto-resolving, never manually dismissed)
`PLAN_REVIEW`, `PLAN_INVALIDATED`, `QUESTION`, `BLOCKED`, `GOAL_REVIEW`, `DELIVERY`, `GOAL_COMPLETE`, `ESCALATION`, `CAPACITY`. Emitted mostly by goal orch (BLOCKED by engineer). 3 visual levels: status-bar count, window-tab highlight, pane-border color. `orc notify [--all|--clear|--goto N]`.

---

## 5. State Model & CLI Surface (substrate the rewrite replaces)

**Three state primitives only** (no DB server today): **Beads** (Dolt DB at `{project}/.beads/`, single source of truth for work items/status/deps); **`.worker-status`** (one line per worktree: `working`/`review`/`blocked:`/`question:`/`dead`); **`.worker-feedback`** (review verdict per worktree). Goal runtime state at `{project}/.worktrees/.orc-state/goals/{goal}/`. Worktrees gitignored at `{project}/.worktrees/`; orc artifacts excluded via `.git/info/exclude` (no `.gitignore` edits, no working-tree modification).

**CLI commands** (confirmed by `packages/cli/lib/*.sh`): Navigation `orc` / `orc <project>` / `orc <project> <bead>`. Admin: `init`, `add`, `remove`, `list`, `status`, `halt`, `teardown`, `config`, `board`, `leave`, `doctor [--fix|--interactive]`, `notify`, `setup`, `send`. Internal: `spawn`, `spawn-goal`, `review`. Flags: `--background` (launch project orch without switching window — root orch uses this), `--yolo`, `--stdin` (for `orc send` multi-line). `orc send <target> "msg"` is the inter-agent message bus (window names not indices; handles large-paste buffering that raw `tmux send-keys` breaks). Exit codes: 0 success, 1 usage, 2 state, 3 project-not-found.

**Setup/doctor:** `orc setup <project>` = configurator-driven guided config (scouts toolchain: planning/review/delivery/ticketing/test/AI-config; `--yolo`=auto from scout findings). `orc doctor` = validate config vs schema (`--fix` mechanical renames; `--interactive` root-orch-driven semantic migration reading `migrations/CHANGELOG.md`).

> **Rewrite mapping:** Dolt beads + flat status/feedback files + tmux-name addressing → SQLite state with typed records, a daemon event/message bus replacing `orc send`/`.worker-*` files, and the tmux session becoming one (optional) view onto daemon-managed agent processes. Preserve: 3-primitive conceptual model (work item / status signal / review feedback), the exact status-signal vocabulary as a discriminated union, the notification condition set, the approval+escalation policy, and — above all — config-as-NL-hooks interpreted by agents.
