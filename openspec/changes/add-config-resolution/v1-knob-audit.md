# The v1 knob audit — every `notes/v1-2-domain-config.md` §3 knob accounted for

> Task 1.5's witness: each v1 knob **maps** to a field of the new `.orc/config` schema (resolved by
> `daemon/api/src/config.rs`), is **owned by a named sibling change**, or is **recorded as
> intentionally dropped** — nothing silently vanishes. Resolution: `{project}/.orc/config` >
> `{project}/.orc/config.local` > `{root}/config` (TOML content, extensionless), Option-merged.

## Mapped — typed mechanics

| v1 knob | New home | Notes |
|---|---|---|
| `ORC_YOLO` / `--yolo` (yolo mode) | `posture = "yolo" \| "interactive"` | Posture is config (one home); the column is a projection via `ProjectConfigResolved`. |
| `[defaults] agent_cmd` | `[defaults] agent_cmd` → `OrchestrationConfig.harness` | `auto`-detection dropped (see below); explicit harness names only. |
| `[defaults] agent_flags` | `[defaults] agent_flags` (array) → `LaunchConfig.agent_flags` | Typed `Vec<String>` (v1 was a space-split string); the adapter structurally drops headless flags. |
| `[defaults] agent_template` | `[defaults] agent_template` → `LaunchConfig.template` | Carried on the launch knobs; template *application* lands with the multi-harness launch polish. |
| `[defaults] yolo_flags` | `[defaults] yolo_flags` (array) → `LaunchConfig.yolo_flags` | Overrides the adapter's recorded per-harness yolo default when non-empty. |
| `[defaults] max_workers` | `[defaults] max_workers` → `OrchestrationConfig.max_workers` | **Per-project, one home** — dispatch reads `config_for(project)`; `HealthPolicy` keeps timing only. |
| `[approval] ask_before_dispatching` | `[approval] ask_before_dispatching` → `gates.dispatch` | `ask`/`auto`, parsed loud at the edge. |
| `[approval] ask_before_reviewing` | `[approval] ask_before_reviewing` → `gates.review` | |
| `[approval] ask_before_merging` | `[approval] ask_before_merging` → `gates.merge` | |
| `[review.dev] max_rounds` | `[review.dev] max_rounds` → `max_review_rounds` | |
| `[review.goal] max_rounds` | `[review.goal] max_rounds` → `max_goal_rounds` | |

## Mapped — opaque NL hooks (routed verbatim, never parsed)

| v1 knob | New home | Consumer |
|---|---|---|
| `[planning.goal] bead_creation_instructions` | `RoutedHooks.bead_creation` | The captain's decomposition (3b's board flow routes it). |
| `[planning.goal] when_to_involve_user_in_plan` | `involve_in_plan: InvolveGate` | The fold's Plan gate (typed at the edge: always/never/condition). |
| `[dispatch.goal] assignment_instructions` | `assignment_brief: Option<Hook>` | The fold's brief composer. |
| `[review.dev] review_instructions` | `dev_review: Option<Hook>` | The reviewer's kickoff brief (`None` = built-in persona). |
| `[review.dev] how_to_determine_if_review_passed` | `RoutedHooks.dev_review_judgment` | Judgment criteria (the typed verdict is mechanical today; the hook is routed by the review polish/M2). |
| `[review.goal] review_instructions` | `goal_review: Option<Hook>` | `None` = the typed **skip** (absent ≠ explicitly-off holds across tiers). |
| `[review.goal] how_to_determine_if_review_passed` | `RoutedHooks.goal_review_judgment` | M2 (`add-goal-review-gate`) routes it. |
| `[review.goal] how_to_address_review_feedback` | `RoutedHooks.goal_review_feedback` | Embedded in corrective beads (M2 routes it). |
| *(new)* goal-review involvement | `involve_in_goal_review: InvolveGate` | **The field `add-goal-review-gate` consumes** (v1 had no goal-review gate; added per the field set). |
| `[branching] strategy` | `branching: Option<Hook>` | Routed at goal creation. |
| `[worktree] setup_instructions` | `worktree_setup: Option<Hook>` | The engineer's FIRST action in the brief. |
| `[delivery.goal] on_completion_instructions` | `delivery: Option<Hook>` | `None` = manual branch presentation (the typed off). |
| `[delivery.goal] when_to_involve_user_in_delivery` | `involve_in_delivery: InvolveGate` | |
| `[tickets] strategy` | `RoutedHooks.tickets` | Routed lifecycle-wide once a ticketing consumer exists. |

## Owned by a named sibling

| v1 knob | Owner |
|---|---|
| `[planning.goal] plan_creation_instructions` | `add-rewrite-phase-3b-co-planning-board` — the board replaces the v1 planner flow; the planning hook's shape belongs to its state machine. |
| `[board] command` | 3b — the co-planning board is a first-class UI surface, not a `watch bd list` shell-out; the **roster** (`[board] roster`, defined here) is its config. |
| *(new)* `[budgets] workspace_monthly_cap_usd` (root-tier-only), `project_cap_usd`, `alert_threshold` | Defined **here** (`BudgetConfig`); consumed by `add-rewrite-phase-3c-cost`. v1 had no budget knobs. |

## Recorded as intentionally dropped

| v1 knob | Why |
|---|---|
| `agent_cmd = "auto"` (detection order claude→opencode→codex→gemini) | The default IS Claude (the documented preference); the daemon never guesses an installed CLI — an explicit harness name or the default, never detection magic. |
| `[agents] ruflo` | v1-specific tool integration with no rewrite counterpart. |
| `[notifications] system` / `sound` | OS notification delivery is the Phase 4–5 app shell's concern (Tauri), not daemon config. |
| `[updates] check_on_launch` | The v1 bash CLI's updater; the daemon/app have their own packaging/update story. |
| `[tui].*`, `[tui.palette].*`, `[tui.menu].*`, `[keybindings].*`, `[layout].*`, `[theme].*` | The entire v1 tmux TUI layer (palette, menus, key maps, pane themes) is replaced by the React app (design spec); tmux is transport + attach surface, not chrome. |
