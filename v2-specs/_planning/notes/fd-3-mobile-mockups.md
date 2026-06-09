# FD-3 — Mobile UI Mockup Catalog

Source: `v2-specs/mockups/mobile/` (15 PNGs, all iPhone-frame renders, dark theme, status bar `9:41`).
Scope: greenfield Orc rewrite (Tauri 2 + React + Tailwind v4). Catalog of the mobile surface, mobile-specific patterns, desktop deltas, codebase-target implications, and domain-vocabulary mapping.

> NOTE: read purely from the mobile mockups + desktop filenames. Desktop mockup *contents* not deeply read here — desktop deltas inferred from the parallel filename set (`v2-specs/mockups/desktop/`) and from on-screen affordances. Treat desktop-delta claims as M-confidence pending FD on desktop set.

---

## 1. Global Mobile Chrome

**Bottom tab bar (persistent, 4 tabs)** — appears on all top-level screens (Hub, Inbox, Search, Settings list). Tabs: **Hub** (grid icon), **Inbox** (tray icon, carries a numeric badge e.g. `3`), **Search** (magnifier), **Settings** (gear). Active tab tinted green/white; inactive muted grey. This is the primary navigation root — the four tabs ARE the app's top-level information architecture.

**Top bar** — context-dependent:
- Top-level tab screens: large left-aligled title (`Inbox`, `Settings`) OR app identity (`◆ orc` + live indicator on Hub).
- Drilled screens: back chevron (`‹`) + title + subtitle metadata line, often a trailing affordance (search icon, `$` cost pill, project dropdown).
- Hub carries a right-side live indicator: green dot + `4 live`.

**Conversation dock (bottom)** — a persistent agent message strip on agent-context screens (Goal Build, Session). Collapsed: a green dot + agent name (`Captain`, the goal orchestrator) + status (`3 building · 1 in review…`) OR an inline `message…` composer. Expands into the **Conversation sheet** (see §3, the "dock"). On Session screen the dock is a full composer (`Message…` + Send) because you are "driving" a stopped agent.

**FAB / add affordances** — green `+` glyph top-right on Hub (PROJECTS header) and Project screen (goals header) for create actions; primary create is also reachable via New goal screen.

**No persistent side navigation, no multi-pane.** Everything is single-column, full-bleed, vertically scrolling. This is the defining structural difference from desktop.

---

## 2. Screen Inventory

| # | Filename | Screen | Purpose | Top chrome | Bottom chrome | Nav model |
|---|----------|--------|---------|------------|---------------|-----------|
| 1 | `Hub.png` | **Hub** | Cross-project home / triage launchpad | `◆ orc` + `● 4 live` | Tab bar (Hub active) | Tab root; drilldown → Project |
| 2 | `Inbox _ the mobile hero.png` | **Inbox** (hero) | Condition queue: items needing the human | `Inbox` title + `Active 5 / History` segmented | Tab bar (Inbox active) | Tab root; each row → action / detail |
| 3 | `Project _drilled from Hub_.png` | **Project** | One project's goals overview | `‹ wrkbelt` + meta + search | none (no tab bar) | Drilled from Hub; back → Hub; row → Goal |
| 4 | `Goal _ Plan _co-planning_ approve_.png` | **Goal · Plan** | Co-planning: review & approve proposed plan | `‹ feat/rate-limiting` + phase stepper | sticky action bar (`Send feedback` / `Approve plan →`) | Drilled from Project/Inbox |
| 5 | `Goal _ Build _bead bento_.png` | **Goal · Build (Bento)** | Live bead cards during build | `‹` + meta + `$4.10` + stepper + `Bento/Graph` toggle | Conversation dock (`Captain …`) | Drilled; row → Session |
| 6 | `Goal _ Build _vertical DAG_.png` | **Goal · Build (Graph)** | Vertical dependency DAG of beads | same + `Graph` selected + `top → down` | Conversation dock (composer) | Same screen, toggled view |
| 7 | `Session _engineer_.png` | **Session (engineer)** | One bead's engineer transcript / driving | `‹ bd-c3d4 · rate-limit-tests` + status + `Engineer/Reviewer` toggle + `$0.40 · 90k` | full composer (`Agent is stopped — you're driving`) | Drilled from Build |
| 8 | `Conversation sheet _the dock_.png` | **Conversation sheet (dock)** | Expanded chat with an agent (Captain) over current context | sheet header `● Captain` + `✕`; dimmed parent behind | composer (`Captain is live — message will be queued` / `Queue`) | Modal bottom sheet over any agent screen |
| 9 | `New goal.png` | **New goal** | Create a goal in a project | `‹ New goal` + `wrkbelt` | sticky `Create goal →` | Modal/drilled from Hub/Project `+` |
| 10 | `Command palette _Search_.png` | **Search / Command palette** | Universal jump + act | `> rate` query field | Tab bar (Search active) | Tab root; results jump anywhere |
| 11 | `Settings _list_.png` | **Settings (list)** | Settings hub | `Settings` title + `CONFIGURING wrkbelt ▾` scope | Tab bar (Settings active) | Tab root; row → subscreen |
| 12 | `Settings _ Agent CLI.png` | **Settings · Agent CLI** | Harness, per-project override, autonomy/YOLO | `‹ Agent CLI` + `Root defaults ▾` scope | none | Drilled from Settings |
| 13 | `Settings _ Lifecycle.png` | **Settings · Lifecycle** | Per-phase natural-language hooks | `‹ Lifecycle` + `wrkbelt ▾` scope | none | Drilled from Settings |
| 14 | `Settings _ Usage _ cost.png` | **Settings · Usage & cost** | Budgets, caps, spend, alerts | `‹ Usage & cost` + `$ / tok` unit toggle | none | Drilled from Settings |
| 15 | `Settings _ Appearance.png` | **Settings · Appearance** | Theme + label naming style | `‹ Appearance` | none | Drilled from Settings |

---

## 3. Per-Screen Detail

### 1. Hub (`Hub.png`)
- **Purpose:** cross-project home; the multi-project root-orchestrator surface compressed to a glanceable triage card stack.
- **Layout:** identity row (`◆ orc` + `● 4 live`) → 2×2 **stat tiles** (`NEEDS YOU 3` · `1 question · 1 plan`; `STALLED 1` · `api-docs · 2h`; `SHIPPED 5` · `this week +2`; `SPEND $24` · `today ~$3/h`) → `PROJECTS` section list with a `+`.
- **Project cards:** each shows status dot (green/red/grey), name (`wrkbelt`), path + harness + eng count (`~/code/wrkbelt · claude · 3 eng`), a mode pill (`YOLO`, `Interactive`, `Idle`), a summary line (`2 waiting on you — plan + delivery` / `1 stalled — api-docs, 2h no progress`), per-goal mini-rows with colored verdict labels (`Reviewing` blue, `Blocked` red, `Building` green), and a footer metrics strip (`3 active  2 need you  0 stalled  $12 · 24h`).
- **Data:** project registry, per-project aggregate (active/need-you/stalled counts, spend, mode), per-goal status + phase.
- **Gestures/nav:** tap card → Project; tap `+` → New goal/add; tab bar.
- **States:** project mode (YOLO/Interactive/Idle), goal states, "cost unavailable" / "no telemetry" degradations (docs-site greyed).

### 2. Inbox — the mobile hero (`Inbox _ the mobile hero.png`)
- **Purpose:** THE mobile centerpiece — a prioritized **condition queue** of items requiring human action ("propose don't act" surfaced as an actionable feed). This is what mobile optimizes for: triage on the go.
- **Layout:** title + `Active 5 / History` segmented control → vertical list of condition rows; footer `Earlier · read but unresolved`.
- **Row anatomy:** a typed **kind label** with icon (`PLAN REVIEW`, `QUESTION`, `BLOCKED`, `ESCALATION`, `DELIVERY`) + timestamp (`4m`, `11m`, `26m`, `38m`, `1h`), bold headline (`Plan ready — auth-redesign`), context subline (`Board reached consensus; 1 decision point flagged`), a path/locator (`wrkbelt/auth-redesign`, `api-gw/bd-77a1`, `wrkbelt/bd-c3d4`), and a single right-aligned **primary action pill** (`Review`, `Answer`, `Resolve`).
- **Condition kinds observed:** Plan review, Question, Blocked (missing credentials/STRIPE_KEY), Escalation (review rounds exhausted), Delivery (ready, PR → main). These map to the escalation triggers in the approval policy.
- **Gestures/nav:** tap action pill → routed deep link (Review → Goal·Plan; Answer → Session; Resolve → Session/blocked). Likely swipe affordances (dismiss/resolve) implied by feed pattern — not explicitly drawn. Segmented Active/History toggle.
- **States:** Active 5 vs History; per-item kind/severity; "read but unresolved" tertiary section.

### 3. Project — drilled from Hub (`Project _drilled from Hub_.png`)
- **Purpose:** single project view = the project-orchestrator surface. Lists this project's goals.
- **Layout:** `‹ wrkbelt` + `claude · 3 eng · YOLO` + search icon → `ACTIVE & PAUSED GOALS` + `+` → goal cards.
- **Goal card:** status dot, branch-style name (`feat/auth-redesign`, `fix/session-timeout`, `task/api-docs`), a **progress bar** (colored by state: blue reviewing, red blocked, green building, grey paused), a verdict label (`Reviewing`/`Blocked`/`Building`/`Paused`), 2–3 bead status lines (`✓ bd-a1b2 merged`, `! bd-77a1 blocked — credentials`, `› bd-3e9c implementing…`), and footer metrics (`4 beads  0 live  $5  2h`). Blocked card has red border emphasis.
- **Data:** goals for project, per-goal phase/verdict, bead roll-up, spend, age, paused-by/when.
- **Nav:** tap goal → Goal (Plan or Build by phase); back → Hub.
- **States:** Reviewing / Blocked / Building / Paused (`paused by you · 2h ago`).

### 4. Goal · Plan — co-planning / approve (`Goal _ Plan _co-planning_ approve_.png`)
- **Purpose:** the human-in-the-loop planning gate — review the board's proposed plan, flag decisions, approve or send feedback.
- **Layout:** `‹ feat/rate-limiting` + `Captain · Planning · board of 5` → **horizontal phase stepper** (Investigate · **Plan** · Decompose · Dispatch · Setup · Build · Re…; completed=filled green check, current=ring, future=hollow) → `DECISIONS · 1` card (`YOUR CALL` — `Window strategy: the board is split on fixed vs sliding window` with **inline choice chips** `Fixed` / `Sliding ✓`) → `PROPOSED PLAN · PLAN.MD` (`round 2 · board of 5`) with title, `APPROACH` bullets, `RISKS` bullets (rendered markdown with inline code like `X-RateLimit-*`).
- **Data:** goal phase, multi-agent board ("board of 5"), decision points awaiting human, proposed plan markdown, round count.
- **Gestures/nav:** tap decision chip to choose; scroll plan; sticky bottom bar `Send feedback` (secondary) / `Approve plan →` (primary green).
- **States:** planning round (round 2), board size, decisions pending count.

### 5. Goal · Build — Bento (`Goal _ Build _bead bento_.png`)
- **Purpose:** live monitoring of beads (work units) during the build phase.
- **Layout:** `‹ feat/rate-limiting` + `Captain · 4 workers · 1 awaiting you` + `$4.10` cost pill → phase stepper (Build active) → `Bento / Graph` segmented toggle + `4 beads` → **bead cards** (the "bento").
- **Bead card:** id (`bd-a1b2`) + name (`limiter-middleware`) + state label (`WORKING`/`REVIEWING · R2`/`QUESTION`/`RESOLVING`), a terminal-style mini transcript (last few lines, e.g. `$ pnpm test middleware`, `✓ token bucket refills`, `! rejects over limit`), and a footer locator+metrics (`work/rl/bd-a1b2  12m  $1.20`). QUESTION card highlighted amber with the pending decision (`? mock redis or a real instance? — paused — awaiting you`). `bd-merge integration` card shows `Conflict-resolver` tag + reconciling lines.
- **Data:** beads, per-bead state/round, live transcript tail, age, spend, worktree path, conflict-resolver activity.
- **Gestures/nav:** tap bead → Session; toggle Bento/Graph; dock → Conversation sheet.
- **States:** WORKING, REVIEWING (with round), QUESTION (paused/awaiting), RESOLVING (merge conflict).

### 6. Goal · Build — Graph / vertical DAG (`Goal _ Build _vertical DAG_.png`)
- **Purpose:** dependency view of the same beads as a **vertical, top-down DAG** (mobile reorients the desktop horizontal graph to vertical).
- **Layout:** same header/stepper; `Graph` selected; `top → down`. Nodes are compact bead boxes (id, name, state) connected by edges: `bd-a1b2 limiter-middleware (Working)` → fans to `bd-3e9c config-endpoint (Reviewing)` + `bd-c3d4 rate-limit-tests (Question)` → converge into `bd-merge integration (Conflict-resolver)`. Node border color encodes state (green/blue/amber/blue).
- **Gestures/nav:** likely pan/zoom + tap node → Session; toggle back to Bento. Dock present as composer.
- **States:** per-node bead state mirrors Bento.

### 7. Session — engineer (`Session _engineer_.png`)
- **Purpose:** the leaf — one bead's engineer agent transcript, with the human able to take over ("drive").
- **Layout:** `‹ bd-c3d4 · rate-limit-tests` + `● Awaiting your answer` status → `Engineer / Reviewer` segmented toggle + `$0.40 · 90k` (cost · tokens) → terminal-style transcript (`$ pnpm test rate-limit`, the signalled `? mock redis or use a real instance?`, then a **green-barred `You · took over` human message**, then `› resuming with testcontainers`).
- **Data:** bead transcript (engineer thread + reviewer thread via toggle), agent run state, cost+token usage, human takeover messages.
- **Gestures/nav:** toggle Engineer/Reviewer; bottom composer (`Agent is stopped — you're driving` + `Message…` + `Send`) — direct steering via tmux messaging.
- **States:** Awaiting your answer / stopped (you're driving) vs presumably live; engineer vs reviewer thread.

### 8. Conversation sheet — the dock (`Conversation sheet _the dock_.png`)
- **Purpose:** the expanded **agent chat** — talk to the orchestrator agent (`Captain`) in the context of the current goal. This is the "dock" expanded from the bottom strip.
- **Layout:** a **bottom sheet** (~70% height) sliding over the dimmed Goal·Build screen; header `● Captain` + `✕`. Body is a chat transcript: Captain status summary, a green-barred `You · took over` directive (`prioritise the tests bead, hold delivery until I review`), Captain acknowledgement (`✓ re-prioritised. bd-c3d4 moved ahead; delivery gated on your review.`).
- **Data:** orchestrator conversation thread, queued vs live message state.
- **Gestures/nav:** **sheet drag** (expand/collapse/dismiss), tap `✕` to dismiss, composer at bottom. Note state line `Captain is live — message will be queued` + `Queue` button (vs Session's `Send` when stopped) — the composer adapts to agent run state.
- **States:** agent live (queue) vs stopped (send); sheet expanded/collapsed.

### 9. New goal (`New goal.png`)
- **Purpose:** create a goal within a project.
- **Layout:** `‹ New goal` + `wrkbelt` scope → form: `Describe the goal` (multiline placeholder), `Bring a plan or a direction (optional)` (paste plan/sketch/blank), `Board will [Draft | Extend | Review]` segmented, a **`Shape the plan with me` toggle** (On → join the board's loop before any engineer dispatched; Off → autonomous/YOLO). Sticky bottom `Create goal →`.
- **Data:** goal description, optional seed plan, board mode (Draft/Extend/Review), co-planning toggle.
- **Gestures/nav:** form entry; sticky primary CTA.
- **States:** toggle on/off changes autonomy posture.

### 10. Search / Command palette (`Command palette _Search_.png`)
- **Purpose:** universal jump + act. (Mobile equivalent of desktop ⌘K.)
- **Layout:** prompt-style query field (`> rate`) → grouped results: **JUMP TO** (entities: `rate-limiting` goal, `bd-c3d4 · rate-limit-tests`, each tagged with project `wrkbelt`), **CHAT WITH** (`Captain · rate-limiting` tagged `reach`), **ACT** (`Answer top inbox item` → `bd-c3d4`; `Stop bd-c3d4` → `engineer`). Status dots color-coded.
- **Data:** searchable index of goals/beads/agents + command actions.
- **Gestures/nav:** type to filter; tap result to jump/chat/act. Lives as a tab (Search active), not just a modal — promoted to a first-class destination on mobile.
- **States:** query-driven result grouping.

### 11. Settings — list (`Settings _list_.png`)
- **Purpose:** settings hub with a **scope selector**.
- **Layout:** `Settings` title → `CONFIGURING wrkbelt ▾` scope picker → 4 navigation rows w/ icon+title+subtitle+chevron: **Agent CLI** (Harness · autonomy & permissions), **Lifecycle** (Per-phase natural-language hooks), **Usage & cost** (Budgets, caps & spend), **Appearance** (Theme & naming).
- **Nav:** tab root; row → subscreen; scope dropdown sets which project/root config you're editing.

### 12. Settings · Agent CLI (`Settings _ Agent CLI.png`)
- **Purpose:** choose harness (agent CLI) + per-project overrides + autonomy.
- **Layout:** `CONFIGURING Root defaults ▾` → `DEFAULT HARNESS` segmented (`claude | opencode | codex | gemini`) → `PER-PROJECT OVERRIDE` rows (`wrkbelt → inherit · claude`, `api-gateway → opencode · overridden`, `mobile-app → inherit · claude`, `docs-site → gemini · overridden`) → `AUTONOMY & PERMISSIONS` card: **YOLO — full autonomy** toggle (`Launches agents with the harness auto-accept flag & skips Orc's gates`), with per-harness flag mapping (`claude → --dangerously-skip-permissions`, `gemini → --yolo`, `opencode → file-based permissions`) and a note that hard safety always escalates (blocked · max review rounds · unresolved conflict).
- **Data:** harness registry, per-project harness/override, autonomy flags per harness.
- **States:** inherit vs overridden; YOLO on/off.

### 13. Settings · Lifecycle (`Settings _ Lifecycle.png`)
- **Purpose:** per-phase **natural-language hooks** (the core Orc config-as-prose model) for a scope.
- **Layout:** `CONFIGURING wrkbelt ▾` + helper (`Every phase runs on a natural-language hook — a slash command, plain prose, or both. Empty » sensible default.`). Grouped by lifecycle stage:
  - `PLAN`: **Planning tool** (`/openspec:proposal — API changes first`), **Involve me** (`when the plan touches core models`), **Architecture board** (`Lead Architect · Principal ×2 · Security · Data`).
  - `DECOMPOSE · DISPATCH`: **Bead creation** (`One bead per task item in tasks.md`), **Assignment brief** (`Include the test command + criteria`), **Approve dispatch** (`ask` / `auto` radio).
  - `SETUP · BUILD · REVIEW`: **Worktree setup** (`pnpm install. Copy .env from root.`), **Dev review** (`/ocr:review — type safety & errors`).
  - Each field labeled `NATURAL LANGUAGE`.
- **Data:** maps directly to config.toml sections (`[planning.goal]`, `[dispatch.goal]`, `[worktree]`, `[review.dev]`, `[approval]`). Adds an "Architecture board" multi-persona concept (the "board of N").
- **States:** ask/auto for dispatch.

### 14. Settings · Usage & cost (`Settings _ Usage _ cost.png`)
- **Purpose:** spend visibility + budget caps + alerts.
- **Layout:** `$ / tok` unit toggle → `SUMMARY` 3 tiles (`TODAY $24 / 1.2M tok`, `7 DAYS $168 / 9.4M tok`, `30 DAYS $612 / 38M tok`) → `BUDGETS & ALERTS` (**Workspace monthly cap** `$800` — `Agents pause & escalate at 100%`; **Alert threshold** slider `80%` → Inbox notice) → `PER-PROJECT CAPS · THIS MONTH` (progress-bar rows: `wrkbelt $320/$400`, `mobile-app $96/$150`, `api-gateway $200 no telemetry · opencode`, `docs-site set cap · no telemetry · gemini`) → footer (`Unit: dollars (global) · metered on claude · opencode/gemini have no telemetry`).
- **Data:** spend rollups (day/week/month, $ + tokens), caps, alert threshold, per-project metering availability by harness.
- **States:** $ vs token unit; telemetry available vs unavailable per harness; cap set vs unset.

### 15. Settings · Appearance (`Settings _ Appearance.png`)
- **Purpose:** theme + label naming style.
- **Layout:** `THEME` → Color theme `Dark` selected / `Light · soon`. `LABELS` → Naming style `Standard` / `Fantastical` radios + info (`Fantastical swaps Orc's interface words for orc-themed ones. Labels only — your projects, statuses, paths and data never change.`) → a **mapping table** Standard↔Fantastical: `Hub ↔ The Hall`, `Project ↔ Territory`, `Goal · Captain ↔ Campaign · Warchief`, `Workers ↔ Warband`.
- **Data:** theme pref, naming-style pref + label lexicon.
- **States:** Dark only (Light coming); Standard vs Fantastical lexicon.

---

## 4. Mobile-Specific Patterns (synthesis)

1. **Bottom tab bar IS the IA.** Four fixed destinations (Hub / Inbox / Search / Settings). The desktop's persistent left sidebar + multi-pane workspace collapses into these four tabs + drilldown stacks. Inbox carries a count badge.

2. **Inbox-as-hero.** Mobile's reason-to-exist is triage. The Inbox is a typed, prioritized **condition queue** (Plan review / Question / Blocked / Escalation / Delivery) with one-tap primary actions (Review/Answer/Resolve). This is the mobile reframing of "propose, don't act": the system surfaces exactly the moments needing a human and routes each to the right deep screen. On desktop the analog is "Inbox / live condition queue" (a pane), but mobile elevates it to a top-level tab and the dominant use case.

3. **Drilldown navigation, single column.** No split panes. Hub → Project → Goal (Plan|Build) → Session is a back-stack of full-screen single-column views, each with a `‹` back chevron. Desktop's simultaneous panes (sidebar + session + chat drawer) are serialized into a navigation stack on mobile.

4. **The conversation "dock."** Agent chat is a persistent bottom strip (collapsed: agent name + status) that expands into a **draggable bottom sheet** (the Conversation sheet) over the dimmed parent. This is the mobile form of desktop's right-edge "Chat drawer (edge handle)". The composer is **state-adaptive**: `Queue` when the agent is live, `Send`/"you're driving" when stopped.

5. **Sheet-based detail + modal forms.** New goal, Conversation sheet, and (implied) creation flows present as sheets/modal stacks rather than side panels. Sticky bottom action bars carry the primary CTA (`Approve plan →`, `Create goal →`, `Send`).

6. **Segmented toggles replace tabs/panes.** Where desktop shows two things side-by-side, mobile uses an inline segmented control to swap one view: `Bento/Graph` (bead cards vs DAG), `Engineer/Reviewer` (two transcripts in the leaf), `Active/History` (inbox), `$/tok` (cost unit). Same data, one-at-a-time.

7. **Vertical reorientation of the DAG.** Desktop "dependency graph" is horizontal; mobile is **top → down vertical** to fit a tall narrow viewport. Same node/edge model.

8. **Phase stepper as compact horizontal rail.** The lifecycle (Investigate · Plan · Decompose · Dispatch · Setup · Build · Review) renders as a small horizontal stepper with check/ring/hollow states — fits the narrow header.

9. **Glance-first density.** Hub stat tiles (Needs you / Stalled / Shipped / Spend) and per-card metric footers compress a lot of state into thumb-reachable cards. Color-coded status dots + verdict labels do heavy lifting.

10. **Scope dropdowns instead of a config tree.** Settings uses a `CONFIGURING <scope> ▾` picker (Root defaults / per-project) rather than desktop's likely tree/columns. Settings detail screens have NO bottom tab bar (they're a drilled stack), unlike the Settings list (tab root).

11. **Search promoted to a tab + command palette fusion.** Desktop's ⌘K modal becomes a first-class Search tab that fuses **navigation (JUMP TO)**, **agent chat (CHAT WITH)**, and **commands (ACT)** in one ranked list.

12. **Gestures (observed + implied):** tap (cards, rows, action pills, nodes), segmented toggle, **sheet drag** (conversation dock), back-swipe/`‹` chevron, sticky-CTA tap. Inbox swipe-to-resolve is plausible but not explicitly drawn. Pan/zoom on the DAG implied.

---

## 5. Mobile vs Desktop Deltas

(Desktop inferred from parallel filenames in `v2-specs/mockups/desktop/`; verify against FD on desktop set.)

| Concern | Desktop | Mobile |
|---------|---------|--------|
| Top-level nav | Persistent left sidebar (collapsible, edge reopen) | Bottom 4-tab bar |
| Workspace | Multi-pane (sidebar + session + chat drawer), panes collapse to "full-width focus" | Single-column drilldown back-stack |
| Home | "Home · root-orc session" (conversational pane) | Hub (stat tiles + project cards) |
| Project | "Project · project-orc session" (pane) | Project drilldown screen |
| Inbox | "Inbox · live condition queue" (a pane) | **Hero tab**, dominant surface |
| Agent chat | Right "Chat drawer (edge handle)", collapsible | Bottom **dock** → draggable Conversation sheet |
| Build views | Bento + dependency graph (horizontal) | Bento + vertical DAG, toggled via segment |
| Session | "Session · engineer · reviewer (leaf)" — possibly both visible | Engineer/Reviewer segmented toggle |
| Command palette | ⌘K modal | Search **tab** fusing jump/chat/act |
| Settings | Same four sections (Agent CLI, Lifecycle, Usage, Appearance) | Same four, as a drilled stack from Settings tab |
| Create goal | "New goal · creation flow" (likely inline/modal) | Sticky-CTA single-column form |

**Structural delta:** desktop = spatial/parallel (panes you see at once); mobile = temporal/serial (one screen at a time, navigated). The *information model is identical* — same entities, states, phases, vocabulary, settings — only the presentation differs.

---

## 6. Same Codebase or Distinct Target?

**Recommendation: one responsive Tauri 2 + React codebase, two layout shells. (Confidence: M, leaning H.)**

Evidence FOR a single responsive codebase:
- The mobile and desktop mockups are 1:1 on **screens, entities, states, vocabulary, and settings** — only layout/affordance differs. Nothing mobile-only in the data model.
- Tauri 2 explicitly supports mobile (iOS/Android) targets from the same Rust+webview project, sharing the React/TS frontend and the daemon IPC.
- The deltas are all **layout-shell + interaction** concerns (sidebar↔tab bar, panes↔drilldown stack, drawer↔sheet, ⌘K modal↔Search tab) — exactly what responsive shells + a shared component/domain layer handle. Tailwind v4 breakpoints + a layout-strategy abstraction cover this.
- Strong-typing rule: a shared domain layer (entities, condition kinds, phases, states as discriminated unions) feeds both shells; only the navigation/layout components fork.

Caveats / why not pure CSS-responsive:
- The interaction models genuinely diverge (bottom sheet w/ drag vs edge drawer; tab back-stack vs multi-pane; gesture-driven). This is more than CSS — it needs **distinct navigation + layout components selected at runtime by form factor**, not a single fluid grid. Plan for a `shell/desktop` and `shell/mobile` split over a shared `domain` + `features` core, not media-query reflow of one tree.
- Mobile adds platform chrome (safe areas, notch, tab bar) and gesture libs.

So: **one Tauri/React/TS project + shared domain/feature core; two layout shells (desktop multi-pane, mobile tab+stack+sheet) chosen responsively.** Not a separate app, not naive CSS responsive. (Open: confirm Tauri mobile maturity for this app's needs; confirm daemon IPC works identically on iOS/Android.)

---

## 7. Domain Vocabulary Mapping (from mockups)

| UI term (Standard) | Meaning | Notes |
|--------------------|---------|-------|
| Hub | Cross-project home / root surface | Tab + screen |
| Project | One registered project (project-orchestrator scope) | `wrkbelt`, `api-gateway`, `docs-site`, `mobile-app` |
| Goal | A feature/bug/task on a branch (`feat/`, `fix/`, `task/`) | Owned by a goal orchestrator |
| Captain | The **goal orchestrator** agent (per-goal conversational owner) | Named "Captain" in UI; Fantastical → "Warchief" |
| Board / Architecture board | Multi-persona planning council ("board of 5"; Lead Architect · Principal ×2 · Security · Data) | Reaches "consensus"; flags decision points |
| Bead | A unit of work (`bd-a1b2`), states WORKING/REVIEWING/QUESTION/RESOLVING | Beads tracking system |
| Engineer / Worker | Autonomous agent in an isolated worktree on one bead | Fantastical → "Warband" |
| Reviewer | Reviews bead output (Engineer/Reviewer toggle) | |
| Conflict-resolver | Special agent reconciling merge conflicts (`bd-merge`) | |
| Phase stepper | Investigate · Plan · Decompose · Dispatch · Setup · Build · Review | Lifecycle pipeline |
| Inbox / Condition | Queue of human-action items | Kinds: Plan review, Question, Blocked, Escalation, Delivery |
| YOLO | Full-autonomy mode (harness auto-accept + skip Orc gates) | Per-project mode pill; toggle in Agent CLI settings |
| Interactive / Idle / Paused | Project/goal run modes | Mode pills |
| Harness | The agent CLI (claude/opencode/codex/gemini) | "Agent CLI" settings |
| Worktree setup / Lifecycle hooks | Per-phase natural-language config | Maps to config.toml sections |
| Take over / Drive | Human directly steers a (stopped/live) agent via composer | `You · took over`; tmux messaging |

**Fantastical lexicon (Appearance):** Hub→The Hall, Project→Territory, Goal·Captain→Campaign·Warchief, Workers→Warband. Labels only; data unchanged.

---

## 8. Visible-State Catalog

- **Project/goal modes:** YOLO, Interactive, Idle, Paused.
- **Goal verdicts:** Reviewing (blue), Blocked (red), Building (green), Paused (grey), awaiting delivery approval, goal review passed.
- **Bead states:** WORKING, REVIEWING (· R2 round), QUESTION (paused/awaiting you), RESOLVING (conflict-resolver), merged (✓).
- **Inbox condition kinds:** PLAN REVIEW, QUESTION, BLOCKED, ESCALATION, DELIVERY; plus "read but unresolved".
- **Agent run state (affects composer):** live → message **queued** (`Queue`); stopped → **driving** (`Send`); awaiting your answer.
- **Telemetry/cost:** available (metered on claude) vs unavailable (opencode/gemini no telemetry, "cost unavailable", "set cap"); cap progress (under/over), alert threshold %, pause-&-escalate at 100%.
- **Theme:** Dark (Light "soon").
- **Config scope:** Root defaults vs per-project (inherit vs overridden).

---

## 9. Implications / Open Questions

- **Shared-core + two-shell architecture** (see §6). Define the domain layer (discriminated unions for condition kinds, bead/goal states, phases, agent run-state) ONCE; both shells narrow exhaustively.
- **Condition-kind union is load-bearing** across Inbox (mobile hero), desktop condition queue, Search "ACT", and Hub "Needs you" tile — model it sharply.
- **Composer state machine** (live→queue / stopped→send / awaiting-answer) is shared logic across Session and Conversation dock.
- **"Board of N" / Architecture board** is a first-class concept (multi-persona planning council) appearing in Plan and Lifecycle settings — needs a domain model beyond the single goal-orchestrator.
- **Open:** Tauri 2 mobile maturity + daemon IPC parity on iOS/Android; gesture lib choice; whether Inbox swipe-actions are in scope; Light theme timeline; whether Search/CHAT-WITH opens the same Conversation sheet.

---

## Appendix — File-to-screen quick index
- `Hub.png` → Hub (tab)
- `Inbox _ the mobile hero.png` → Inbox (tab, hero)
- `Project _drilled from Hub_.png` → Project (drilldown)
- `Goal _ Plan _co-planning_ approve_.png` → Goal · Plan
- `Goal _ Build _bead bento_.png` → Goal · Build (Bento)
- `Goal _ Build _vertical DAG_.png` → Goal · Build (Graph)
- `Session _engineer_.png` → Session (leaf)
- `Conversation sheet _the dock_.png` → Conversation sheet (dock)
- `New goal.png` → New goal (form)
- `Command palette _Search_.png` → Search (tab / palette)
- `Settings _list_.png` → Settings (tab)
- `Settings _ Agent CLI.png` → Settings · Agent CLI
- `Settings _ Lifecycle.png` → Settings · Lifecycle
- `Settings _ Usage _ cost.png` → Settings · Usage & cost
- `Settings _ Appearance.png` → Settings · Appearance
