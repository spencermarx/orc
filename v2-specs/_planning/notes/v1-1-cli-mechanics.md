# V1 CLI Mechanics & State Model — Domain Extraction

Source: shipped v1 bash CLI (`packages/cli/bin/orc`, `packages/cli/lib/*.sh`) + control-plane markdown
(`packages/commands/_canonical/*.md`, `packages/personas/*.md`) + `config.toml`.

Goal: extract **product behavior the daemon rewrite must preserve**, separating it from the
bash/tmux-pane **implementation incidentals** to be replaced. Every mechanic is labeled
**[ESSENTIAL]** (domain behavior to keep) or **[INCIDENTAL]** (bash/tmux/pane-specific, replace).

The single most important architectural truth of v1: **the orchestration logic does NOT live in the
bash CLI.** The bash is dumb plumbing (create worktree, split pane, send text, read a file). The actual
state machine — poll statuses, run review, ff-merge, escalate, count rounds — lives in
**markdown slash commands interpreted by agents** (`check.md`, `dispatch.md`, etc.). In the daemon
rewrite this logic MUST become real, typed engine code; the agent-interpreted markdown control flow is
itself an INCIDENTAL of the v1 "shell + markdown control plane" substrate.

---

## 1. Command Surface & Positional Routing

`bin/orc` parses global flags (`--yolo`→`ORC_YOLO=1`, `--background/--bg`→`ORC_BACKGROUND=1`,
`--help`, `--version`), then routes:

- **No args** → root orchestrator (`start.sh orc_start`). CWD-aware: if `pwd` is inside a registered
  project, prompts "start at project level?".
- **Reserved name** (`_is_reserved_name`) → sources `lib/<cmd>.sh`. Reserved set:
  `init add remove list start spawn spawn-goal review board status halt teardown config leave doctor notify setup send`.
- **`orc <project>`** → project orchestrator (create or attach).
- **`orc <project> <bead>`** → attach to the bead's tmux window (navigation only — must already exist).

Exit codes: `0` OK, `1` usage, `2` state error, `3` project-not-found.

- **[ESSENTIAL]** The four navigation targets (root / project / goal / bead) and the addressing model:
  a request is addressed by `(project, goal, bead)` tuple. The notion that "navigate to X" and
  "create X" are the same verb (idempotent open-or-attach).
- **[ESSENTIAL]** Distinction between *navigation* (positional) and *admin* (named verbs:
  add/remove/list/status/halt/teardown/config/board/notify/setup) and *internal* lifecycle
  (spawn/spawn-goal/review).
- **[ESSENTIAL]** YOLO mode = skip all human approval gates; a session-wide flag inherited by children.
- **[INCIDENTAL]** Positional-vs-reserved string parsing, `_is_reserved_name` collision avoidance
  (only needed because projects share a namespace with subcommands on a CLI). The daemon has a typed
  API surface; project keys live in their own namespace.
- **[INCIDENTAL]** ORC_YOLO propagated via `tmux set-environment`; CWD detection from `pwd`.

### Registry (`projects.toml`, `add.sh`/`remove.sh`/`list.sh`)
`orc add <key> <path>` validates path, appends `[projects.<key>] path=...`, **bootstraps beads
(`bd init`)** if `.beads` missing, adds orc runtime paths to `.git/info/exclude`, then offers guided
`orc setup`.
- **[ESSENTIAL]** Project registry = `{key → absolute path}`. On registration: ensure work-tracking DB
  exists, ensure orc runtime artifacts are git-excluded, offer config setup.
- **[INCIDENTAL]** TOML file format; `.git/info/exclude` mechanism; that beads is the tracker (the
  *concept* of a work-item store is essential; Dolt/`bd` is a pluggable backend — but see §3).

---

## 2. Worktree Lifecycle & Branch Topology

### Branch topology (3 tiers): `main → goal → bead`
```
main ───────────────────────────────────────────→
  └── feat/<goal>  (or fix/<goal>, task/<goal>)  ← goal branch
        ├── work/<goal>/<bead>  → ff-merge → goal branch
        └── work/<goal>/<bead>  → ff-merge → goal branch
```
- **Goal branch**: `<prefix>/<goal-name>` where prefix ∈ {`feat/`,`fix/`,`task/`} chosen by goal *type*
  (`_goal_branch_prefix`; `feat|feature`→feat, `fix|bugfix`→fix, else task). Created off current HEAD
  (or a base) by `_create_goal_branch` / the planner. `[branching] strategy` is natural-language
  guidance (e.g. inject Jira ticket prefix → `fix/WEN-889-...`).
- **Bead branch**: `work/<goal>/<bead>`, created via `git worktree add -b work/<goal>/<bead> <goal-branch>`
  (branches *from the goal branch*, not main). Legacy no-goal mode used `work/<bead>` off HEAD.
- **`_find_goal_branch`**: given a goal name, probes the three prefixes to resolve the actual branch;
  tolerates being handed the full branch (strips prefix). Goal name is the stable key; branch is derived.

### Worktrees (all under gitignored `{project}/.worktrees/`)
- **Project-orch worktree**: `.worktrees/.project-orch` — `--detach` at default branch HEAD
  (`_ensure_project_orch_worktree`). Isolates the project orchestrator from the dev's main checkout.
- **Goal-orch worktree**: `.worktrees/goal-<goal>` — checked out to the goal branch.
- **Engineer worktree**: `.worktrees/<bead>` — checked out to `work/<goal>/<bead>`.
- On engineer spawn: writes `bd show <bead>` → `.orch-assignment.md`, `working` → `.worker-status`.

### FF-merge (`_merge_bead_to_goal`)
Approved bead is merged into its goal branch via `git fetch . <bead-branch>:<goal-branch>`
(fast-forward update of the goal ref *without checking it out* — the goal-orch worktree stays on the
goal branch). If FF fails (diverged) → control plane says rebase bead onto goal, retry; if rebase
conflicts → **escalate to human**. Never auto-merges to main.

### Teardown (`teardown.sh`) — hierarchical
- **bead**: kill eng pane (+ its review pane), `git worktree remove --force`, `git branch -D` the
  actual branch.
- **goal**: tear down every `work/<goal>/*` engineer, kill goal window (+overflow), remove goal-orch
  worktree, delete leftover `work/<goal>/*` branches, kill goal pane in project window, delete the
  goal branch, `rm -rf` goal status dir.
- **project**: tear down all goals + legacy beads, remove `.orc-state`, kill project window+overflow,
  remove project-orch worktree, kill board window, delete *all* `feat/ fix/ task/ work/` branches.
- **all (nuclear)**: teardown each project, kill tmux session, delete notification log.
- Confirmation prompt unless `--force` or `ORC_YOLO=1`.

- **[ESSENTIAL]** The whole 3-tier branch topology and isolation model: project orch, each goal, and
  each bead get an **isolated git worktree+branch**; beads branch from their goal branch; approved beads
  **fast-forward merge** into the goal branch; goal branches are presented/delivered but **never merged
  to main without explicit user request**. Goal *type* → branch prefix. Goal name is the stable
  identity, branch derived.
- **[ESSENTIAL]** FF-merge semantics + the diverged→rebase→retry→conflict→escalate ladder.
- **[ESSENTIAL]** Hierarchical teardown semantics (bead ⊂ goal ⊂ project ⊂ all), confirmation gating,
  and that teardown must stop the agent *before* removing its worktree (ordering matters: kill window
  then remove worktree). Teardown removes worktree + branch + state atomically per node.
- **[ESSENTIAL]** Worktree bootstrap injects `[worktree] setup_instructions` ("run pnpm install, copy
  .env") as the agent's FIRST action, and `.orch-assignment.md` carries the bead spec.
- **[INCIDENTAL]** That isolation is implemented as *git worktrees on disk* under `.worktrees/`. The
  daemon may keep git worktrees (likely will — agents need a real checkout) but the directory layout,
  `.project-orch`/`goal-`/`<bead>` naming, and the `git fetch . src:dst` trick are implementation.
- **[INCIDENTAL]** `git branch -D` cleanup loops, `.git/info/exclude`, the `work/*//*` guard regexes,
  legacy no-goal `work/<bead>` path (dead in v2).

---

## 3. Beads Integration (Work Tracking)

- `bd` (Dolt/MySQL-compatible DB at `{project}/.beads/`). `orc add` runs `bd init`.
- Bead IDs (`bd-XXXX`) are the unit-of-work primitive. `bd create --title --desc`, `bd ready`
  (deps satisfied + unassigned), `bd list`, `bd status <bead> done`, `bd show <bead>` (→ assignment),
  `bd show --short` (→ pane title). Dependencies between beads gate dispatch waves.
- Board view (`board.sh`): user `[board] command`, else `abacus` on the DB, else `watch bd list`.

- **[ESSENTIAL]** A **work-item store** with: per-item id/title/description/acceptance-criteria/status,
  inter-item **dependencies**, a **ready** query (deps met + unassigned), and a terminal **done**
  status. Beads are "the only state" for *work decomposition*. Dependency-gated wave dispatch is
  domain behavior.
- **[ESSENTIAL]** Goals decompose into beads; beads decompose a goal; the orchestrator marks a bead
  `done` only after review-approved ff-merge.
- **[INCIDENTAL]** That the store is Beads/Dolt and accessed by shelling out to `bd`. The daemon owns
  SQLite state and should model work-items as first-class typed rows; whether it keeps `bd` as an
  external tracker or absorbs it is an open design choice (see Open Questions). Board rendering is
  fully incidental.

---

## 4. The THREE State Primitives

State model uses exactly three primitives (per CLAUDE.md, confirmed in code):

### (a) Beads — work decomposition + status (§3). Owned by orchestrators.

### (b) `.worker-status` — single-line worker signal (plain text file at worktree root)
Engineer worktree: `{project}/.worktrees/<bead>/.worker-status`.
Goal: `{project}/.worktrees/.orc-state/goals/<goal>/.worker-status`.
Exact values (the wire enum) — written by the worker, read by its parent orchestrator:

| Value | Meaning | Writer | Reader |
|-------|---------|--------|--------|
| `working` | actively implementing (initial state on spawn) | engineer/goal-orch | parent |
| `review` | work complete, request review | engineer/goal-orch | parent |
| `blocked: <reason>` | cannot proceed; reason inline after colon | engineer/goal-orch | parent |
| `question: <question>` | needs clarification; answer returns via `.worker-feedback` | engineer | goal-orch |
| `done` | terminal/delivered (goal-orch after configured delivery) | goal-orch | project-orch |
| *(file missing / agent dead)* | treated as `unknown` → "dead" | — | parent |
| optional 2nd line `found: <desc>` | out-of-scope discovery or `found: plan-issue — <desc>` | engineer | goal-orch |

Status-bar/dashboard aggregation maps: `working`→●, `review`→✓, `blocked`→✗, `done`→✓done,
`unknown`→✗dead. `_format_elapsed` derives age from file mtime.

### (c) `.worker-feedback` — review output / answer channel (file at worktree root)
- Reviewer writes a **structured verdict**: `VERDICT: approved` or `VERDICT: not-approved` + `## Issues`
  / `## Notes`. Round count is derived by `grep -c '^VERDICT:'` over the file's history (each round
  appends a verdict).
- Also the **answer channel**: goal-orch writes the answer to a `question:`/`blocked:` here; engineer
  reads it via `/orc:feedback` and resumes (status reset to `working`).
- Goal tier mirrors this at `.orc-state/goals/<goal>/.worker-feedback` (project-orch → goal-orch).

- **[ESSENTIAL]** The three-primitive model itself: **work-items (beads)**, a **per-worker status
  signal** (the enum above with inline reason/question/found payloads), and a **per-worker feedback/
  answer channel** carrying structured review verdicts + answers. The exact status enum and the
  approved/not-approved verdict + max-rounds round-counting are domain-essential and must map to typed
  daemon states/events.
- **[ESSENTIAL]** Two-tier symmetry: the same status/feedback protocol governs engineer↔goal-orch AND
  goal-orch↔project-orch (the goal's status lives in `.orc-state/goals/<goal>/`).
- **[ESSENTIAL]** Ownership/ACL invariants: engineer owns `.worker-status` (not feedback/assignment);
  reviewer owns only `.worker-feedback` (never status/beads/assignment); orchestrator owns beads +
  assignment + clears blocks. These are real domain authorization rules.
- **[ESSENTIAL]** `found:`/`question:`/`blocked:` payloads carry structured orchestrator-actionable
  data (out-of-scope discovery → new bead; plan-issue → re-plan; question → answer; block → unblock).
- **[INCIDENTAL]** That these are **plain-text files polled from disk**, the single-line/second-line
  encoding, mtime-as-timestamp, grep-counting verdicts, and the `.orc-state/goals/<goal>/` directory
  layout. The daemon should model these as typed event streams / rows with explicit timestamps and
  round counters — no file polling, no string parsing.
- **[INCIDENTAL]** `.orch-assignment.md` as a *file* (the assignment *content* — bead spec + assignment
  instructions — is essential; the markdown file is the transport).

---

## 5. tmux Session / Window / Pane Layout — [LARGELY INCIDENTAL]

Single tmux session `orc`. Windows: `orc` (root), `status` (dashboard loop), `<project>` (project
orch, pane 0), `<project>/<goal>` (goal orch pane 0 + engineers split right via main-vertical),
`<project>/board`. Pane titles are the discovery key: `goal: <name>`, `eng: <bead>`,
`review: <project>/<bead> R<n>`; stable `@orc_id` user-option backs discovery so agent CLIs can't
clobber it. `@orc_status`/`@orc_short` user options render status glyphs/short names in the tab strip.

**Overflow windows (`:N`)**: when a window can't fit another pane above `layout.min_pane_width`(40) /
`min_pane_height`(10), `_tmux_pane_target` creates `<window>:2`, `:3`… (gap-filling). Review pane =
vertical 40% split *below* its engineer pane; destroyed after each round so the engineer reclaims space.

Agents are launched by writing a persona+initial-task into a system prompt, kicking off with a "Begin."
user message via `tmux load-buffer`+`paste-buffer`+`Enter` (`send.sh`/`_tmux_send`) — **NOT** `claude -p`.
Adapters (`adapters/{claude,codex,gemini,opencode,generic}.sh`) abstract per-CLI launch flags, persona
injection, yolo flags, command install.

- **[ESSENTIAL — the *capability*, not tmux]**: a **persistent multiplexed view** where each
  orchestrator/engineer/reviewer has its own live terminal surface the user can attach to and watch; a
  **hierarchy view** (root → project → goal → engineers + ephemeral reviewer); **liveness detection**
  (is the agent process alive vs dead/exited); the ability to **drive an interactive agent by sending
  it text/messages** (the explicit design choice: message a live agent, never `-p` one-shot); and
  **identity-stable addressing** of each surface independent of display ordering.
- **[ESSENTIAL]** Aggregate health rollup for the dashboard (counts of working/review/blocked/dead per
  project, grouped under their goal) and per-worker elapsed time.
- **[INCIDENTAL]** EVERYTHING tmux: windows/panes/overflow `:N`, main-vertical layout, 60/40 sizing,
  min-pane thresholds, pane-title/`@orc_id`/`@orc_short`/`@orc_status` discovery, the theme conf,
  palette/menu/chooser/help TUI overlays, breadcrumb status-left, `load-buffer`/`paste-buffer` send,
  pane registry under `$TMPDIR`, splash, keybindings. The desktop+mobile UI replaces all of it. The
  daemon still wraps each agent in a pty/tmux for the terminal relay, but layout/overflow/pane-math is
  gone — UI does layout.
- **[INCIDENTAL]** Adapter scripts as *bash* — but the **adapter abstraction** (per-CLI launch
  command, persona-injection style, yolo flags, command-install) is **[ESSENTIAL]**: multi-CLI support
  (claude/codex/gemini/opencode/custom) is a product feature.

---

## 6. The Review Loop — [ESSENTIAL behavior, INCIDENTAL transport]

Bead-level (dev) review, driven by `check.md` + goal-orchestrator persona:
1. Engineer `/orc:done` → tests, self-review, lint, commit, write `review` to `.worker-status`, STOP.
   (Guards against committing the three signal files.)
2. Goal-orch detects `review` → `orc review <project> <bead>` spawns an **ephemeral reviewer** in a
   review pane (subject to `ask_before_reviewing`). Round number = `#VERDICT lines + 1`.
3. Reviewer reads `.orch-assignment.md`, runs `git diff main`, runs tests, writes
   `VERDICT: approved|not-approved` (+Issues/Notes) to `.worker-feedback`, exits.
4. Goal-orch **immediately tears down the review pane** (ephemeral invariant), reads verdict, judged by
   `[review.dev] how_to_determine_if_review_passed` if set, else parse `VERDICT:`.
   - **approved** → (gated by `ask_before_merging`) ff-merge bead→goal, `bd status <bead> done`,
     `orc teardown <project> <bead>` (bead only — NEVER the goal).
   - **not-approved** → feedback already in `.worker-feedback`; trigger engineer `/orc:feedback`
     (read → fix → commit → re-signal `review`).
5. Loop until approved or `[review.dev] max_rounds` (default 3) → **escalate to human**.

Goal-level review (`[review.goal]`): after ALL beads done, before delivery, an ephemeral reviewer runs
in the goal-orch's own pane (Agent tool, not a tmux pane). Same approved/round/escalate machinery,
`how_to_address_review_feedback` spawns corrective beads. Empty `[review.goal] review_instructions` →
skip goal review.

- **[ESSENTIAL]** Full loop: signal→review→verdict→(merge+done | feedback→fix→re-signal)→cap at
  max_rounds→escalate. Reviewer is **ephemeral** and **read-only** (never edits source/status/beads).
  Two review tiers (dev per-bead, goal per-deliverable), each with `review_instructions`,
  `how_to_determine_if_review_passed`, `max_rounds`. Orchestrator (not reviewer) is the judge of
  pass/fail. `review_instructions` is pluggable (slash command or NL).
- **[INCIDENTAL]** Review pane as a 40% vertical tmux split; verdict transported as a file parsed by
  grep; round count via grep -c; "tear down the pane immediately"; the agent-interpreted markdown that
  *drives* the loop. In the daemon this is a real reviewer task spawned/awaited by the engine with a
  typed verdict and a round counter column.

---

## 7. Approval Gates — [ESSENTIAL]

`[approval]` three binary gates, each `"ask"` (human confirm) | `"auto"` (proceed):
`ask_before_dispatching` (default ask), `ask_before_reviewing` (default auto),
`ask_before_merging` (default ask). `_check_approval <action>` reads the gate; `ORC_YOLO=1` bypasses
all. CLI maps `spawn`→dispatching, `review`→reviewing, `merge`→merging.
**Always escalates regardless of gates on**: blocked engineers that can't be unblocked, max review
rounds hit, merge conflicts, out-of-scope/architectural discoveries.

- **[ESSENTIAL]** Three configurable approval gates at dispatch / review / merge, ask|auto, plus a
  global yolo override, plus the **always-escalate** conditions (these are unconditional, not gated).
- **[ESSENTIAL]** Delivery policy: `[delivery.goal] on_completion_instructions` empty → present goal
  branch for manual inspection (goal signals `review`); set → goal-orch executes pipeline (push/PR/
  ticket) directly, gated by `when_to_involve_user_in_delivery` (default "always"), then signals `done`.
  Never merges to main unless user asks.
- **[INCIDENTAL]** `read -r answer` y/N prompts; `_check_approval` returning nonzero to abort a bash
  subcommand; tmux env propagation of yolo. Config *resolution* (project `.orc/` > local > global) is
  essential policy layering; the TOML 3-file parse is incidental.

---

## 8. Halt / Notifications

- **`orc halt <project> <bead>`** (`halt.sh`): sends `C-c` to the engineer pane (graceful interrupt),
  not a kill. Finds pane by `eng: <bead>` title.
  - **[ESSENTIAL]** Halt = interrupt a running agent without destroying its worktree/state (distinct
    from teardown). The daemon needs a "stop/interrupt this agent" command separate from teardown.
  - **[INCIDENTAL]** `tmux send-keys C-c`.
- **Notifications** (`_orc_notify`/`notify.sh`): append-only log at `$TMPDIR/orc-state/notifications.log`,
  lines `<ts> <LEVEL> <scope> "<msg>"`. Levels: `PLAN_REVIEW PLAN_INVALIDATED QUESTION BLOCKED
  GOAL_REVIEW DELIVERY GOAL_COMPLETE ESCALATION CAPACITY RESOLVED`. Scope = `project/goal[/bead]`.
  Active = no later `RESOLVED` for the same scope (auto-resolution by scope match). Optional OS
  notification (terminal-notifier / notify-send) gated by `[notifications] system`/`sound`.
  `--all`/`--clear`/`--goto N`; goto navigates to the scope's window.
  - **[ESSENTIAL]** A **condition-based notification model**: levels (the enum above), scoped to a
    node, **auto-resolving** when the condition clears (resolve-by-scope), with active vs history
    views and "jump to the relevant node". This is a real product surface (desktop+mobile push).
  - **[INCIDENTAL]** Append-only text log, awk parsing, scope-string matching, terminal-notifier.

---

## 9. Agent Hierarchy & Roles (control-plane personas) — [ESSENTIAL]

Four standing tiers + ephemeral sub-agents:
- **Root orchestrator** (optional, cross-project, conversational).
- **Project orchestrator** — decomposes request → goals (`/orc:plan`), dispatches goal-orchs
  (`/orc:dispatch`), polls goal statuses (`/orc:check`), reviews goal deliverables. Never codes.
- **Goal orchestrator** — owns one goal/branch/worktree; plans beads, dispatches engineers, runs the
  dev-review loop, ff-merges, runs goal review, triggers delivery (`/orc:complete-goal`).
- **Engineer** — one bead, one worktree; implement → `/orc:done`.
- **Ephemeral**: planner (goal→beads decomposition, possibly via `plan_creation_instructions` tool like
  `/openspec:proposal`), scout (parallel codebase investigators — orchestrators don't read code
  themselves), reviewer, configurator.

- **[ESSENTIAL]** The role taxonomy + responsibility boundaries (orchestrators orchestrate, never code;
  engineers code one bead; reviewers are read-only; scouts investigate; planner decomposes). Capacity
  limit `defaults.max_workers` (default 3) gating dispatch waves → `CAPACITY` notification. Dispatch is
  **dependency-gated waves**: dispatch ready beads, on wave completion re-query `bd ready`.
- **[ESSENTIAL]** Persona resolution layering (`{project}/.orc/<role>.md` > default) and that personas
  are **additive** to the project's own AI config; `[planning]`/`[dispatch]`/`[review]`/`[delivery]`/
  `[tickets]`/`[branching]`/`[worktree]` are NL config hooks interpreted by the relevant role.
- **[INCIDENTAL]** That the orchestration logic is *authored as markdown slash commands interpreted by
  an agent at runtime*. In the daemon, the deterministic parts of `check`/`dispatch`/`complete-goal`
  (poll, ff-merge, count rounds, escalate, mark done, spawn next wave) become real engine code;
  agent-interpreted NL is reserved for genuinely-NL hooks (plan/review/delivery instructions).
- **[INCIDENTAL]** Ruflo MCP optional enhancer; the "Begin." kickoff convention; scout-as-subagent
  mechanism.

---

## 10. DOMAIN STATE MACHINE (what the daemon must implement)

Three nested state machines (Engineer ⊂ Goal ⊂ Project), plus the work-item (bead) lifecycle. States
are typed; transitions are events; signals are the data carried. No file polling — transitions are
driven by agent-emitted events + engine actions.

### 10.1 Bead (work-item) lifecycle
```
proposed ──(user approves plan)──→ created
created  ──(deps satisfied)──────→ ready
ready    ──(dispatch)────────────→ assigned/in-progress   (≡ engineer.working)
in-progress ──(review approved + ff-merge)──→ done
in-progress ──(blocked/abandoned)──→ blocked | (teardown)→ removed
```
`ready` requires deps(bead) all `done`. `done` is set ONLY after review-approved ff-merge.

### 10.2 Engineer state machine (per bead worktree)
```
SPAWNED ─→ WORKING ─┬─→ REVIEW ─→ [reviewer verdict]
                    │               ├─ approved → (gate: merge) → MERGED → DONE → (teardown) GONE
                    │               └─ not-approved (round < max) → FEEDBACK → WORKING (re-signal)
                    │                                (round = max)  → ESCALATED(human)
                    ├─→ BLOCKED(reason) ─→ (orch unblock) → WORKING | (escalate) ESCALATED
                    ├─→ QUESTION(q) ─→ (orch answers via feedback) → WORKING | ESCALATED
                    └─→ DEAD (process exited, status stale) ─→ (respawn | teardown)  [needs human]
```
Events in: `signal(review|blocked:r|question:q|working)`, `found:<disc>`, `verdict(approved|not)`,
`process_exit`. Engine actions: `spawn`, `launch_review` (gate ask_before_reviewing),
`ff_merge`+`mark_done` (gate ask_before_merging), `send_feedback`, `unblock`(reset→working),
`escalate`, `teardown`. Round counter persisted; `max_rounds` default 3.
`found:` → engine: out-of-scope→create bead; `plan-issue`→re-plan goal.

### 10.3 Goal state machine (per goal branch/worktree)
```
PLANNING ─(beads approved+created)─→ DISPATCHING ─→ MONITORING
   MONITORING loops dev-review per bead (10.2) for all beads.
   all beads DONE ─→ GOAL_REVIEW (if [review.goal] set; else skip)
       GOAL_REVIEW approved ─→ DELIVERING
       GOAL_REVIEW not-approved (round<max) → corrective beads → DISPATCHING
       GOAL_REVIEW (round=max) → ESCALATED
   DELIVERING:
       on_completion empty → status=REVIEW (present branch) ─→ (project-orch verdict) DONE | feedback→DISPATCHING
       on_completion set  → (gate when_to_involve_user) run pipeline → status=DONE
```
Goal exposes its own `status` (working|review|done|blocked) upward to the project orch — i.e. a goal is
itself a "worker" to the project tier, reusing 10.2's protocol one level up.

### 10.4 Project state machine
```
IDLE ─(/plan: request→goals, user approves)─→ GOALS_CREATED
GOALS_CREATED ─(/dispatch, gate ask_before_dispatching, deps-gated)─→ MONITORING
MONITORING: poll each goal's status (10.3 rollup), handle review/blocked/dead/found per goal.
   goal REVIEW → project-orch inspects goal branch (git log/diff main..goal):
       satisfied → present to user (DO NOT teardown — user decides)
       not → write goal feedback → goal re-enters DISPATCHING
All goals delivered → project idle/await user.
```

### 10.5 Cross-cutting invariants (must hold in the daemon)
- **Capacity**: active engineers ≤ `max_workers`; at cap → `CAPACITY` notify + pause dispatch (never
  auto-edit config).
- **Approval gates**: dispatch / review / merge each ask|auto; yolo bypasses; escalation conditions
  (unresolvable block, max rounds, merge conflict, out-of-scope architectural) ALWAYS surface to human
  regardless of gates.
- **Never merge to main** without explicit user request; goal branches are the integration point.
- **Teardown ordering**: stop agent before removing its worktree; teardown is hierarchical and
  user-gated (the orchestrator NEVER tears down a goal/worktree autonomously from a poll — only beads
  after merge; goals/projects are user decisions).
- **Ownership/ACL**: status owned by worker; feedback by reviewer/parent; beads+assignment by
  orchestrator; reviewer is read-only on source.
- **Notifications**: condition-scoped, auto-resolve when condition clears.
- **Two-tier recursion**: engineer↔goal-orch and goal-orch↔project-orch share the identical
  status/feedback/review protocol — model it once, instantiate per tier.
