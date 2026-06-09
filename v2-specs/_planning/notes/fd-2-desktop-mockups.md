# FD-2 — Desktop UI Mockup Catalog

Source: `v2-specs/mockups/desktop/` (16 PNGs, ~960×600 logical, dark theme, terminal/monospace-forward aesthetic).
Scope: catalog every desktop screen, then synthesize cross-screen patterns and domain vocabulary.

> Note on naming: the product UI uses friendly/orc-flavored labels for the agent tiers. The **goal orchestrator** is surfaced in the UI as **"Captain"** (and the chat drawer is titled by the relevant orchestrator: "Root-orc", "Project-orc", "Captain"). The Appearance settings screen confirms a label-swap feature ("Standard" vs "Fantastical"): Hub↔The Hall, Project↔Territory, Goal·Captain↔Campaign·Warchief, Workers↔Warband. Mockups are rendered in **Standard** mode except where noted.

---

## 1. Global chrome (present on nearly every screen)

**Left sidebar (rail, ~180px):**
- Brand row: `◆ orc` with a collapse chevron `‹` at right.
- Primary nav: **Hub** (grid icon), **Inbox** (envelope icon, with unread count badge, e.g. `3`).
- Section header `PROJECTS` with a `+` add-project affordance.
- Project tree: each project is an expandable row showing name + right-aligned status meta (`3 active`, `1 stalled`, `1 active`, `Idle`). Expanded project reveals its goals as indented child rows, each goal showing a right-aligned status word colored by state (`Reviewing` blue, `Blocked` red, `Building` green, `Idle`/`Paused` dim).
- Footer: gear **Settings** link (left) + circular user avatar `SM` (right).

**Top bar (full width of content area):**
- Left: breadcrumb path using `◆ orc / <project> / <goal> / <bead>` with `›`/`/` separators. Reflects current depth.
- Right cluster: live indicator `● 4 live` (green dot + count of live sessions), and a **Command** pill button with `⌘K` shortcut hint.

**Right chat drawer (~200–215px, the conversation plane):**
- Header: the active orchestrator's name + live dot, e.g. `Root-orc ●`, `Project-orc ●`, `Captain ●`.
- Body: streamed conversation. Shows user turns prefixed `You · took over`, with a green left-border accent on the user's directive lines; orchestrator narration in prose; checkmark `✓` lines for completed actions (`✓ paused 2 goals on api-gateway`).
- Footer composer: `Message…` input with action buttons. When the orchestrator is live the helper text reads `<Name> is live — message will be queued` and buttons are **Stop** + **Queue**; when an agent is stopped/you're driving, helper reads `Agent is stopped — you're driving` and the button is **Send**.

This three-zone shell (sidebar | main canvas | chat drawer) is the desktop frame; main canvas content swaps per route.

---

## 2. Screen-by-screen

### 2.1 `Home _ root-orc session.png` — Home / Hub (root-orc)
- **Purpose:** workspace overview across all projects; the root orchestrator's session.
- **Breadcrumb:** `◆ orc`. Sidebar **Hub** active.
- **Main canvas:**
  - Page title `Everything`; subtitle `Root-orc · 3 projects · 7 goals live`. Top-right `+ New project` button (green outline).
  - **KPI strip** — 4 stat cells: **NEEDS YOU** (`3` — 1 question · 1 plan · 1 delivery), **STALLED** (`1` — api-docs · 2h no progress, red dot), **SHIPPED** (`5` this week · +2 vs last), **SPEND** (`$24` today · 1.2M tok · ~$3/h).
  - **Project cards grid** (2-col): each card has header (status dot + project name + autonomy badge `YOLO`/`Interactive`/`Idle`), subline `~/code/<path> · <harness> · <n> eng`, a summary line (`2 waiting on you — plan review + delivery`), a list of goals with colored status words, and a footer metrics row (`3 active 2 need you 0 stalled $12 · 24h`). Idle project (`docs-site`, gemini) is dimmed with `No active goals` and `cost unavailable`.
- **Chat drawer:** Root-orc, narrating `3 projects active. wrkbelt has a plan review waiting on you.` + a took-over directive + a `✓ paused 2 goals` confirmation.
- **States:** active vs idle project (dimmed) visible; "needs you" call-outs; stalled red highlight.
- **Nav:** click project → Project screen; click goal → Goal screen; Hub/Inbox/Settings in rail.

### 2.2 `Project _ project-orc session.png` — Project (project-orc)
- **Purpose:** single project view; the project orchestrator's session.
- **Breadcrumb:** `◆ orc › wrkbelt`. Sidebar wrkbelt expanded.
- **Main canvas:**
  - Title `wrkbelt`; meta row `~/code/wrkbelt · claude · 3 engineers`, autonomy badge `YOLO`, aggregate `24h $12 640k tok`, and `+ New goal` button.
  - Section **Active & Paused Goals** — 2-col grid of **goal cards**. Each card: status dot + goal branch name (`feat/auth-redesign`, `feat/rate-limiting`, `fix/session-timeout`, `task/api-docs`) + status word (`Reviewing`/`Blocked`/`Building`/`Paused`). Below: a **lifecycle/type label** (`Feature`, `Bug fix`, `Task`), a horizontal **phase progress bar** (segmented green ticks), recent activity lines (`✓ bd-a1b2 merged`, `✓ goal review passed`, `! bd-77a1 blocked — credentials`), and a footer metric row (`4 beads 0 live $5 2h`). Blocked card has a red border + red dot. Paused card is dimmed.
  - Section **Goal History** — table with columns **TYPE / GOAL / RESULT / COST / WHEN** (`Feature add-webhooks → merged · PR#412 · $18 · yesterday`; `merged · PR#408`; `abandoned`). Results colored (green merged, dim abandoned).
- **Chat drawer:** Project-orc narrating delivery routing (`routing to goal-orc · awaiting your delivery approval`).
- **States:** building / blocked (red) / paused (dim) goal cards; merged vs abandoned history rows.
- **Nav:** click goal card → Goal Plan/Build; `+ New goal` → New goal modal.

### 2.3 `New goal _ creation flow.png` — New goal (modal over Project)
- **Purpose:** create a goal; describe intent + optionally seed a plan and configure the co-planning loop.
- **Form:** rendered as a centered modal/sheet over a dimmed Project canvas. Title `+ New goal · wrkbelt`.
  - **Describe the goal** — textarea (placeholder example: "Add rate limiting to all public API endpoints. Use Redis for the token bucket.").
  - **Bring a plan or a direction** — `optional — the board adapts to whatever you give it` — second textarea ("Paste a full plan for the board to review, sketch a rough direction, or leave blank…"). Has segmented control **Draft / Extend / Review** and a `⌘ Paste · ⌘ .md` hint (paste / attach markdown).
  - **Shape the plan with me** — `Empty → the board drafts a plan. A direction → it builds on yours. A full plan → it reviews, debates & gives feedback.` Toggle: **co-plan** (on). Sub-toggle **On → you join the architecture board's loop before any engineer is dispatched. Off → runs autonomously (YOLO).**
  - Footer: **Cancel** + **Create goal →** (green).
- **States:** toggles on/off (co-plan on shown); empty vs seeded plan described in helper copy.
- **Nav:** Create → enters Goal · Plan (co-planning loop); Cancel → back to Project.

### 2.4 `Goal _ Plan _co-planning loop_.png` — Goal · Plan (co-planning loop)
- **Purpose:** the planning phase; human + "architecture board" of AI personas converge on a plan before build.
- **Breadcrumb:** `◆ orc › wrkbelt › rate-limiting`. Header `feat/rate-limiting` + `Captain · Planning · Board of 5` + `goal $6.40 · 210k tok`.
- **Phase stepper** (horizontal) across all phases: **Investigate · Plan · Decompose · Dispatch · Setup · Build · Review · Deliver** — current phase **Plan** highlighted.
- **Main canvas (2 stacked regions):**
  - **Architecture Board** — roster of advisor personas as cards: **Lead Architect** (system design), **Principal Eng ×2** (implementation / robustness), **Security** (auth · rate limits), **Data** (Redis · schema). Right-aligned status `Deliberating → consensus · Presented`. `+ Add or remove a role` affordance to manage the roster.
  - **Proposed Plan** — a document viewer with tabs **plan.md / spec / Document / Decisions · 1**. Renders a structured plan ("Rate limiting for public API endpoints", with **Overview / Approach / Architecture / Work breakdown** sections; code block for the middleware chain; "Decompose into beads automatically on approval — not edited here"). A right mini-TOC/outline lists sections + a **Decisions** entry (`● Window strategy`) flagging open decision points.
- **Chat drawer (Captain):** `Consensus reached. Proposed plan: Redis token-bucket middleware + config endpoint + tests. 1 decision flagged.` User directive (`use a sliding window, not fixed, and add per-key overrides`). Helper: `Captain presented a plan — you're driving` + **Send**. (Bottom CTA: re-spinning the board with your feedback.)
- **States:** board deliberating → consensus → presented; decision flagged (count badge); plan tabs.
- **Nav:** approve plan → Decompose → Build; back via breadcrumb.

### 2.5 `Goal _ Build _bead bento_.png` — Goal · Build (bead bento)
- **Purpose:** the build phase; live grid of bead worker sessions ("bento" of agent terminals).
- **Breadcrumb:** `◆ orc › wrkbelt › rate-limiting`. Header `feat/rate-limiting` + `Captain · 4 workers · 1 awaiting you` + `goal $4.10 · 1.9M tok`. View toggle **Bento / Graph** (Bento active).
- **Phase stepper** with **Build** highlighted (earlier phases checked green).
- **Main canvas — 2×2 bento grid of bead cards**, each = a live mini-terminal:
  - Header: bead id + name + right-aligned status (`WORKING`, `REVIEWING · R2`, `QUESTION`, `RESOLVING`).
  - Body: live terminal-style log tail (`$ pnpm test middleware`, `✓ token bucket refills`, `→ writing rate headers▮` cursor). The QUESTION card shows `need decision to proceed: ? mock redis or use a real instance? — paused — awaiting you` with an amber/orange border. The REVIEWING card shows reviewer feedback (`reviewer: changes requested · ! validate negative limits → applying feedback`). The merge/integration card (`bd-merge integration · RESOLVING`) shows `Conflict-resolver · gathering context: bd-a1b2 → bd-3e9c · reconciling middleware order`.
  - Footer per card: worktree path + runtime + cost (`work/rl/bd-c3d4 8m $0.40`).
- **Chat drawer (Captain):** `3 beads building, 1 in review. integrating bd-a1b2 → bd-3e9c.` + directive `prioritise the tests bead`.
- **States per bead:** working (green) / reviewing (blue, round counter) / question (amber, paused-awaiting-you) / resolving (merge). Colors match the graph legend.
- **Nav:** click a bead card → Session leaf; toggle to Graph view.

### 2.6 `Goal _ Build _dependency graph_.png` — Goal · Build (dependency graph)
- **Purpose:** same Build phase, alternate visualization — the bead DAG.
- **Breadcrumb/header:** as Build, subtitle `Captain · dependency graph · left → right by depth`. View toggle **Bento / Graph** (Graph active). Sidebar shown collapsed-ish but present; chat drawer collapsed to an edge handle labeled `Captain`.
- **Main canvas:** node-link DAG, left→right by dependency depth. Nodes are bead cards (`bd-a1b2 limiter-middleware · Working`; `bd-3e9c config-endpoint · Reviewing · R2`; `bd-c3d4 rate-limit-tests · Question`; `bd-merge integration · Conflict-resolver`; `bd-5e21 docs-update · Pending`). Edges are curved connectors; node border color = state.
- **Legend (bottom):** ● Working (green) · ● Review (blue) · ● Question (amber) · ● Blocked (red). Pending nodes dim/gray.
- **States:** working/review/question/blocked/pending encoded by color; left→right topological layout.
- **Nav:** click node → Session leaf; toggle back to Bento.

### 2.7 `Session _ engineer _ reviewer _leaf_.png` — Session (engineer / reviewer leaf)
- **Purpose:** drill into a single bead's session; the leaf of the hierarchy. Shows engineer + reviewer panes for one bead.
- **Breadcrumb:** `◆ orc › wrkbelt › rate-limiting › bd-c3d4`. Sub-header: `bd-c3d4 · rate-limit-tests` + `⚠ Awaiting your answer` + `Related beads ▾` dropdown. Right cluster: view toggle **Engineer / Reviewer / Split** (Split active) + `$0.40 · 90k tok`.
- **Main canvas — two columns (split):**
  - **Engineer** (left) — header `Engineer · work/rl/bd-c3d4`. Terminal transcript: `$ pnpm test rate-limit`, `writing integration tests for refill window…`, `? mock redis or use a real instance?`, `— signalled question, paused —`, then user takeover (green border: `you · took over` / `use a real redis via testcontainers; mock only in unit tests`), `→ resuming with testcontainers`. Footer composer: `Message…` + helper `Agent is stopped — you're driving` + **Send**.
  - **Reviewer** (right) — header `Reviewer · Round 1`. Status pill `Changes requested · 1` (amber). Body: `reviewed test coverage: ! missing a test for the 429 retry-after header`, `prior rounds ▸ (collapsed)`. Footer composer: helper `Reviewer is live — message will be queued` + **Stop** + **Queue**.
- **States:** engineer stopped (you're driving) vs reviewer live; question awaiting answer; review round counter; changes-requested verdict; collapsible prior rounds.
- **Nav:** breadcrumb up to goal; Engineer/Reviewer/Split toggle; Related beads dropdown.

### 2.8 `Inbox _ live condition queue.png` — Inbox (live condition queue)
- **Purpose:** unified queue of everything needing the human across all projects/goals; "live queue (auto-clears when resolved)".
- **Breadcrumb:** `◆ orc / inbox`. Sidebar **Inbox** active.
- **Main canvas:**
  - Title `Inbox`; subtitle `5 active · live queue (auto-clears when resolved)`. Tabs **Active 5 / History resolved**.
  - Filter chips: **All types · Question · Blocked · Plan · Review · Delivery** + a `All projects ▾` project filter (right).
  - **Item rows**, each: a type tag with icon+color (`PLAN REVIEW`, `QUESTION ?`, `BLOCKED`, `ESCALATION ⚠`, `DELIVERY`), a bold title (`Plan ready — auth-redesign`, `Should the new endpoint require auth?`, `Engineer blocked — missing API credentials`, `Review rounds exhausted — rate-limit-tests`, `auth-redesign ready for delivery approval`), a subtitle (context), a right-aligned source path + age (`wrkbelt/auth-redesign · 4m`, `api-gw/bd-77a1 · 26m`), and a right-edge action button (**Review** / **Answer** / **Resolve** / **Review**).
  - Divider `Earlier — read but unresolved` with a dimmed item (`QUESTION · Confirm pagination default page size · seen, not yet answered`, action **View**).
- **States:** active vs read-but-unresolved (dim) vs history-resolved; per-type coloring; escalation vs normal; age timestamps.
- **Nav:** action buttons deep-link to the relevant session/plan/delivery; filters by type and project.

### 2.9 `Command palette _K_.png` — Command palette (⌘K)
- **Purpose:** global fuzzy command/navigation launcher overlay.
- **Render:** centered overlay box over a dimmed current screen; input `› rate` (query).
- **Grouped results:**
  - **JUMP TO** — navigation targets: `rate-limiting · wrkbelt/feat`, `bd-c3d4 · rate-limit-tests · wrkbelt/rate-limiting` (status dots).
  - **CHAT WITH** — `captain · rate-limiting` (right hint `opens dock · reach mode`) — i.e. opens the chat drawer to message an orchestrator.
  - **ACT** — verbs: `Answer top inbox item · QUESTION · bd-c3d4`, `Stop bd-c3d4 · engineer` (red dot for destructive).
- **Footer hints:** `↑↓ navigate · ↵ jump · ⌘↵ chat`.
- **States:** highlighted/selected row; grouped sections (Jump / Chat / Act).
- **Nav:** Enter to jump, ⌘Enter to open chat; Esc to dismiss.

### 2.10 `Sidebar collapsed _ reopens_.png` — Sidebar collapsed
- **Purpose:** layout state — left sidebar collapsed to a thin icon rail (or hidden), main canvas widens.
- Shows Home/Hub content with the rail collapsed to icons-only (Hub/Inbox glyphs, project status dots) and the chat drawer still present (Root-orc). A reopen chevron is at the rail edge. KPI strip + project cards reflow wider.

### 2.11 `Chat drawer collapsed _edge handle_.png` — Chat drawer collapsed
- **Purpose:** layout state — right chat drawer collapsed to a vertical edge handle, main canvas widens.
- Shows Hub with sidebar expanded but the right drawer reduced to a thin vertical strip labeled `root-orc` (rotated text) with a live dot and a `‹` expand handle. Main canvas widens to fill.

### 2.12 `Both collapsed _ full-width focus.png` — Both rails collapsed (full-width focus)
- **Purpose:** layout state — both sidebar and chat drawer collapsed for maximum canvas; a "focus" mode.
- Top bar reduced to a hamburger `≡` + brand + live/Command. Right edge shows the rotated `root-orc` handle + dot. Project cards span nearly full width. Confirms both rails are independently collapsible and the canvas is the priority surface.

### 2.13 `Settings _ Agent CLI _harness _ autonomy_.png` — Settings · Agent CLI
- **Purpose:** choose which agent CLI ("harness") runs agents and the autonomy posture.
- **Breadcrumb:** `◆ orc / settings / agent cli`. Settings has its own left sub-nav: **Agent CLI / Lifecycle / Usage & cost / Appearance** (Agent CLI active).
- **Content:**
  - Title `Agent CLI` + subtitle `which harness runs your agents, and how`. A **Configuring [Root defaults ▾]** scope selector + note `cascades to all projects unless overridden`.
  - **DEFAULT HARNESS · root** — segmented selector: **claude / opencode / codex / gemini** (claude selected).
  - **PER-PROJECT OVERRIDE** — rows per project (wrkbelt, api-gateway, mobile-app, docs-site) each with an `inherit root` chip + a harness dropdown (`claude ▾`, `opencode ▾`, `gemini ▾`).
  - **AUTONOMY & PERMISSIONS** — a **YOLO — full autonomy** toggle card: "Skips Orc's approval gates and launches agents with the harness's auto-accept flag. The hard safety net still escalates — blocked · max review rounds · unresolved conflict · escalation." Below, a per-harness map of the auto-accept flag: `claude --dangerously-skip-permissions`, `codex --dangerously-bypass-approvals-and-sandbox`, `gemini --yolo`, `opencode file-based permissions`.
- **States:** selected harness; inherit vs override; YOLO toggle.

### 2.14 `Settings _ Lifecycle _NL hooks_.png` — Settings · Lifecycle (natural-language hooks)
- **Purpose:** configure each SDLC phase as a natural-language hook ("what tool, when to involve me").
- **Breadcrumb:** `◆ orc / settings / lifecycle`. Settings sub-nav (Lifecycle active).
- **Content:**
  - Title `Lifecycle` + subtitle `per-project config · resolves project → local → root`. **Configuring [wrkbelt ▾]** scope selector + note `inherits root defaults except where overridden`. Helper: `Empty field = sensible default. A slash command, plain prose, or both — your agents interpret it.` Right note: `Autonomy posture (YOLO) → Agent CLI`.
  - Phase-grouped fields, each labeled `NATURAL LANGUAGE`:
    - **PLAN** — Planning tool (`/openspec:proposal — API surface changes first`), Involve me (`when the plan touches core domain models`), Architecture board (`Lead Architect · Principal Eng ×2 · Security · Data — manage roster`).
    - **DECOMPOSE** — Bead creation (`Decompose from tasks.md — one bead per task item`).
    - **DISPATCH** — Assignment brief (`Include the test command + acceptance criteria`), Approve dispatch (radio: **ask me** · auto).
    - **SETUP · BUILD** — Worktree setup (`pnpm install. Copy .env from project root.`).
    - **REVIEW** — Dev review (`/ocr:review — type safety & error handling`) (continues below fold; implies Delivery section).
- **States:** field empty (default) vs filled; ask vs auto radios; config-resolution scope.
- Maps 1:1 to existing config sections (`planning.goal`, `dispatch.goal`, `worktree.setup_instructions`, `review.dev`, `delivery.goal`, `approval.*`).

### 2.15 `Settings _ Usage _ cost.png` — Settings · Usage & cost
- **Purpose:** spend governance, metered from agent-CLI telemetry.
- **Breadcrumb:** `◆ orc / settings / usage & cost`. Right toggle **$ dollars / tokens** (unit switch).
- **Content:**
  - **SUMMARY** — 3 cards: TODAY `$24` (1.2M tok · ~$3/h), 7 DAYS `$168` (9.4M tok), 30 DAYS `$612` (38M tok).
  - **BUDGETS & ALERTS** — Workspace monthly cap input `$ 800` ("Agents pause & escalate at 100%"); Alert threshold slider at `80%` ("% of cap → Inbox notice").
  - **PER-PROJECT CAPS · SPEND THIS MONTH** — rows with a usage progress bar + spent/cap + cap input: wrkbelt `$320 / $400` (amber bar, near cap), mobile-app `$96 / $150` (green), api-gateway `no telemetry · opencode · $200`, docs-site `no telemetry · gemini · set cap`.
  - Footer: `Unit dollars (global) · Metered on claude · opencode/gemini: no telemetry`.
- **States:** within-budget (green) vs near-cap (amber); telemetry available vs `no telemetry`.

### 2.16 `Settings _ Appearance.png` — Settings · Appearance
- **Purpose:** look-and-feel + label vocabulary.
- **Breadcrumb:** `◆ orc / settings / appearance`. Subtitle `how Orc looks and what it calls things`.
- **Content:**
  - **THEME** — Color theme radios: **Dark** (selected) · **Light · soon** (disabled/coming).
  - **LABELS** — Naming style radios: **Standard** (selected) · **Fantastical**, with an info popover **"What is Fantastical?"**: "Swaps Orc's interface words for orc-themed ones. Labels only — your projects, statuses, paths and data never change." A two-column mapping table **STANDARD → FANTASTICAL**: Hub→The Hall, Project→Territory, Goal · Captain→Campaign · Warchief, Workers→Warband.
- **States:** Dark active, Light disabled (soon); Standard active; popover open.

---

## 3. Cross-screen synthesis

### 3.1 Global navigation model
- **Spatial hierarchy mirrors the domain tree:** Hub (root / all projects) → Project → Goal → Bead/Session leaf. The breadcrumb `◆ orc / project / goal / bead` is the canonical locator and is always present.
- **Two complementary nav surfaces:** (a) the persistent **left sidebar tree** (expand project → goals) for browsing; (b) the **⌘K command palette** for fuzzy jump + act + chat-with. Inbox is the third entry — an event/condition-driven cross-cutting queue that deep-links into any node.
- Each level has a corresponding **orchestrator chat** in the right drawer (Root-orc at Hub, Project-orc at Project, Captain at Goal/Session). The conversation plane follows you down the tree.
- View toggles within a level: Goal · Build offers **Bento ↔ Graph**; Session offers **Engineer ↔ Reviewer ↔ Split**.

### 3.2 Command palette (⌘K)
- Invoked from the top-bar **Command** pill (shortcut `⌘K`); overlay over dimmed current screen.
- Results grouped by intent: **JUMP TO** (navigate), **CHAT WITH** (open drawer to an orchestrator, "reach mode"), **ACT** (verbs: answer inbox item, stop a worker — destructive in red).
- Keyboard model: `↑↓ navigate · ↵ jump · ⌘↵ chat`. Fuzzy query at top.

### 3.3 Sidebar / drawer collapse-expand
- **Three independent collapsible rails**, each with an edge handle/chevron:
  - Left sidebar: full tree ↔ thin icon rail (`Sidebar collapsed`). Hamburger `≡` appears in top bar when fully collapsed (`Both collapsed`).
  - Right chat drawer: full conversation ↔ vertical edge handle showing rotated orchestrator name + live dot (`Chat drawer collapsed`).
  - **Both collapsed** = full-width focus mode (canvas-priority).
- Collapse reflows the main canvas wider (project cards go 2-col → wider, KPI strip stretches). State is per-rail and reversible via the edge handle.

### 3.4 Status footer / live indicators (no traditional footer; status is ambient)
- There is **no bottom status bar**; status is surfaced ambiently:
  - Top bar: `● N live` session counter.
  - Sidebar rows: per-project/per-goal status words + colored dots + counts.
  - Chat drawer footer: live-vs-stopped helper text ("…is live — message will be queued" vs "Agent is stopped — you're driving").
  - Card footers: per-entity metrics (beads/live/stalled/cost/age).
  - Sidebar footer: Settings + user avatar.
- **Color-coded state vocabulary (consistent everywhere):** green = Working/Building/live/merged; blue = Reviewing/Review; amber/orange = Question/near-cap/changes-requested/escalation; red = Blocked/stalled/destructive; gray/dim = Idle/Paused/Pending/no-telemetry/abandoned. The Build graph legend codifies four: Working/Review/Question/Blocked.

### 3.5 Information density
- High density, terminal-inspired. Monospace for IDs/paths/logs/metrics; small uppercase letter-spaced section labels (`NEEDS YOU`, `PER-PROJECT OVERRIDE`, `NATURAL LANGUAGE`). Cards pack a header + body + footer-metrics triad. Live bead cards render actual terminal log tails with a block cursor `▮`. Costs/tokens shown pervasively (`$4.10 · 1.9M tok`, `8m $0.40`).

### 3.6 Visual design language
- **Theme:** dark-first (near-black canvas, slightly lighter card surfaces). Light theme marked "soon".
- **Typography:** two registers — a clean UI sans for titles/labels and a **monospace** for identifiers, paths, terminal output, metrics, and breadcrumbs. Section headers are small-caps / uppercase with tracking.
- **Color/accent:** restrained; **green is the primary accent** (brand `◆ orc`, primary buttons `+ New project`/`+ New goal`/`Create goal →`, live dots, working state). Status palette as in 3.4. Accents used sparingly against a neutral gray-on-dark base.
- **Borders/radii:** subtle hairline borders on cards/inputs; small rounded corners (~6–8px) on cards, pills, chips, buttons. Selected/alert cards get a 1px colored border (red for blocked, amber for question/awaiting).
- **Iconography:** minimal line icons (Hub grid, Inbox envelope, Settings gear, type tags `?`/`!`/`⚠`); status conveyed primarily by colored **dots** and **words**, not heavy icons. Chevrons/handles for collapse.
- **Buttons:** primary = green outline/solid; secondary = ghost/outline; pills for Command and toggles; segmented controls for mutually-exclusive choices (harness, view modes, Draft/Extend/Review, $/tokens).

### 3.7 Domain vocabulary mapping (UI label → product concept)
| UI label | Product/domain concept |
|---|---|
| Hub / "Everything" | Root orchestrator workspace (all projects) |
| Root-orc | Root Orchestrator (conversational, cross-project) |
| Project / Project-orc | Project Orchestrator |
| Goal (`feat/…`,`fix/…`,`task/…`) / **Captain** | Goal + Goal Orchestrator (runs in goal worktree) |
| Architecture Board / roles | Planner-phase advisor personas (Lead Architect, Principal Eng, Security, Data) |
| Bead (`bd-xxxx`) | Unit of work (Beads/Dolt) assigned to one engineer |
| Engineer / Reviewer / Worker | Engineer agent session + Reviewer sub-agent (the review loop) |
| Bento / Graph | Two views of the goal's beads (grid of sessions / dependency DAG) |
| Phase stepper (Investigate→Deliver) | SDLC lifecycle phases (the configurable hooks) |
| Inbox / "live condition queue" | Cross-cutting human-attention queue (questions, blocked, plan-review, review escalation, delivery) |
| YOLO / Interactive | Autonomy posture (approval gates skipped vs human-in-loop) |
| Harness | Agent CLI adapter (claude/opencode/codex/gemini) |
| Lifecycle (NL fields) | `[planning]`/`[dispatch]`/`[worktree]`/`[review]`/`[delivery]`/`[approval]` config as natural-language hooks |
| Usage & cost | Spend governance from agent-CLI telemetry |
| Fantastical labels | Optional orc-themed label skin (data unchanged) |

---

## 4. Complete screen inventory

| # | File | Screen | Domain level | Primary regions | Key data | Notable controls | Notable states |
|---|---|---|---|---|---|---|---|
| 1 | `Home _ root-orc session.png` | Home / Hub | Root | sidebar, top bar, KPI strip, project-card grid, chat drawer (Root-orc) | needs-you/stalled/shipped/spend KPIs; per-project goals + metrics | `+ New project`; project/goal links; chat composer (Stop/Queue) | idle project dimmed; needs-you; stalled red |
| 2 | `Project _ project-orc session.png` | Project | Project | sidebar, top bar, goal-card grid, Goal History table, chat drawer (Project-orc) | goal status/type/phase-bar/metrics; history (type/goal/result/cost/when) | `+ New goal`; goal links | building/blocked(red border)/paused(dim); merged/abandoned |
| 3 | `New goal _ creation flow.png` | New goal (modal) | Project→Goal | centered modal over dimmed Project | goal description; optional plan/direction; co-plan toggle | Draft/Extend/Review segmented; ⌘Paste/⌘.md; co-plan + On/Off toggle; Cancel / Create goal → | co-plan on; seeded-vs-empty plan helper |
| 4 | `Goal _ Plan _co-planning loop_.png` | Goal · Plan | Goal | sidebar, top bar, phase stepper, Architecture Board, Proposed Plan doc, chat drawer (Captain) | board roster + consensus status; plan.md sections; decisions flagged | plan/spec/Document/Decisions tabs; +Add/remove role; Send | deliberating→consensus→presented; decision flagged |
| 5 | `Goal _ Build _bead bento_.png` | Goal · Build (Bento) | Goal | phase stepper, 2×2 bead-terminal grid, chat drawer (Captain) | per-bead live log, status, worktree/runtime/cost | Bento/Graph toggle; click bead | working/reviewing·R2/question(paused)/resolving |
| 6 | `Goal _ Build _dependency graph_.png` | Goal · Build (Graph) | Goal | phase stepper, DAG canvas, legend; rails collapsed | bead nodes + dependency edges, depth layout | Bento/Graph toggle; click node | working/review/question/blocked/pending; legend |
| 7 | `Session _ engineer _ reviewer _leaf_.png` | Session (leaf) | Bead | engineer pane + reviewer pane (split), two composers | engineer transcript + takeover; reviewer verdict/round | Engineer/Reviewer/Split toggle; Related beads ▾; Send / Stop+Queue | stopped(you driving) vs live; question awaiting; changes-requested |
| 8 | `Inbox _ live condition queue.png` | Inbox | Cross-cutting | sidebar, top bar, tabs, filter chips, item rows | typed items: plan-review/question/blocked/escalation/delivery + source/age | Active/History tabs; type+project filters; Review/Answer/Resolve/View | active vs read-unresolved(dim) vs resolved |
| 9 | `Command palette _K_.png` | Command palette | Global overlay | centered overlay over dimmed screen | grouped Jump/Chat/Act results | fuzzy input; ↑↓/↵/⌘↵ | selected row; destructive (red) |
| 10 | `Sidebar collapsed _ reopens_.png` | Sidebar collapsed | Layout | thin icon rail + canvas + drawer | Hub content reflowed | reopen chevron | rail collapsed |
| 11 | `Chat drawer collapsed _edge handle_.png` | Drawer collapsed | Layout | sidebar + canvas + edge handle | rotated orchestrator name + live dot | expand handle ‹ | drawer collapsed |
| 12 | `Both collapsed _ full-width focus.png` | Both collapsed | Layout | hamburger top bar + full-width canvas + edge handle | full-width project cards | ≡ + edge handles | focus mode |
| 13 | `Settings _ Agent CLI _harness _ autonomy_.png` | Settings · Agent CLI | Settings | settings sub-nav + content | default harness; per-project overrides; YOLO map | harness segmented; inherit/override dropdowns; YOLO toggle; scope selector | selected harness; inherit vs override; YOLO |
| 14 | `Settings _ Lifecycle _NL hooks_.png` | Settings · Lifecycle | Settings | settings sub-nav + phase-grouped NL fields | per-phase NL hook fields (plan/decompose/dispatch/setup/build/review…) | scope selector; NL textareas; ask/auto radios | empty(default) vs filled; ask vs auto |
| 15 | `Settings _ Usage _ cost.png` | Settings · Usage & cost | Settings | settings sub-nav + summary/budgets/per-project | today/7d/30d spend; caps; alert threshold; per-project bars | $/tokens toggle; cap inputs; threshold slider | within-budget(green) vs near-cap(amber); no-telemetry |
| 16 | `Settings _ Appearance.png` | Settings · Appearance | Settings | settings sub-nav + theme/labels | Dark/Light(soon); Standard/Fantastical mapping | theme radios; naming-style radios; info popover | Dark active; Light disabled; popover open |
