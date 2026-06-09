# FD-1 — Design Narrative & Future Direction (Orc greenfield rewrite)

**Source authority:** `v2-specs/Orc Design Specification.md` ("Orc — Comprehensive Design Specification") is the PRIMARY authoritative source and was read in full (746 lines). A byte-identical copy lives at `v2-specs/_design-workspace-orc-ui-v2/project/Orc Design Specification.md`. The design bundle README (`v2-specs/_design-workspace-orc-ui-v2/README.md`) is a Claude Design handoff pointing at HTML/CSS/JS prototypes (`orc-ui-v3/project/`, though the local bundle is labeled `orc-ui-v2` and ships `.jsx` prototypes + `hifi.css`/`mobile.css`). JSX prototypes were scanned and CORROBORATE the spec's vocabulary with zero divergence (Fantastical map, role names, 8 phases all present). The hosted design file `https://api.anthropic.com/v1/design/h/qLbSEnMDIs7DlXPQLOX-Gw` returned **HTTP 404** via WebFetch — unavailable; local spec is authoritative and self-sufficient.

> NOTE: The spec references a **companion document** "*Orc — UI/UX Design Specification (v2)*" (the product/orchestration model). That companion is **NOT present** in `v2-specs/` (only the design-and-build spec and the design bundle exist). This is a gap (see Open Questions). Where the two overlap, the present spec governs UI/layout/interaction/visual.

> SCOPE CAVEAT: This spec is a **DESIGN** spec ("design-and-build spec that operationalizes [the model] screen by screen"). It explicitly says "No implementation code is included" and "Build to the intent." Backend/daemon architecture (tmux, send-keys, multiplexing, SQLite) is **largely IMPLIED by the design, not specified here** — the design surfaces consume backend signals but the spec does not define the daemon. The CONTEXT brief (not the spec) is the source for the daemon/tmux-messaging/no-`-p` decisions. Flagged throughout.

---

## (a) Product Vision & North-Star

- **What Orc is:** "A local-first, single-binary web app (runs on localhost) for orchestrating a recursive hierarchy of AI coding agents that plan, build, review, and ship software." (§1)
- **Harness-agnostic:** Orc *drives* an underlying agent CLI (Claude Code, OpenCode, Codex, Gemini); it does **not** replace it. It is a **management and interaction surface, explicitly NOT a code editor.** (§1)
- **Audience:** Engineers managing fleets of agents. Dense, keyboard-first, information-rich. Reference points: **Linear** (structure/calm density), **Raycast** (command speed), **VS Code / Zed** (developer shell, "terminal truth"). (§1)
- **Two first-class form factors from one design system:** desktop workstation (dense, multi-pane) + **mobile companion** (command-and-triage, NOT a workstation). Mobile is 1:1 with desktop (§29.13). (§1, §29)
- **Five design pillars (§1):**
  1. **The screen is the session** — each survey level *is* that orchestrator's session (its visibility + its conversation). No separate chat.
  2. **One surface, two faces** — conversation and live agent output are the same stream; no "chat vs terminal" split.
  3. **Human-in-the-loop by design, not by default** — human only where judgment matters (planning, approvals, escalations); most work runs hands-off.
  4. **Legibility over decoration** — color/weight/motion carry meaning; nothing ornamental.
  5. **Propose, don't act** — foreground what agents *intend* to do and where they're stuck; make steering cheap.
- **Anti-slop hard rules (non-negotiable, §1):** no glow; no box-in-box; no saturated filled status pills (no "pill inflation"); no mono-everything; **no chatbot bubbles** (user turns are terminal-style entries, not speech bubbles); no oversized marketing type; no floating-card-soup (separate by seams + elevation, not heavy outlines); ⌘K trigger is a **button, not a fake input**; no dead vertical space.

---

## (b) System Architecture (as the design implies + CONTEXT brief)

The spec is a UI spec; it describes the surfaces that *sit on top of* the backend. The backend architecture below is assembled from what the design **requires** (the signals it consumes) plus the CONTEXT brief. Clearly separated:

### Architecture the DESIGN explicitly requires
- **Local-first single binary on localhost** (web app served locally). (§1)
- **Backend-emitted conditions:** the Inbox + "Needs you"/"Stalled" metrics are driven by **backend-emitted, auto-resolving conditions that route up the hierarchy** — explicitly "Orchestrator-owned signal, not a UI heuristic." (§11, §26, §28)
- **Live agent output stream** rendered into the same panel as conversation (the "one surface, two faces" requirement) — implies a live read channel from each agent process to the UI. (§9, §17, §18)
- **State-driven composer** keys off **per-agent live/stopped state** ("‹node› is live — message will be queued" vs "Agent is stopped — you're driving") — implies the backend reliably tracks each process's running state and accepts queued messages. (§10)
- **Cost/token telemetry ingestion:** "Orc ingests this locally and rolls it up the subtree: session/bead → goal → project → workspace." **Claude Code first** (natively emits per-request cost+token, attributable to agent/session). Live cost ticks ~10s. (§27)
- **Health/check-in engine:** parent orchestrator runs a **check-in with two configurable timeouts** (stall → mark Stalled + raise signal; restart → auto-respawn the agent process **in its existing worktree**). Dead = unrecoverable; never auto-torn-down (worktree may hold uncommitted work). (§28)
- **Git/worktree topology:** goal branch off main; each bead branches off the goal branch; approved beads **fast-forward-merge** back; divergence rebases; true conflict **spawns the conflict-resolver agent**. (§24)
- **Internal bead decomposition engine:** plan approval "hands off to Orc's internal bead decomposition — the user never edits a bead graph." Plan is `plan.md` (prose) + `plan.json` (structured: decision points, metadata, round/version) that "drives the Decisions view and the internal bead decomposition." (§14, §16)
- **Per-harness auto-accept flag mapping:** YOLO maps to claude `--dangerously-skip-permissions`, codex `--dangerously-bypass-approvals-and-sandbox`, gemini `--yolo`, opencode file-based. (§20)

### Architecture from the CONTEXT brief (NOT in this spec — verify against companion doc)
- Tauri 2 + React + Tailwind v4 + strong TS UI over a **long-running backend orchestration DAEMON**.
- Daemon wraps each agent CLI **inside tmux**, drives it by **sending prompts via tmux messaging (`send-keys`)** — NOT `claude -p` / headless (headless is being **removed**).
- Reads output back through tmux; keeps many agents alive = **multiplexed read+write**.
- **State persists in SQLite.** (Spec says "local-first single binary"; the SQLite backing store is the CONTEXT-brief decision, consistent with but not named in the design spec.)
- Stated v1 failure mode being fixed: stale/broken/blocked/unanswered agents → motivates the Health engine (§28) and the reliable per-process state tracking behind the state-driven composer (§10).

### Named components/services (UI component vocabulary, §30)
Shell (sidebar + top bar + conversation dock + main); State-driven composer; Metric cell; Project/Goal/Bead-mini-terminal cards; Terminal stream block; Lifecycle rail; Dependency graph; Inbox row; Dependency-aware bead picker; Architecture-board roster; Rendered plan document; Settings primitives (sub-nav, scope selector, NL-hook field, ask/auto gate radios, harness segmented selector, inherit/override row, money input, threshold slider, spend-vs-cap meter, label-map popover); Command palette; Status atoms (dot+label, tinted chip, live nub w/ halo+pulse). Mobile additions (§29.15): bottom tab bar, top app bar, conversation bar, pull-up conversation sheet, single-column cards, horizontal lifecycle rail, vertical DAG, Settings list hub, touch form controls.

---

## (c) Canonical Domain Vocabulary + FULL Surface/Screen Inventory

### Agent / node names (orchestrator tiers + workers) — EXACT terms
| Node | Session id | Notes |
|---|---|---|
| **Root-orc** | `root-orc` | Hub-level orchestrator; "what is the state of everything?" |
| **Project-orc** | `project-orc` | Project-level; "how is this codebase doing?" |
| **Captain** | `goal-orc` | Goal-level orchestrator. "Captain" is the canonical UI name for goal-orc. THE lifecycle hinge. |
| **Engineer** | (worker) | Leaf agent in an isolated worktree, one bead. |
| **Reviewer** | (worker) | Reviews bead output; round-based ("Round 1"). |
| **Conflict-resolver** | (worker) | Supervised agent spawned when an approved bead can't cleanly merge. Its own role-tagged card/pane. |
| **Board** / **Architecture Board** | (planning) | Multi-agent planning roster: Lead Architect · Principal Eng ×2 · Security · Data. Deliberates to consensus, then presents. User-manageable roster. |
| **Scouts** | (investigate) | Roster during the Investigate phase; produce "findings streams." |
| **You** | — | The human; turns tagged "You · took over". |

Dock conversation roles labeled: Root-orc, Project-orc, Captain, Board, You. (§9)

### Conversation-turn rendering vocabulary
- **Native mode** (dock default) = current screen's orchestrator. **Reach mode** = "talking to: ‹node›" + "← back to ‹native›" return; reach *replaces* native (never two conversations at once). (§9)
- **"You · took over"** — left-accent terminal entry tag for human turns. There is **no explicit "take over" verb** — driving a stopped agent simply sends; confirmed after the fact by the tag. (§9, §10)

### Lifecycle vocabulary — the canonical 8-phase sequence (§15, §24)
`Investigate · Plan · Decompose · Dispatch · Setup · Build · Review · Deliver` (configurable default rail).
Phase → roster/work mapping (§15):
| Phase | Roster | Work |
|---|---|---|
| Investigate | scouts | findings streams |
| Plan / Decompose | architecture board | rendered plan doc + decisions (§16) |
| Dispatch / Setup / Build / Review | engineers · reviewers · conflict-resolver | bead bento ⇄ dependency graph (§17) |
| Deliver | — | delivery summary / handoff state |

### Status/state vocabulary + semantic colors (§2, §5, §6)
- States: **Live/working/building/healthy** (Green `#5bd06b`); **Reviewing/plan/in-flight** (Blue periwinkle `#7aa2f7`); **Question/needs-you/attention/warning** (Amber gold `#e0af68`); **Blocked/stalled/escalation/failure** (Red coral `#ec6a5e`); **Idle/paused/pending/done-neutral** (gray quaternary/tertiary).
- **Two hard reservations:** Green = live/primary ONLY (never "needs you," never decoration — "if everything is green, nothing is"); **Cost is NEVER status-colored** (always neutral mono tertiary) — sole exception is the budget meter going amber at/over cap.
- Status STATUS words (mono, on cards): WORKING / REVIEWING · R2 / QUESTION / RESOLVING / PENDING / BLOCKED / PAUSED / IDLE.
- **Self-explanatory copy:** humane label overrides cryptic condition name — e.g. a paused engineer awaiting a human answer reads **"Awaiting your answer,"** not "Question" (the `QUESTION` condition still drives routing). (§6)

### Casing law (§6)
- **Title Case** = all interface labels (statuses, role/node names Root-orc/Project-orc/Captain/Engineer/Reviewer/Board/You, postures, goal types Feature/Bug fix/Task, section headers).
- **lowercase monospace** = machine truth (branch `feat/rate-limiting`, project `wrkbelt`, paths `~/code/wrkbelt`, bead ids `bd-c3d4`, harness names `claude`/`opencode`/`gemini`, token/cost values).
- **UPPERCASE** = eyebrow/section micro-labels and Inbox KIND labels (PLAN REVIEW, QUESTION, BLOCKED).
- Counts/phrases stay lowercase ("3 active", "2 need you", "1 stalled").

### Autonomy posture vocabulary
**YOLO / Interactive / Idle** — visible per-project posture (neutral label). (§11, §13, §25)

### Fantastical naming map (§23, corroborated in JSX prototypes) — chrome words ONLY
| Standard | Fantastical |
|---|---|
| Hub | The Hall |
| Project | Territory |
| Goal · Captain | Campaign · Warchief |
| Workers | Warband |
Statuses, paths, ids, project names, and data NEVER rename.

### FULL DESKTOP SURFACE INVENTORY (§7–§23)
1. **Application Shell** (§7) — three-region: Sidebar (~236px, collapsible, content sidebar not icon rail; `◆ orc` wordmark; Hub + Inbox destinations; Projects section w/ "+"; only current project expanded; only active goals nested under a vertical guide line; quiet raised selection, no green accent bar; footer Settings gear + avatar). Top bar (~46px: borderless mono breadcrumb left; right cluster = live nub + "N live", ⌘K Command **button**). Main (per-screen body). Dock (~312px right, collapsible).
2. **Conversation Dock** (§9) — current orchestrator's conversation; header = node name + trailing live nub (`Captain ●`); native/reach modes; interleaved transcript + live stream; green live edge; composer pinned bottom; collapses to thin right-edge handle (green edge, halo'd live nub, expand chevron, vertical node name).
3. **State-Driven Composer** (§10) — one shared component (dock + session panes). Live → status "queued", primary **Queue**, **Stop shown**. Stopped → "you're driving", primary **Send**, **Stop REMOVED (not disabled)**. "Stopped" defined per node type (worker = idle/awaiting; orchestrator = has presented + awaits you).
4. **Hub / Home / root-orc** (§11) — title "Everything" + subtitle (`root-orc · 3 projects · 7 goals live`); **+ New project**; **metrics row of four** (Needs you [amber], Stalled [red], Shipped [w/ trend], Spend [neutral, "cost unavailable" when no telemetry]); **Projects bento** (per-project card: dot + name + posture; mono path line; amber attention line; live goal preview rows; mono status-bar footer; idle dimmed; empty = "No active goals").
5. **Inbox** (§12) — deliberate **non-session** screen; a triage **queue**, not a dashboard. Live auto-clearing condition queue; read ≠ resolved; History view for resolved. Header + subtitle; Tabs (Active [count] / History); Filters (type chips: All types, Question, Blocked, Plan, Review, Delivery + "All projects ⌄" scope; RESOLVED is never a filter). Rows: **paired icon+KIND lead** (vertically centered: `◎ PLAN REVIEW`, `? QUESTION`, `⊘ BLOCKED`, `⚠ ESCALATION`, `⇧ DELIVERY`) + bold title + dimmed context + mono meta (location · age) + action button (Review/Answer/Resolve/View, primary green-outline). No hard dividers; "Earlier · read but unresolved" label, read rows dimmed.
6. **Project / project-orc** (§13) — header (name + status; mono subline `~/code/wrkbelt · claude · 3 engineers`; right: autonomy posture, neutral cost rollup pill `24h $12 · 640k tok`, **+ New goal**). **Active & Paused Goals** bento (goal cards: dot + branch + colored state; phase-progress underline; embedded mono live activity feed; mono footer `4 beads · 0 live · $5 · 2h`; blocked = red edge; paused recede). **Goal History** dense table (Type · Goal · Result `merged · PR#412`/`abandoned` · Cost · When).
7. **Flow — Creating a Goal** (§14) — focused modal. Fields: (1) **Describe the goal** (primary multi-line); (2) **Bring a plan or a direction** (optional, single input spanning **Draft / Extend / Review** auto-detected + overridable mode; "⎘ Paste · ↥ .md"); (3) **Shape the plan with me** (toggle + NL — on = join board loop, lands in Plan-phase Goal screen; off = autonomous YOLO path). Footer Cancel + **Create goal →**. Decomposition is internal — flow never asks user to define beads.
8. **Goal / Captain · The Lifecycle Hinge** (§15) — MOST IMPORTANT screen. Header (mono branch title `feat/rate-limiting`; subline "Captain · 4 workers · 1 awaiting you"; right neutral goal cost pill `goal $4.10 · 1.9M tok`). **Lifecycle rail** (horizontal 8-phase: done = green-ringed check, current = spinning indicator + halo, future = empty ring; labels centered BELOW nodes; green done-connectors; never clips). Body = `roster + work` inhabited per phase.
9. **Sub-Surface — Co-Planning & Architecture Board** (§16) — Plan-phase face. **Architecture Board panel** (specialist roster + "+ Add or describe a role"; header "Deliberated to consensus · Presented"; user-manageable). **Proposed Plan panel** = companion pair: plan.md (rendered full: overview, approach, architecture, work-breakdown note, risks; user-editable) + plan.json (structured: decision points, metadata, round/version). Toggles: plan.md/plan.json file toggle + Document/Decisions view toggle. Right contents+decisions rail (decision points amber). **V1: decision points are a FLAT rail/Decisions list, NOT inline-anchored callouts** (inline `⚑` anchor = deliberate fast-follow). Co-planning **loop** (present → user pushback via conversation or direct doc edit → re-spins SAME board → repeat → **Approve plan →**). Plan actions: Approve plan → (primary) + Send feedback (re-spin board). Tool-agnostic (OpenSpec/Kiro/etc are optional NL hooks, never coupled).
10. **Sub-Surface — Build & Review** (§17) — **Bento ⇄ Graph** toggle. **17.1 Bead Bento** (default): bead mini-terminal cards (header: dot + bead id mono + name + STATUS word; body: real multi-line terminal block / editor-black, 3–6 scrollback lines, semantic glyphs `$ › ✓ ! ⚠ ✕`, blinking cursor, top fade; footer mono worktree · age · per-bead cost; question/blocked = warm amber-tint bg + amber edge; conflict-resolver as own tagged card). **17.2 Dependency Graph**: bead DAG, layered L→R by depth, **mirrored around a horizontal centerline**, smooth bezier "depends-on" edges (neutral seam), status-bordered nodes (id + name + state), legend; mobile rotates to top-to-bottom.
11. **Session (Engineer / Reviewer / Conflict-Resolver)** (§18) — the leaf; the page *is* the live stream. Header leads with **bead identity** `bd-c3d4 · rate-limit-tests` (NOT the role); leaf-state chip ("Awaiting your answer"); **dependency-aware bead picker** ("beads ▾", grouped Depends on / Current / Blocks · N downstream); view control **Engineer | Reviewer | Split** (+ conflict-resolver); neutral live cost. Panes: **Spine (engineer)** (status nub green + bold "Engineer"; rendered stream; "You · took over" entries; state-driven composer); **Companion (reviewer)** (recessed but fully interactable; blue nub + "Reviewer" + round meta; verdict line; collapsible prior rounds; own composer); **Conflict-resolver** (same leaf surface). Unified header grammar everywhere: status nub + bold node/role name + faint meta right.
12. **Command Palette (⌘K)** (§19) — Raycast-style overlay; prompt input (`›` + cursor); grouped results; key-hint footer (`↑↓ navigate · ↵ jump · ⌘↵ chat`). Groups: **Jump to** (project/goal/bead by name/id, cross-hierarchy, rewrites breadcrumb), **Chat with** (any node's conversation, opens reach mode), **Act** (context actions: Answer top inbox item, Stop bd-X, New goal…), **Go to** (Hub, Inbox, Settings). Right-click context menu for role-aware actions.
13. **Settings — Agent CLI** (§20).
14. **Settings — Lifecycle** (§21).
15. **Settings — Usage & Cost** (§22).
16. **Settings — Appearance** (§23).
- **Collapsed states (§8):** Sidebar-collapsed (hidden, ☰ reopens, content widens); Dock-collapsed (thin handle); Both-collapsed (full-width focus view).

### FULL MOBILE SURFACE INVENTORY (§29) — 1:1 parity (§29.13)
Bottom tab bar (4: **Hub · Inbox · Search · Settings**; Inbox amber badge). Drill-in nav replaces sidebar tree (Hub→Project→Goal→Session, back chevron). Two archetypes: **tab destinations** (keep tab bar) vs **pushed work surfaces** (back chevron, no tab bar, own bottom region). Screens: Hub (2×2 metrics grid + stacked project cards); **Inbox (the mobile centerpiece/hero)** (Active/History segmented; stacked rows; sticky action buttons); Project (pushed); **Goal · Build · Graph · Plan** (horizontally-scrolling lifecycle rail; single-column stacked bead terminals; vertical mirrored DAG; **Plan = decisions-first** amber callout + read-optimized plan.md + sticky Send feedback / Approve plan →); Session (Engineer|Reviewer **segmented swap, not split**; bead picker); Command palette (Search tab); New goal (pushed, sticky Create goal →); Settings (list hub → 4 pushed detail pages). Conversation: dock → **conversation bar ⇄ pull-up sheet** (~78%, grabber, dimmed scrim). Composer identical (Stop hidden when stopped). Touch: ≈44px hit targets; no hover affordances; primary actions at bottom. Target 402×874 iPhone-class, dark-only at launch. **Sidebar-collapse has NO mobile twin** (structurally N/A); dock-collapse fully represented by bar⇄sheet.

---

## (d) Agent Hierarchy & Lifecycle

- **Recursive tier hierarchy:** Root-orc → Project-orc → Captain (goal-orc) → workers (Engineer / Reviewer / Conflict-resolver), plus ephemeral planning rosters (Architecture Board, Scouts). "The screen is the session" — each tier's screen *is* its orchestrator session. (§1, §11–§18)
- **Goal lifecycle:** the canonical configurable 8-phase rail (Investigate → Plan → Decompose → Dispatch → Setup → Build → Review → Deliver). (§15, §24)
- **Beads:** unit of work; `bd-c3d4`-style ids; live in a DAG with depends-on edges; internal decomposition from the approved plan (user never edits the bead graph). Bead states: WORKING / REVIEWING·Rn / QUESTION / RESOLVING / BLOCKED / PENDING. (§14, §16, §17)
- **Worktrees:** each bead branches off the goal branch in an isolated worktree; footer shows worktree path; respawn happens "in its existing worktree." (§17, §24, §28)
- **Branch topology:** goal branch off main; bead branches off goal branch; approved beads **ff-merge** back; divergence rebases; true conflict spawns conflict-resolver; **never merge to main unless user explicitly requests** (consistent w/ v1 CLAUDE.md). (§24)
- **Planning:** multi-agent Architecture Board (not a lone planner); deliberates to consensus then presents; co-planning is a loop the user shapes. Investigate phase uses scouts → findings. (§16)
- **Review:** round-based ("Round 1", "REVIEWING · R2"); reviewer pane recessed but interactable; verdict line; max-rounds escalates. (§18, §25)

---

## (e) Autonomy / Approval / Review-Loop / Delivery Model (§24, §25, §26)

- **Autonomy is per-project; planning involvement is chosen per-goal at creation.** Most users run **YOLO** (hands-off, monitoring surface); **Interactive** is first-class (approval surface). (§25)
- **YOLO master posture** lives in **Settings → Agent CLI** (NOT Lifecycle) — it maps to the harness auto-accept flag AND skips Orc's gates. (§20, §25)
- **Two binary approval gates** (ask/auto radios, Settings → Lifecycle): **Approve dispatch**, **Approve merge**. Plus **natural-language involvement conditions** (involve me in plan / delivery). (§21, §25)
- **Hard safety net (always escalates, even in YOLO, cannot be disabled):** blocked worker that can't self-resolve; max review rounds exhausted; merge conflict the conflict-resolver can't settle; out-of-scope discovery; any question/escalation. (§25)
- **Conditions (NINE types, backend-emitted, auto-resolving, route up hierarchy → Inbox; §26):**
  | Condition | Emitter | Needs you? | Auto-resolves when |
  |---|---|---|---|
  | PLAN_REVIEW | goal-orc | yes | you review and it proceeds |
  | QUESTION | goal-orc (engineer) | yes | you answer |
  | BLOCKED | engineer | yes | the block clears |
  | GOAL_REVIEW | goal-orc | yes | you review and it proceeds |
  | DELIVERY | goal-orc | yes | you approve delivery |
  | ESCALATION | goal-orc | yes | you intervene (max rounds / unresolvable conflict / out-of-scope) |
  | PLAN_INVALIDATED | goal-orc | usually auto | planner/board re-engages |
  | CAPACITY | goal-orc | FYI | workers free up or you raise cap |
  | GOAL_COMPLETE | goal-orc | informational/ack | you acknowledge |
  - **"Needs you" = the six "yes" rows.** GOAL_COMPLETE never inflates it; PLAN_INVALIDATED / CAPACITY are FYI.
  - **RESOLVED is NOT a type** — it is the log entry appended when a condition clears; never an Inbox row or filter.
  - Merge conflict **spawns the conflict-resolver** (visible on Goal screen); emits ESCALATION only if that agent can't settle it.
- **Review loop:** engineer → reviewer round → verdict; not approved → re-spin; approved → ff-merge → teardown; max rounds → ESCALATION. (§18, §25, §26)
- **Delivery:** Deliver phase body = delivery summary / handoff state; DELIVERY condition gates on user approval; NL delivery pipeline hook + involve-me condition in Settings → Lifecycle. (§15, §21, §26)
- **Health (orchestrator-owned, §28):** stall timeout → mark Stalled + raise signal (red at Hub metric / project-sidebar stat / worker card); restart timeout → auto-respawn in existing worktree (surfaced quietly in stream); **Dead** = unrecoverable, reported+escalated, never auto-torn-down; **Capacity** = worker-limit FYI throttle. Timeouts + max-workers per-project in Settings → Lifecycle.

---

## (f) Settings Surfaces (§20–§23)

Consolidated to **FOUR pages** (each "earns its place"); shared left sub-nav; **every Workspace page carries a scope selector** ("Configuring: Root defaults ▾ / ‹project›"); config resolves **project → local → root**.
1. **Agent CLI** (§20) — Default harness (**segmented selector** across claude · opencode · codex · gemini; pick-from-set, never free-text); per-project inherit/override rows (root + project levels only); **Autonomy & permissions** = master **YOLO** toggle + per-harness auto-accept flag reference list. Hard safety net still escalates.
2. **Lifecycle** (§21) — per-phase NL hooks (slash command / prose / both; empty = sensible default; tagged "natural language"): Plan (Planning tool; Involve me; Architecture board roster management folded in here); Decompose (Bead creation); Dispatch (Assignment brief + **Approve dispatch** ask/auto); Setup·Build (Worktree setup); Review (Dev review; Goal review [empty = skip]; **Approve merge** ask/auto); Deliver (Delivery pipeline; Involve me). **Health at bottom:** Mark stalled after (e.g. 15m); Auto-restart after (e.g. 30m); Max workers (e.g. 3). Scope selector + pointer that YOLO is in Agent CLI.
3. **Usage & Cost** (§22) — **spend-governance home** (owns budgets, which raw per-project cost does not). Global `$ / tokens` unit toggle. Summary (Today / 7d / 30d stat cards: cost + tokens + pace). **Budgets & alerts:** editable workspace **monthly cap** (money input; agents pause+escalate at 100%) + **alert threshold slider** (% → Inbox notice). **Per-project caps:** spend-vs-cap meter (green; amber near/over cap) + inline editable cap; non-telemetry harness = "no telemetry · ‹harness›". Cost sourced Claude-Code-first; others honestly "cost unavailable / no telemetry," never $0.
4. **Appearance** (§23) — Theme (Dark active / Light "soon"); **Labels** = Naming style (Standard / Fantastical) + info "i" popover (explains Fantastical + Standard→Fantastical mapping table). Density toggles intentionally REMOVED (committed to single compact density).

Cut as "not earning their place": General, Planning board (folded into Lifecycle/Plan), Profile, interface-density. (§23, §31)

---

## (g) Explicit Technical Requirements / Constraints / Decisions

From spec (Decision Log §31 + body):
- Local-first single binary on localhost; harness-agnostic; **NOT a code editor**. (§1)
- Visual: deep neutral-cool dark theme (shadcn/Linear/Tokyo Night spirit). **Exact tokens stated as design decisions** — surface ramp (`#060607`→`#0a0a0b`→`#0d0d0f`→`#0f0f12`→`#1a1a1d`; terminal black `#060607`); seams `rgba(255,255,255,.055/.10/.16)`; text ramp (`#e8eaed`/`#9096a0`/`#646a73`/`#42474f`); **reserved Orc green `#5bd06b`** (+ bright `#82e592`); status family blue `#7aa2f7` / amber `#e0af68` / red `#ec6a5e`. **Tinted-chip rule:** status color at ~6–15% opacity fill + status-color text, never solid saturated block. (§2)
- Typography: **two families only — Inter (UI 400–700) + JetBrains Mono (machine truth 400–600)**; hierarchy by **weight+color, not size**; compressed small scale (base 11.5px/400; screen title 13px/600; terminal ~10.5–11px mono; eyebrow 9.5px/600 uppercase). Oversized type = slop signal. (§3)
- Iconography: **Lucide-style line icons (~16px chrome, 1.9 stroke); NO emoji anywhere**; in-terminal glyphs `$ › ✓ ! ⚠ ✕` are the one mono-symbol exception. Radii: cards ~8px, controls ~6px, inputs ~7px, modals ~11px; nothing pill-shaped except toggle tracks. Motion: ease-out/ease-in-out only, no bounce/spring; permitted = live nub pulse, active-phase spinner, terminal cursor blink (step, no glow), 120ms hover color, accordion/fade. (§4)
- Cost telemetry: **Claude Code first**; live cost ticks ~10s, never faked per-token; estimates flagged; non-telemetry never shows $0. (§27)
- Mobile: target 402×874 iPhone-class; dark-only at launch; safe areas respected (~58px top, ~26–34px bottom); ≈44px touch targets; no hover affordances; Session = swap not split. (§29)
- Plan companion pair plan.md + plan.json; **V1 decision points = flat rail/Decisions list, inline anchors deferred** (brittle backend). (§16, §31, §32)
- Per-project config resolution **project → local → root**; harness override root+project only. (§20)

From CONTEXT brief (architectural decisions NOT restated in spec): Tauri 2 + React + Tailwind v4 + strong TS; daemon wraps CLIs in tmux; **drive via tmux send-keys, NOT `claude -p`/headless (headless being removed)**; multiplexed read+write; **SQLite persistence**; pure greenfield, no "v2" in names, no influence from prior-rewrite artifacts.

---

## (h) Ambiguities / Gaps / Open Questions

**Spec's own Open Items & Deferred (§32):**
- **Light theme** — required, not yet designed (token system invertible); both form factors.
- **Exact Fantastical label set** — preview only; full string map TBD.
- **Budget-alert microcopy** + **Deliver-phase body detail** — to be specified.
- **Inline decision-point anchors** in plan doc — deliberate fast-follow after V1 rail.
- **Onboarding / first-run** (point at repo, select+auth harness, empty states) — acknowledged, screens not designed (desktop+mobile).
- **Tablet / medium breakpoint** — not yet specified.

**Additional gaps surfaced by this review (for downstream):**
1. **Companion doc missing.** "*Orc — UI/UX Design Specification (v2)*" (the product/orchestration model) is referenced but **not present in `v2-specs/`** — the deeper orchestration semantics may live there. Must locate or reconstruct.
2. **No backend/daemon spec.** This is a *design* spec; tmux send-keys / multiplexing / SQLite schema / process-state machine / condition-emission protocol / telemetry ingestion are IMPLIED but undefined. The reliable per-process state tracking (the v1 failure mode) needs a real backend spec.
3. **Bundle naming mismatch.** README says `orc-ui-v3/project/`; local bundle is `_design-workspace-orc-ui-v2/project/` with `.jsx` (not pure HTML) prototypes. CONTEXT forbids "v2" in proposed names — the design assets themselves use v2/v3 labels (artifact-only; don't propagate).
4. **Hosted design URL dead** (404) — no supplemental content; local spec is sole authority.
5. **"Setup" phase** appears as its own lifecycle node but shares a Settings hook with Build ("Setup · Build → Worktree setup NL") and shares the Build body face — its standalone UI body is unspecified.
6. **Reviewer/Engineer "Split" view** desktop behavior vs mobile swap is clear, but how Split composes two live composers + conflict-resolver simultaneously is underspecified.
7. **Decompose phase** has a roster (architecture board) + body (plan doc) shared with Plan; whether Decompose has a distinct visual body or is a fast transition is ambiguous.
8. **Condition→surface routing** for PLAN_INVALIDATED / CAPACITY / GOAL_COMPLETE (FYI/informational) — where exactly they render (not Inbox "Needs you") is not fully drawn.
