# Orc — Comprehensive Design Specification

> **Status:** Authoritative design handoff for engineering. Reflects the resolved product model and the high-fidelity design as built across the Orc Hi-Fi mockups.
> **Companion documents:** the product/orchestration model is detailed in *Orc — UI/UX Design Specification (v2)*; this document is the design-and-build spec that operationalizes it screen by screen. Where they overlap, this document governs UI, layout, interaction, and visual decisions.
> **Scope note:** No implementation code is included. Token values, sizes, and copy are stated as **design decisions**, not source. Build to the intent.

---

## Table of Contents

1. Product Context & Design Pillars
2. Visual Language — Color
3. Visual Language — Typography
4. Visual Language — Iconography, Spacing, Radii, Motion
5. Status & Semantic Color System
6. Copy, Casing & Labeling Conventions
7. The Application Shell
8. Navigation & Information Architecture
9. The Conversation Dock
10. The State-Driven Composer
11. Screen — Hub (Home / root-orc)
12. Screen — Inbox
13. Screen — Project (project-orc)
14. Flow — Creating a Goal
15. Screen — Goal (Captain) · The Lifecycle Hinge
16. Sub-Surface — Co-Planning & the Architecture Board
17. Sub-Surface — Build & Review (Bead Bento + Dependency Graph)
18. Screen — Session (Engineer / Reviewer / Conflict-Resolver)
19. Command Palette (⌘K)
20. Settings — Agent CLI
21. Settings — Lifecycle
22. Settings — Usage & Cost
23. Settings — Appearance
24. Cross-Cutting — The Goal Lifecycle
25. Cross-Cutting — The Autonomy Model
26. Cross-Cutting — Conditions & Notifications
27. Cross-Cutting — Cost & Token Economics
28. Cross-Cutting — Health (Stalled / Restart / Dead / Capacity)
29. Responsive Behavior & Mobile
30. Component Inventory
31. Decision Log
32. Open Items & Deferred

---

## 1. Product Context & Design Pillars

**What Orc is.** A local-first, single-binary web app (runs on localhost) for orchestrating a recursive hierarchy of AI coding agents that plan, build, review, and ship software. Orc is **harness-agnostic** — it drives an underlying agent CLI (Claude Code, OpenCode, Codex, Gemini), it does not replace it. It is a **management and interaction surface**, explicitly **not a code editor**.

**Who it's for.** Engineers managing fleets of agents. The tool is dense, keyboard-first, and information-rich. Reference points: **Linear** (structure, calm density), **Raycast** (command-driven speed), **VS Code / Zed** (developer-grade shell, terminal truth).

**Design pillars.**
1. **The screen is the session.** Each survey level *is* that orchestrator's session — its visibility plus its conversation. You don't open a chat elsewhere; you're already in it.
2. **One surface, two faces.** Conversation and live agent output are the same stream. There is no "chat vs terminal" split.
3. **Human-in-the-loop by design, not by default.** Put the human where judgment matters (planning, approvals, escalations) and nowhere else. Most work runs hands-off.
4. **Legibility over decoration.** Color, weight, and motion carry meaning. Nothing is ornamental.
5. **Propose, don't act.** The interface foregrounds what agents intend to do and where they're stuck, and makes steering cheap.

**Anti-slop hard rules** (non-negotiable): no glow; no box-in-box; no pill inflation (no saturated filled status pills); no mono-everything; no chatbot bubbles (your turns are terminal-style entries, not speech bubbles); no oversized marketing type; no floating-card-soup (panels separate by seams and elevation, not heavy outlines); the ⌘K trigger is a button, not a fake input; no dead vertical space.

---

## 2. Visual Language — Color

Orc uses a **deep, neutral-cool dark theme** in the spirit of shadcn / Linear / Tokyo Night. Surfaces are nearly black and separate by **subtle elevation steps and hairline seams**, never by heavy borders. A **single reserved green** is the only saturated brand color; status colors form a separate, harmonized family.

### 2.1 Surface ramp (background → elevated)
| Token | Value | Use |
|---|---|---|
| App canvas (body) | `#060607` | The void behind the shell; letterbox. |
| App background | `#0a0a0b` | Main content background. |
| Sidebar / raised strip | `#0d0d0f` | Sidebar, conversation dock, panel header strips. |
| Panel / card surface | `#0f0f12` | Cards, panels, metrics — a hair above background. |
| Control / input / kbd | `#1a1a1d` | Buttons, inputs, segmented controls, ⌘K trigger. |
| Terminal black | `#060607` | Inside terminal stream blocks (true editor black). |

### 2.2 Seams (prefer over shadows)
| Token | Value | Use |
|---|---|---|
| Hairline seam | `rgba(255,255,255,.055)` | Default panel/card/divider edge. |
| Seam (stronger) | `rgba(255,255,255,.10)` | Controls, segmented dividers. |
| Seam (strongest) | `rgba(255,255,255,.16)` | Modal/overlay edges, focused chrome. |

### 2.3 Text ramp
| Token | Value | Use |
|---|---|---|
| Primary | `#e8eaed` | Titles, active labels, machine truth at full strength. |
| Secondary | `#9096a0` | Body, descriptions, default conversational text. |
| Tertiary | `#646a73` | Metadata, paths, captions, eyebrows. |
| Quaternary | `#42474f` | Disabled, idle, the faintest scaffolding. |

### 2.4 The reserved accent — Orc green
| Token | Value | Use |
|---|---|---|
| Green | `#5bd06b` | **Reserved hard.** Live/active dots, the single primary action per context, in-stream success glyphs, the "you took over" accent bar, the conversation-dock live edge + nub, the active lifecycle node. |
| Green (bright) | `#82e592` | In-terminal success glyphs and blinking cursor. |

**Green discipline is a hard rule.** Green never decorates and never marks "needs you." If everything is green, nothing is. A live/healthy/primary signal — nothing else.

### 2.5 Status family (harmonized, deliberately softer than green)
These three share similar lightness and chroma so they read as one set and never out-shout the accent. They are always expressed as **a dot + colored text label** or a **tinted chip**, never a saturated filled pill.
| Token | Value | Meaning |
|---|---|---|
| Blue (periwinkle) | `#7aa2f7` | Review / plan / in-flight neutral process. |
| Amber (gold) | `#e0af68` | Needs you / question / attention / over-budget warning. |
| Red (coral) | `#ec6a5e` | Blocked / stalled / escalation / failure. |

**Tinted-chip rule.** Where a status needs a filled background (e.g. the Inbox count badge, decision callouts, reviewer verdict), use the status color at ~6–15% opacity as the fill with the status color as the text — never a solid saturated block.

### 2.6 Light theme
A light theme is a required future deliverable but is **not yet designed**. The token system is built as an invertible ramp so light mode is a straightforward remap, not a redesign.

---

## 3. Visual Language — Typography

Two families only. Hierarchy comes from **weight and color, not size** — the scale is intentionally compressed and small, matching modern developer tools.

| Role | Family | Notes |
|---|---|---|
| UI / chrome | **Inter** (400–700) | All labels, titles, body, buttons. Slight negative tracking on titles. |
| Machine truth | **JetBrains Mono** (400–600) | Branch names, project paths, bead ids, costs/tokens, harness names, and all streamed agent output. Mono is rare and load-bearing — it signals "this is literal." |

### 3.1 Type scale (the compressed standard)
| Element | Size / weight |
|---|---|
| Base UI text | 11.5px / 400 |
| Screen title | 13px / 600, tight tracking |
| Goal screen title (branch, mono) | 12.5px / 550 |
| Subtitle / page meta | 10.5px / 400, tertiary color |
| Metric number (Hub) | 14px / 550 |
| Card title | 11.5–12px / 550 |
| Inbox decision title | 12.5px / 600 |
| Eyebrow / section label | 9.5px / 600, uppercase, wide tracking, tertiary |
| Terminal / stream text | ~10.5–11px mono |

**Rule:** numbers and headings are never inflated. Oversized type is treated as a slop signal. If something needs emphasis, use weight (550–600) and primary text color, not a larger size.

---

## 4. Visual Language — Iconography, Spacing, Radii, Motion

**Iconography.** Crisp, single-weight **Lucide-style line icons** (≈16px in chrome, 1.9 stroke). No emoji anywhere. No unicode-glyph substitutes for real icons. Custom glyphs are restricted to the Orc mark. In-terminal status glyphs (`$ › ✓ ! ⚠ ✕`) are the one place small monospace symbols are used, and they are semantic, not decorative.

**Spacing.** Dense but rhythmic. Consistent gaps within a region; generous enough that nothing collides. No dead vertical space — an IDE is full.

**Radii.** Low and uniform: cards/panels ~8px, controls/buttons ~6px, inputs ~7px, modals ~11px. Nothing pill-shaped except true toggle tracks.

**Elevation.** Panels separate by background step + hairline seam. Real shadows are reserved for true overlays (modals, popovers, the command palette), which use deep, soft drop shadows over a dimmed, slightly blurred scrim.

**Motion.** Purposeful only. Easing is always ease-out or ease-in-out — no bounces, no spring. Permitted motion: the live nub pulse (slow opacity), the active-phase spinner, the terminal cursor blink (step, no glow), 120ms color transitions on hover, accordion/fade for disclosure. No infinite decorative loops on content.

---

## 5. Status & Semantic Color System

Every state in Orc maps to exactly one semantic color, applied consistently across the sidebar tree, project cards, goal cards, bead cards, the dependency graph, the Inbox, and session headers.

| State | Color | Where it appears |
|---|---|---|
| Live / working / building / healthy | Green | Active dots, building beads, live nub. |
| Reviewing / plan / in-flight process | Blue | Review rounds, plan-review conditions, plan phase. |
| Question / needs you / attention / warning | Amber | Questions, "Needs you" metric, over-budget meter, Inbox count. |
| Blocked / stalled / escalation / failure | Red | Blocked beads, stalled signal, escalations, failed runs. |
| Idle / paused / pending / done-neutral | Quaternary/tertiary gray | Idle projects, paused goals, pending downstream beads, cost figures. |

**Two reservations that must hold:**
- **Green = live/primary only.** Never "needs you," never decoration.
- **Cost is never status-colored.** Token/dollar figures are always neutral mono (tertiary), because cost is *information*, not status. The only exception is the **budget meter** turning amber at/over cap — and that is governance chrome in Settings, never the inline cost figures on cards or headers.

---

## 6. Copy, Casing & Labeling Conventions

**Voice.** Plain, declarative, operator-first. State the fact, then the next action. No "simply / just / easy / powerful." No emoji.

**Casing — the rule that governs every label:**
- **Title Case** for all interface labels: statuses (Reviewing, Blocked, Building, Question, Resolving, Pending, Idle), role/node names (Root-orc, Project-orc, Captain, Engineer, Reviewer, Board, You), postures (Interactive), goal types (Feature, Bug fix, Task), section headers (Active & Paused Goals, Goal History, Proposed Plan, Architecture Board).
- **lowercase, monospace** for machine truth — never Title-Cased: branch names (`feat/rate-limiting`), project names (`wrkbelt`), file paths (`~/code/wrkbelt`), bead ids (`bd-c3d4`), harness names (`claude`, `opencode`, `gemini`), token/cost values.
- **UPPERCASE** only for eyebrow/section micro-labels and the Inbox condition kind labels (PLAN REVIEW, QUESTION, BLOCKED), where the small-caps treatment is intentional.
- Counts and phrases stay lowercase ("3 active", "2 need you", "1 stalled") — they are sentences, not labels.

**Self-explanatory status copy.** Prefer plain phrases over jargon where a raw condition name would be cryptic. Example: a paused engineer awaiting a human answer reads **"Awaiting your answer,"** not "question." The underlying condition (`QUESTION`) still drives routing; the label is humane.

---

## 7. The Application Shell

Every screen except full-bleed overlays renders inside a three-region shell.

```
┌────────────┬───────────────────────────────────────────────┐
│            │  TOP BAR  (breadcrumb · live · ⌘K)             │
│  SIDEBAR   ├──────────────────────────────────┬────────────┤
│  (nav)     │  MAIN  (the screen body)          │  DOCK      │
│            │                                   │  (convo)   │
└────────────┴──────────────────────────────────┴────────────┘
```

### 7.1 Sidebar (left, ~236px, collapsible)
The persistent navigation surface — a **content sidebar**, not an icon rail.
- **Header:** a quiet `◆ orc` wordmark (green mark + "orc") and a collapse chevron. No bordered switcher box.
- **Primary destinations:** **Hub** (grid icon) and **Inbox** (tray icon, with a soft amber-tint count chip). The active destination gets a raised fill, no accent bar.
- **Projects section** with a "+" affordance. Each project is a row: disclosure caret + project name (mono) + a compact right-aligned status (`3 active`, `1 stalled`, `Idle`). **Only the current project is expanded**; others stay collapsed — this is required for scale (never nest every project's goals at once).
- **Active goals** of the expanded project nest beneath a **vertical guide line**, indented, in mono, each with a right-aligned colored state label (Reviewing / Blocked / Building). Goals carry no leading status dot — the guide line + indentation + the project disclosure caret establish containment; the colored state word carries status. Only **active** goals appear in the tree.
- **Selection** is quiet: a soft raised fill on the current node, no green accent bar (green stays reserved). Only the single current node highlights — ancestors merely sit expanded.
- **Footer:** Settings (gear) + a user avatar chip.
- **Collapse:** the chevron hides the sidebar entirely; the main content reflows to full width and a ☰ button appears in the top bar to reopen.

### 7.2 Top bar (~46px)
- **Left:** the **breadcrumb** — pure navigation, monospace, segment-by-segment (`◆ orc / wrkbelt / rate-limiting`), the current segment in primary text. **No border or box** around segments (it is text, not a control). When the sidebar is collapsed, a ☰ precedes it.
- **Right cluster:** a live indicator (pulsing green nub + "N live"), the **⌘K Command button** (a real button with a `›` prompt glyph + "Command" + a `⌘K` hint — never a fake input field), and nothing else heavy.

### 7.3 Main
The screen body. Its content is defined per screen (§11–§23).

### 7.4 Dock (right, ~312px, collapsible)
The current orchestrator's conversation. Detailed in §9.

---

## 8. Navigation & Information Architecture

**Two orthogonal axes:** *navigation* (where you're looking) and *communication* (who you're talking to). They never collide.

**Navigation is driven by four equally-first-class means:**
1. **Sidebar** — destinations + the project→active-goal tree.
2. **Breadcrumb** — the back-stack; drilling pushes a segment.
3. **In-view drilling** — clicking a project card, goal card, bead, or graph node.
4. **Command palette (⌘K)** — jump anywhere by name/id across the hierarchy.

**Drill vs jump.**
- **Drilling** pushes onto the breadcrumb back-stack (`orc › project › goal › bead`).
- **Jumping** (Inbox row, ⌘K, a cross-hierarchy node tap) can cross levels directly and **rewrites the breadcrumb to the target's canonical path** — that path becomes the new back-stack.

**Collapsed states** (both reclaim width and are first-class):
- **Sidebar collapsed** → hidden; ☰ in the top bar reopens; content widens.
- **Dock collapsed** → tucks to a thin right-edge handle carrying a green attention edge, a haloed live nub, an expand chevron, and the node name rotated vertical.
- **Both collapsed** → a full-width focus view of the body.

---

## 9. The Conversation Dock

The dock is the right-edge home of the **current screen's orchestrator conversation**. It is the only place a conversation lives — there is never a second floating chat.

**Header.** The node name in primary weight with the **live nub trailing the name** (`Captain ●`), so the name sits at the same left gutter as the conversation turns below it (the nub never indents the name). A collapse chevron sits at the right.

**Two modes, never two conversations at once:**
- **Native** (default): the current screen's orchestrator (`Root-orc` on Hub, `Project-orc` on Project, `Captain` on Goal).
- **Reach**: to talk to a *different* node, the header swaps to read **"talking to: ‹node›"** with a one-tap **"← back to ‹native›"** return. Reach mode *replaces* the native conversation; it does not stack a second panel.

**Body.** An interleaved transcript of conversation turns and live agent stream. Turn roles are labeled (Root-orc, Project-orc, Captain, Board, You). **Your turns are rendered as left-accent terminal entries tagged "You · took over"** — never as chat bubbles. Live agent output streams into the same panel.

**Live edge.** When open, the dock carries the same green edge strip + live nub as its collapsed handle, so the live-conversation signal is consistent open or closed.

**Composer** (§10) sits pinned at the bottom.

**Collapse:** a thin right-edge handle (green edge, live nub, expand chevron, vertical node name).

---

## 10. The State-Driven Composer

**One shared composer** appears in every conversation surface (the dock, and the engineer / reviewer / conflict-resolver session panes). Its behavior is **state-driven and visual** — the same component, two presentations:

| Agent state | Status line | Primary button | Stop button |
|---|---|---|---|
| **Live** (running) | "‹node› is live — message will be queued" | **Queue** | **Shown** |
| **Stopped / awaiting you** | "Agent is stopped — you're driving" | **Send** | **Hidden entirely** |

**Hard rule:** when the agent is not live, the **Stop button is removed, not disabled** — there is nothing to stop. This is consistent across every composer instance because they share one component.

**No explicit "take over" verb.** Driving a stopped agent simply sends; the action is confirmed after the fact by the "You · took over" tag on the resulting turn.

**Altitude semantics.** "Stopped" is defined per node type: for a worker it's idle/awaiting; for an orchestrator (Captain/Project/Root) it means it has *presented and awaits you* — a gate fired, a plan was proposed, a decision surfaced. Orchestrators are otherwise "live" (supervising) and the composer queues.

---

## 11. Screen — Hub (Home / root-orc)

**Identity:** the `root-orc` session. Answers "what is the state of everything?"
**Breadcrumb:** `◆ orc`. **Dock:** Root-orc conversation.

**Layout (top to bottom):**
1. **Page header** — title ("Everything") + subtitle (`root-orc · 3 projects · 7 goals live`) on the left; the single primary action **+ New project** on the right.
2. **Metrics row** — four equal cells in one seamed panel, chosen for developer experience, not vanity:
   - **Needs you** (amber) — count of items blocking the human, with a one-line breakdown ("1 question · 1 plan · 1 delivery"). Sums the six "needs-you" conditions (§26).
   - **Stalled** (red) — count of work not progressing, naming the offender. Orchestrator-owned signal (§28), not a UI heuristic.
   - **Shipped** — goals delivered/merged this week, with trend.
   - **Spend** — today's cost + pace; renders **"cost unavailable"** (muted) where telemetry isn't available (§27). Cost is neutral, never colored.
3. **Projects bento** — a content-sized card per project (two-column, single column on mobile):
   - Header: status dot + project name + **autonomy posture** (YOLO / Interactive / Idle, as a neutral label).
   - Path line (mono): `~/code/wrkbelt · claude · 3 eng`.
   - An **attention line** (amber) when the project wants you ("2 waiting on you — plan review + delivery").
   - A **live goal preview**: up to a few active goals as rows (status dot + branch + colored state) — a window into the next drill level, giving a reason to enter.
   - A status-bar footer (mono): `3 active · 2 need you · 0 stalled · $12 · 24h`.
   - Idle projects recede (dimmed); empty projects read "No active goals."

**Interactions:** click a project (or any goal row) to drill to Project (or Goal). The card earns its space with the preview; no dead space.

---

## 12. Screen — Inbox

**Identity:** a deliberate **non-session** screen. Answers "what must I act on?" A triage **queue**, not a dashboard, and explicitly not a projects view.
**Breadcrumb:** `◆ orc / inbox`.

**Model — a live, auto-clearing condition queue:**
- Conditions resolve themselves and leave; you never manually dismiss active items. Resolving in context (answering inside a Session) clears the row **live** and decrements "Needs you."
- **Read ≠ resolved:** a read-but-unanswered item still counts as "Needs you." Read state and resolution state are independent axes.
- A separate **History** view holds resolved items (durable, no manual archiving of active items).

**Layout:**
1. **Header** — "Inbox" + subtitle ("5 active · live queue (auto-clears when resolved)").
2. **Tabs** — Active (count) · History (resolved).
3. **Filters** — a row of type chips (All types, Question, Blocked, Plan, Review, Delivery) + a right-aligned "All projects ⌄" scope. `RESOLVED` is never a filter (it is log-only, §26).
4. **Rows** — dense, scannable, three zones:
   - **Lead (paired, fixed-width, vertically centered against the two-line content):** the condition **icon + KIND label together** in the status color (`◎ PLAN REVIEW`, `? QUESTION`, `⊘ BLOCKED`, `⚠ ESCALATION`, `⇧ DELIVERY`). Pairing the glyph and its label in one place is required — they must never be split to opposite ends of the row.
   - **Main:** a bold one-line decision title (truncates) + a dimmed one-line context.
   - **Right:** mono meta (`location · age`) + the action button (Review / Answer / Resolve / View; the primary action gets the green outline).
   - Rows have no hard dividers — whitespace + hover separate them. A quiet "Earlier · read but unresolved" label introduces read items; read rows are dimmed.

**Interaction:** the action jumps to the resolution surface (the bead's Session, the plan, the delivery review). Resolving there clears the row live.

---

## 13. Screen — Project (project-orc)

**Identity:** the `project-orc` session. Answers "how is this codebase doing?"
**Breadcrumb:** `◆ orc / wrkbelt`. **Dock:** Project-orc conversation.

**Layout:**
1. **Header** — project name + status; a mono subline (`~/code/wrkbelt · claude · 3 engineers`); on the right: the **autonomy posture** (YOLO), a neutral cost rollup pill (`24h $12 · 640k tok`, or "cost unavailable"), and the primary action **+ New goal**.
2. **Active & Paused Goals** panel — a bento of goal cards:
   - Header: status dot + branch (mono) + colored state (Reviewing / Blocked / Building / Paused).
   - A phase-progress underline in the state color.
   - An embedded multi-line **live activity feed** (mono, with green/amber glyphs) — a window into the goal's beads.
   - Footer (mono): `4 beads · 0 live · $5 · 2h`.
   - Blocked goals carry a red edge; paused goals recede.
3. **Goal History** panel — a dense table: Type · Goal · Result (`merged · PR#412` in green / `abandoned` muted) · Cost · When.

**Interaction:** click a goal card to drill into the Goal screen. **+ New goal** opens the creation flow (§14).

---

## 14. Flow — Creating a Goal

Triggered by **+ New goal** (Project) or **+ New project** (Hub). Presented as a focused modal over a dimmed, lightly-blurred backdrop.

**Fields, top to bottom:**
1. **Describe the goal** — the primary multi-line input (e.g. "Add rate limiting to all public API endpoints. Use Redis for the token bucket."). A blinking cursor signals the live field.
2. **Bring a plan or a direction** *(optional)* — one input that **gracefully spans the full range** of how much planning the user brings, with an **auto-detected, overridable mode** shown as a small segmented hint:
   - **Empty → Draft:** the architecture board scouts, debates, and composes the plan from scratch.
   - **A direction → Extend:** a rough approach/constraints; the board builds on it.
   - **A full plan → Review:** the user pastes a comprehensive plan; the board reviews, debates, and gives feedback rather than drafting.
   - A small affordance shows the accepted inputs ("⎘ Paste · ↥ .md") and a one-line explanation of the three behaviors.
3. **Shape the plan with me** *(toggle + natural language)* — opt into co-planning. **On** → the user joins the board's loop before any engineer dispatches; the goal lands in the Plan-phase Goal screen. **Off** → runs autonomously (the YOLO path); the board may run unsurfaced or be skipped.

**Footer:** Cancel + the primary **Create goal →**.

**Decomposition is internal.** Approving a plan hands off to Orc's internal bead decomposition — the user never edits a bead graph. The creation flow never asks the user to define beads.

---

## 15. Screen — Goal (Captain) · The Lifecycle Hinge

**Identity:** the `goal-orc` ("Captain") session — the most important screen. Its body is always **roster + work**, and *what inhabits it changes by lifecycle phase*. This unification is deliberate: the Plan-phase board and the Build-phase beads are the same structural skeleton.
**Breadcrumb:** `◆ orc / wrkbelt / rate-limiting`. **Dock:** Captain conversation.

**Header.** The branch (mono, e.g. `feat/rate-limiting`) as the title; a subline ("Captain · 4 workers · 1 awaiting you" or "Captain · Planning · board of 5"); a right-aligned neutral **goal-level cost pill** (`goal $4.10 · 1.9M tok`).

**Lifecycle rail.** A horizontal 8-phase rail directly under the header:
`Investigate · Plan · Decompose · Dispatch · Setup · Build · Review · Deliver`.
- **Done** phases: small green-ringed node with a check.
- **Current** phase: a node bearing a small **spinning indicator** (not a solid dot), green, with a soft halo.
- **Future** phases: empty ringed nodes.
- **Labels sit centered *below* their node**, not beside it, so varying label lengths never eat the connector spacing.
- Connectors are flexible and even; done-connectors are green. The rail always fits its width and never abbreviates or clips labels.

**Body — inhabited per phase:**
| Phase | Roster (who) | Work (what fills the body) |
|---|---|---|
| Investigate | scouts | findings streams |
| Plan / Decompose | architecture board | the rendered plan document + decisions (§16) |
| Dispatch / Setup / Build / Review | engineers · reviewers · conflict-resolver | bead bento ⇄ dependency graph (§17) |
| Deliver | — | delivery summary / handoff state |

---

## 16. Sub-Surface — Co-Planning & the Architecture Board

The Plan-phase face of the Goal screen. Planning is **a multi-agent architecture board** the user can shape, not a lone planner. Co-planning is a **loop**.

**Architecture Board panel.** A roster of specialist agents (Lead Architect · Principal Eng ×2 · Security · Data, each with a short discipline tag) plus a subtle **"+ Add or describe a role"** affordance. The panel header notes "Deliberated to consensus · Presented" — the board debates among itself and presents a result; the user does not babysit a live debate. The roster is **user-manageable**: remove roles, add redundancy, or describe a new role in plain language for the board orchestrator to flesh out.

**Proposed Plan panel.** The plan is a **companion pair**:
- **plan.md** — a long-form markdown document, **rendered in full**: overview, approach, architecture, work-breakdown note, risks. This is the artifact the user reads and can edit directly.
- **plan.json** — the structured companion (decision points, metadata, round/version) that drives the Decisions view and the internal bead decomposition.
- A **plan.md / plan.json** file toggle and a **Document / Decisions** view toggle sit in the panel header.
- A right-hand **contents + decisions rail** lists the document sections and the open **decision points** (amber). **For V1, decision points live in this rail/Decisions view as a flat list — not as inline-anchored callouts woven into the prose** (the anchoring is brittle backend work whose value is already delivered by the rail; an inline `⚑` anchor is a deliberate fast-follow).

**The co-planning loop:**
1. The board presents a synthesized plan + flagged decision points.
2. The user pushes back — by conversation (low-friction, in the Captain dock) or by **editing the plan document directly** (high-control).
3. Pushback re-spins the **same board** with the feedback for further deliberation.
4. Repeat until satisfied → **Approve plan →**.
5. Approval hands off to internal decomposition → Dispatch.

**Plan actions:** **Approve plan →** (primary) and **Send feedback (re-spin board)**, with a note that approval triggers internal bead decomposition.

**Tool-agnostic.** The plan representation is Orc's own. Planning *tools* (OpenSpec, Kiro, design docs, plain markdown) are optional natural-language-hook integrations and are never assumed or coupled to the UI.

**Re-entry.** The same surface is re-entered when a plan-review gate fires or a mid-build re-plan occurs — the user never learns a second planning UI.

---

## 17. Sub-Surface — Build & Review (Bead Bento + Dependency Graph)

The Build/Review face of the Goal screen, with a **Bento ⇄ Graph** segmented toggle in the header.

### 17.1 Bead Bento (default)
A bento of **bead mini-terminal cards**, each:
- Header: status dot + bead id (mono) + bead name + a mono STATUS word (WORKING / REVIEWING · R2 / QUESTION / RESOLVING).
- Body: a **real multi-line terminal block** (true editor black) showing 3–6 lines of actual scrollback with semantic glyphs (`$` command, `›` in-progress green, `✓` success green, `!`/`⚠` attention amber, `✕` failure red, dimmed context) and a blinking cursor on the active line. A subtle fade caps the top edge. The terminal fills the card — no dead space.
- Footer (mono): worktree · age · per-bead cost.
- Question/blocked beads carry a warm amber-tinted terminal background + amber edge.
- The **conflict-resolver** appears as its own role-tagged card (tag: "Conflict-resolver") when an approved bead can't cleanly merge.

### 17.2 Dependency Graph
The bead DAG, rendered **symmetrically**:
- Layered left-to-right by depth; nodes within a layer mirrored around a horizontal centerline.
- Smooth bezier "depends-on" edges, fanning evenly; edges in a neutral seam color.
- Node borders carry status color; each node shows id (mono) + name + state.
- A legend maps the status colors.
- The graph stays balanced as fan-out grows (multiple upstream/downstream beads simply add mirrored rows). On mobile it rotates to top-to-bottom with the same symmetry.

---

## 18. Screen — Session (Engineer / Reviewer / Conflict-Resolver)

**Identity:** the leaf — working directly with one agent. The page *is* the live stream. Drilled into from a bead card, graph node, or Inbox jump.
**Breadcrumb:** `◆ orc / wrkbelt / rate-limiting / bd-c3d4`.

**Header (leaf):**
- Leads with the **bead identity** — `bd-c3d4 · rate-limit-tests` (the page's subject), *not* the role (the role is conveyed by the pane nub-labels below, so repeating it here would be redundant).
- A **leaf-state chip** when relevant (e.g. amber dot + "Awaiting your answer").
- A **dependency-aware bead picker** ("beads ▾") — a dropdown grouping related beads by DAG relationship: **Depends on** (upstream), **Current**, **Blocks · N downstream**. Each group lists however many beads exist (it scales to any fan-out where prev/next arrows could not); each row shows id + name + state and is click-to-jump. The picker opens on demand and never sits open obscuring the panes.
- A view control: **Engineer | Reviewer | Split** (plus the conflict-resolver where present), and a neutral **live cost** readout (cost only — never the agent state).

**Panes:**
- **Spine (engineer / primary):** a pane header in the unified grammar — a **status nub (green) + bold role name "Engineer"** on the left, faint context (worktree path) on the right. Body: the rendered stream (mono, with `$ › ✓ ! ⚠` glyphs). Your injected turns appear as **left-accent terminal entries tagged "You · took over"** — not bubbles. The state-driven composer pins the bottom (Stop hidden when the agent is stopped).
- **Companion (reviewer):** recessed in focus, **fully interactable**. Header: blue nub + "Reviewer" + round meta ("Round 1"). A verdict line (e.g. amber "Changes requested · 1"), the review stream, collapsible prior rounds (only the current round is interactable), and its own standardized composer.
- **Conflict-resolver:** the same leaf surface; its stream shows the integration context it gathered and the resolution in progress; fully interactable.

**Header grammar is unified** across the dock and both panes: status nub + bold node/role name, faint meta on the right.

---

## 19. Command Palette (⌘K)

A Raycast-style overlay — the keyboard spine of navigation. Opened from the top-bar **Command** button or ⌘K. Rendered over a dimmed, blurred scrim with a deep shadow.

**Structure:** a prompt input at top (with `›` glyph + blinking cursor), grouped results, a key-hint footer (`↑↓ navigate · ↵ jump · ⌘↵ chat`). Each result shows a status dot + label + a mono path/context.

**Groups:**
- **Jump to** — any project / goal / bead by name or id (cross-hierarchy; rewrites the breadcrumb, §8).
- **Chat with** — target any node's conversation (opens the dock in reach mode if it isn't the current orchestrator).
- **Act** — context actions (Answer top inbox item, Stop bd-X, New goal, …).
- **Go to** — screens (Hub, Inbox, Settings).

A right-click / context menu preserves role-aware actions without overloading ⌘K.

---

## 20. Settings — Agent CLI

Settings consolidates to **four pages that each earn their place**: Agent CLI, Lifecycle, Usage & cost, Appearance. A shared left sub-nav lists them. **Every Workspace page carries a scope selector** ("Configuring: Root defaults ▾ / ‹project›"); config resolves **project → local → root**.

**Agent CLI** owns *which harness runs your agents, and how.*
- **Default harness** — a **segmented selector** across the known harnesses (claude · opencode · codex · gemini). It is a pick-from-set control, never a free-text field.
- **Per-project override** — one row per project: an inherit/override control showing either "inherit root" or an explicit harness with a dropdown. Root + project levels only.
- **Autonomy & permissions** — the master **YOLO** toggle lives here (not Lifecycle), because it maps directly to each harness's auto-accept flag *and* skips Orc's gates. A reference list shows the per-harness flags (claude `--dangerously-skip-permissions`, codex `--dangerously-bypass-approvals-and-sandbox`, gemini `--yolo`, opencode file-based). The hard safety net still escalates regardless (§25).

---

## 21. Settings — Lifecycle

The per-project lifecycle config, organized by phase. Each phase's **natural-language hook** is an editable field (a slash command, plain prose, or both; empty = sensible default), tagged "natural language." Only the genuinely-binary **approval gates** are ask/auto radios.

**By phase:**
- **Plan** — Planning tool (NL); Involve me (NL condition); **Architecture board** roster management (folded in here — no separate page).
- **Decompose** — Bead creation (NL).
- **Dispatch** — Assignment brief (NL); **Approve dispatch** (ask / auto).
- **Setup · Build** — Worktree setup (NL).
- **Review** — Dev review (NL); Goal review (NL, empty = skip); **Approve merge** (ask / auto).
- **Deliver** — Delivery pipeline (NL); Involve me (NL condition).

**Health** (orchestrator-owned, §28) lives at the bottom: Mark stalled after (e.g. 15m) · Auto-restart after (e.g. 30m) · Max workers (e.g. 3).

A scope selector ("Configuring: ‹project›") and a pointer that the YOLO posture is set in Agent CLI sit at the top.

---

## 22. Settings — Usage & Cost

The **spend-governance home** — the one place that owns budgets, which raw per-project cost (already on the project views) does not. A `$ dollars / tokens` unit toggle governs the whole app.

- **Summary** — Today / 7 days / 30 days stat cards (cost + tokens + pace).
- **Budgets & alerts** — an editable **workspace monthly cap** (money input; agents pause & escalate at 100%) and an **alert threshold slider** (% of cap → Inbox notice). These are real controls, not static readouts.
- **Per-project caps · spend this month** — one row per project pairing a **spend-vs-cap meter** (green; amber as it nears/exceeds cap) with an inline editable cap field. Non-telemetry harnesses show "no telemetry · ‹harness›" instead of a meter.
- A footer states the active unit and which harnesses are metered.

Cost is sourced from agent-CLI telemetry, **Claude Code first**; other harnesses render "cost unavailable / no telemetry" honestly, never $0.

---

## 23. Settings — Appearance

How Orc looks and what it calls things.
- **Theme** — Dark (active) / Light (soon).
- **Labels** — a **Naming style** control (Standard / Fantastical) with an **info trigger** ("i") opening a **help popover** that explains Fantastical concisely and shows a Standard→Fantastical mapping table (Hub→The Hall, Project→Territory, Goal · Captain→Campaign · Warchief, Workers→Warband). Fantastical renames **chrome words only** — statuses, paths, ids, project names and data never change. (The long inline explanation was deliberately replaced by this on-demand popover.)

Interface-density and other thin toggles were intentionally removed — the design is committed to a single compact density.

---

## 24. Cross-Cutting — The Goal Lifecycle

The canonical 8-phase sequence (configurable, but the default rail): **Investigate → Plan → Decompose → Dispatch → Setup → Build → Review → Deliver**. Rendered as the lifecycle rail (§15). The Goal body is `roster + work` inhabited per phase. Branch topology: a goal branch off main; each bead branches off the goal branch; approved beads fast-forward-merge back; divergence rebases; a true conflict spawns the conflict-resolver agent.

---

## 25. Cross-Cutting — The Autonomy Model

Most users run **YOLO** (hands-off); interactive approval is **first-class**. **Autonomy is per-project**; **planning involvement is chosen per-goal at creation.**

- **Posture** — every project carries a visible posture (YOLO / Interactive). A YOLO project is primarily a monitoring surface; an Interactive one is an approval surface. Hub and Project read posture, not just activity.
- **Gates** — two binary approval gates (Approve dispatch, Approve merge: ask/auto) plus natural-language involvement conditions (involve me in plan / delivery). The YOLO master posture (Agent CLI) maps to the harness auto-accept flag and skips the gates.
- **Hard safety net** (always escalates, even in YOLO; cannot be disabled): a blocked worker that can't self-resolve, max review rounds exhausted, a merge conflict the conflict-resolver can't settle, out-of-scope discovery, any question/escalation.

---

## 26. Cross-Cutting — Conditions & Notifications

Backend-emitted, **auto-resolving** conditions route up the hierarchy and drive the Inbox. **Nine types:**

| Condition | Emitter | Needs you? | Auto-resolves when |
|---|---|---|---|
| PLAN_REVIEW | goal-orc | yes | you review and it proceeds |
| QUESTION | goal-orc (engineer) | yes | you answer |
| BLOCKED | engineer | yes | the block clears |
| GOAL_REVIEW | goal-orc | yes | you review and it proceeds |
| DELIVERY | goal-orc | yes | you approve delivery |
| ESCALATION | goal-orc | yes | you intervene (max rounds / unresolvable conflict / out-of-scope) |
| PLAN_INVALIDATED | goal-orc | usually auto | planner/board re-engages |
| CAPACITY | goal-orc | FYI | workers free up or you raise the cap |
| GOAL_COMPLETE | goal-orc | informational/ack | you acknowledge |

- **"Needs you"** = the six "yes" rows. GOAL_COMPLETE never inflates it; PLAN_INVALIDATED / CAPACITY are FYI.
- **RESOLVED is not a type** — it is the log entry appended when any condition clears; never an Inbox row or a filter.
- A merge conflict **spawns the conflict-resolver** (visible on the Goal screen); it emits ESCALATION only if that agent can't settle it.

---

## 27. Cross-Cutting — Cost & Token Economics

Cost is **real**, metered from the agent CLI's telemetry — **Claude Code first** (it natively emits per-request cost + token metrics, attributable to agent/session). Orc ingests this locally and rolls it up the subtree: session/bead → goal → project → workspace.

**Presentation rules:**
- Always **neutral mono** (tertiary) — never green/red. Cost is information, not status.
- Rolled up wherever shown (goal card footer, project header, Hub Spend metric, Usage page).
- **Honest availability states:** non-Claude harness or telemetry off → "cost unavailable" / "no telemetry," never $0. Estimated figures are flagged as estimates. The live cost ticks at an honest cadence (~10s), never faked per-token.
- Unit toggle ($ ⇄ tokens) is global (Usage & cost).
- Budgets are governance: over-cap turns the **budget meter** amber and pauses+escalates agents — the only place cost touches a status color, and never on inline figures.

---

## 28. Cross-Cutting — Health (Stalled / Restart / Dead / Capacity)

**Stalled is orchestrator-owned**, not a UI heuristic. The parent orchestrator runs a check-in with two configurable timeouts:
1. **Stall timeout** → mark the worker Stalled and raise the signal (red at the Hub metric, the project/sidebar stat, and the worker card).
2. **Restart timeout** → auto-respawn the agent process in its existing worktree; the respawn is surfaced quietly in the stream so recovery is never invisible.

- **Dead** = a failed/unrecoverable process (e.g. respawn failed) → reported and escalated; never auto-torn-down (the worktree may hold uncommitted work). Distinct from Stalled (which is "maybe recoverable").
- **Capacity** = worker-limit reached during dispatch — an FYI throttle, with the option to raise max-workers. Distinct from Stalled/Blocked.
- Timeouts and max-workers live in Settings → Lifecycle, per project.

---

## 29. Responsive Behavior & Mobile

Orc ships **two first-class form factors from one design system**: a desktop workstation (the default, dense, multi-pane) and a **mobile companion**. They share the exact same token system, status semantics, copy conventions, and component vocabulary — mobile is a re-composition of the same parts for a phone, not a separate product. The mobile design is fully built out (every desktop screen has a 1:1 mobile counterpart, §29.13).

### 29.1 Mobile design thesis
**Mobile Orc is a command-and-triage companion, not a workstation.** Engineers will not co-author plans, scrub dependency graphs, or do deep multi-pane work on a phone. They will **monitor fleet health, triage the Inbox, approve/answer/unblock on the go, and steer a stuck agent with a quick message.** Every mobile decision flows from this: the Inbox is the centerpiece, approvals get sticky thumb-reachable actions, deep-edit surfaces become read-optimized, and the conversation is always one tap away.

What this explicitly means:
- **Optimize for:** glanceable status, the Inbox/approval loop, answering questions, unblocking, quick steering messages, and creating a goal.
- **Read-optimize (don't full-edit) on mobile:** the plan document, the dependency graph, multi-pane review. You can *act* on them (approve a plan, jump a bead, reply to a reviewer) but heavy authoring stays a desktop strength.
- **Never cram desktop chrome onto a phone:** no persistent sidebar, no side-by-side panes, no hover-only affordances.

### 29.2 Platform, frame & safe areas
- **Target:** modern iPhone-class viewport (reference build 402×874), dark theme only at launch (mirrors desktop; light is the same future deliverable).
- **Safe areas are respected:** content clears the status bar / dynamic island at the top (~58px) and the home indicator at the bottom (~26–34px of padding on bottom bars, tab bars, composers, and sticky actions).
- **The same dark token ramp, type scale, status family, and reserved green** as desktop. Machine truth stays JetBrains Mono; chrome stays Inter.

### 29.3 Navigation model
Two-tier, thumb-first:
- **Bottom tab bar** is the top-level navigation, replacing the desktop sidebar. **Four destinations: Hub · Inbox · Search · Settings.** The Inbox tab carries a soft amber-tint count badge. The active tab uses primary text + filled icon; others are tertiary.
- **Drill-in navigation** replaces the desktop sidebar tree: Hub → Project → Goal → Session, each level a pushed screen with a **back chevron** in the top bar. The breadcrumb concept collapses into back-nav + the screen's own title.
- **Search (the ⌘K palette)** is a full tab — the cross-hierarchy jump/chat/act spine, since there is no keyboard shortcut on touch.
- **Two screen archetypes:**
  - **Tab destinations** (Hub, Inbox, Search, Settings) — keep the bottom tab bar.
  - **Pushed work surfaces** (Project, Goal, Session, New goal, Settings detail pages) — full-screen with a back chevron and **no tab bar**; they carry their own bottom region (conversation bar, composer, or sticky actions).

### 29.4 The mobile shell
- **Top app bar (~58px top padding):** an optional back chevron, a title (screen name, or a mono branch/bead id on work screens) with an optional mono subline, and 0–2 right-side affordances (a live "● N live" indicator on Hub, a search icon, a cost pill, or a segmented control). Titles truncate with ellipsis rather than wrap; sublines truncate too.
- **Scroll region:** the screen body, single-column.
- **Bottom region (one of):** the tab bar (destinations), a conversation bar (Goal), a composer (Session / sheet), or sticky actions (Plan, New goal). All bottom regions pad for the home indicator.

### 29.5 The conversation on mobile (dock → bar + sheet)
The desktop right-edge dock has no room on a phone, so it becomes a **two-state element**:
- **Collapsed — the conversation bar:** a slim bottom bar on Goal screens carrying the green attention edge, a haloed live nub, the node name ("Captain"), a one-line status/preview, and an up-chevron. It is the persistent, glanceable presence of the orchestrator.
- **Expanded — the pull-up sheet:** tapping the bar raises a bottom sheet (~78% height) over a dimmed backdrop, with a grabber handle, the unified header (live nub + bold node name + close), the interleaved transcript (your turns as left-accent "You · took over" entries, never bubbles), and the state-driven composer pinned at the bottom.
- **Same two modes as desktop:** native (current orchestrator) and reach ("talking to: ‹node›" + return). Never two conversations at once.

### 29.6 The composer on mobile
The same **state-driven composer** as desktop: full-width input + a single primary button. **Stop is hidden (not disabled) when the agent is stopped** — Send drives; when live, the button reads Queue and Stop appears. Status line above states "Agent is stopped — you're driving" or "‹node› is live — message will be queued."

### 29.7 Screen — Hub (mobile)
The `root-orc` overview. Top bar: `◆ orc` + a live "● N live" indicator. Body: a **2×2 metrics grid** (Needs you / Stalled / Shipped / Spend, same semantics and colors as desktop, compacted), then a **Projects** section (with +) of stacked project cards — each with status dot + name + posture, mono path, an amber attention line, a live goal preview (status dot + branch + colored state), and a status-bar footer. Idle projects recede. Bottom tab bar (Hub active).

### 29.8 Screen — Inbox (the mobile centerpiece)
The most important mobile screen. Top bar: "Inbox" + an Active/History segmented control. Body: full-width condition rows, each stacked for the thumb — a **lead line pairing the condition icon + KIND label** in the status color + age; a bold decision title; a dimmed context line; and a **foot row** with the mono location and a prominent **action button** (Review / Answer / Resolve / View; primary action green-outlined). A quiet "Earlier · read but unresolved" divider separates dimmed read rows. The live auto-clearing queue, read≠resolved, and resolve-in-context rules are identical to desktop (§12, §26). Bottom tab bar (Inbox active, badge).

### 29.9 Screen — Project (mobile)
Pushed from Hub. Top bar: back + project name + a mono subline (harness · engineers · posture) + a search affordance. Body: an **Active & Paused Goals** section of stacked goal cards — status dot + branch + colored state, a phase-progress underline, an embedded mono live-activity feed, and a footer (beads · live · cost · age). Blocked goals carry a red edge; paused recede. No tab bar (pushed).

### 29.10 Screen — Goal (mobile): Build · Graph · Plan
The hinge, pushed full-screen. Top bar: back + mono branch + a "Captain · N workers · 1 awaiting you" subline + a neutral cost pill.
- **Lifecycle rail:** the 8 phases as a **horizontally-scrolling** rail (labels below nodes, spinner on the current phase, green checks on done) that never clips labels.
- **Build — Bead bento:** a Bento ⇄ Graph segmented toggle, then **single-column stacked bead mini-terminal cards** (real multi-line terminal blocks, semantic glyphs, blinking cursor, per-bead footer; warm-tinted for question/blocked; the conflict-resolver as its own tagged card).
- **Graph — vertical DAG:** the dependency graph **rotated top-to-bottom**, layered by depth and **mirrored around a vertical centerline**, with bezier edges and status-bordered nodes. Same symmetry rule as desktop, rotated.
- **Plan — co-planning (a key mobile approval moment):** **decisions are surfaced first** (an amber decision callout at the top — the thing a human is most likely on a phone to decide), then the **rendered plan.md document** (read-optimized: overview, approach, risks), with **sticky bottom actions: Send feedback · Approve plan →**. Bead decomposition stays internal; the loop (feedback re-spins the board) is identical to desktop.
- **Conversation:** the bottom conversation bar / pull-up sheet (§29.5).

### 29.11 Screen — Session (mobile)
The leaf, pushed. Top bar: back + **bead identity** (mono `bd-c3d4 · rate-limit-tests`) + a leaf-state subline ("● Awaiting your answer"). Because a phone is too narrow for a true split, the **Engineer | Reviewer view is a segmented swap, not a side-by-side split** (the conflict-resolver joins the segment where present). Body: the full-height stream (mono, semantic glyphs, your "You · took over" left-accent entries). Bottom: the state-driven composer (Stop hidden when stopped). The dependency-aware **bead picker** is reachable here too (grouped Depends on / Current / Blocks).

### 29.12 Screen — Command palette, New goal, Settings (mobile)
- **Command palette (Search tab):** a full-screen search field (with the system keyboard) + grouped results (Jump to / Chat with / Act / Go to), each a status-dotted row with a mono path. The cross-hierarchy jump/reach/act spine.
- **New goal:** a full-screen pushed flow — Describe the goal (multi-line), Bring a plan or a direction (with the auto-detected Draft / Extend / Review mode), Shape the plan with me (toggle + note), and a sticky **Create goal →**.
- **Settings:** a **list screen** (a mobile-only nav hub, since there's no desktop sub-nav rail) of four iconified rows + a scope selector, drilling into four pushed detail pages that mirror desktop 1:1:
  - **Agent CLI** — scope selector, harness **segmented** selector, per-project inherit/override rows, the YOLO toggle + per-harness auto-accept flags.
  - **Lifecycle** — scope selector, per-phase **natural-language hooks**, the binary dispatch/merge **ask/auto** gates, and the orchestrator-owned health timeouts.
  - **Usage & cost** — `$ / tok` unit toggle, a summary stat row (Today / 7d / 30d), an editable workspace **cap (money input)** + **alert-threshold slider**, and **per-project spend-vs-cap meters** (green/amber) with inline cap fields and honest "no telemetry" rows.
  - **Appearance** — Theme radios, the Naming style (Standard / Fantastical) control with an **info note + Standard→Fantastical mapping table**.

### 29.13 Desktop ↔ mobile parity matrix
Every desktop surface has a mobile counterpart:

| Desktop | Mobile |
|---|---|
| Home | Hub |
| Inbox | Inbox |
| Project | Project |
| New goal | New goal |
| Goal · Plan | Goal · Plan (decisions-first, sticky approve) |
| Goal · Build (bento) | Goal · Build (stacked terminals) |
| Goal · Build (graph) | Goal · Graph (vertical DAG) |
| Session (split) | Session (Engineer/Reviewer **swap**) |
| Command palette | Command palette (Search tab) |
| Conversation dock + collapsed states | Conversation bar ⇄ pull-up sheet |
| Settings · Agent CLI / Lifecycle / Usage & cost / Appearance | same four, as pushed detail pages |
| — | Settings list (mobile-only nav hub) |
| Sidebar-collapse state | **N/A** — no persistent sidebar on mobile (bottom tab bar instead) |

The only desktop concept without a literal mobile twin is the **sidebar-collapse** state, which is structurally inapplicable (mobile has no persistent sidebar); the **dock-collapse** state is fully represented by the conversation bar ⇄ sheet.

### 29.14 Touch, gesture & affordance rules
- **Hit targets** respect a comfortable touch minimum (≈44px) — action buttons, tab items, list rows, toggles.
- **No hover-dependent affordances.** Anything that was hover-revealed on desktop (e.g. the bead picker) becomes tap-to-open on mobile and never sits open obscuring content.
- **Primary actions live at the bottom**, within thumb reach (sticky action bars, the composer, tab bar).
- **Sheets** use a grabber + dimmed scrim and are dismissible; lists and streams are vertically scrollable with momentum; the lifecycle rail scrolls horizontally.
- **Motion** stays purposeful and identical in spirit to desktop (the live pulse, the active-phase spinner, the cursor blink); no decorative motion.

### 29.15 Mobile component additions
Mobile reuses the desktop component vocabulary and adds these compositions: the **bottom tab bar**, the **top app bar** (back + title + affordances), the **conversation bar**, the **pull-up conversation sheet** (grabber + dimmed scrim), the **mobile bead/goal/project cards** (single-column), the **horizontal lifecycle rail**, the **vertical DAG**, the **Settings list hub**, and the touch-sized form controls (segmented selectors, money input, threshold slider, spend-vs-cap meter, toggles, radios).

---

## 30. Component Inventory

Reusable components established by this design:
- **Shell** — sidebar (collapsible, project→active-goal tree), top bar (breadcrumb + live + ⌘K), conversation dock (collapsible, two modes), main region.
- **State-driven composer** — one component, live/stopped presentations, Stop hidden when not live.
- **Metric cell** — label + number + sub; status-colored where semantic.
- **Project card / Goal card / Bead mini-terminal card** — the bento family at each altitude.
- **Terminal stream block** — multi-line editor-black scrollback with semantic glyphs, top fade, blinking cursor; warm variant for attention.
- **Lifecycle rail** — 8 nodes, labels below, spinner on current, flexible connectors.
- **Dependency graph** — symmetric DAG, status-bordered nodes, bezier edges, legend.
- **Inbox row** — paired icon+KIND lead (vertically centered), title+context, meta+action.
- **Dependency-aware bead picker** — DAG-grouped dropdown (Depends on / Current / Blocks).
- **Architecture board roster** — member chips + add/describe-role affordance.
- **Rendered plan document** — markdown render + plan.md/plan.json + Document/Decisions + contents/decisions rail.
- **Settings primitives** — sub-nav, scope selector, NL hook field, ask/auto gate radios, harness segmented selector, inherit/override row, money input, threshold slider, spend-vs-cap meter, label-map popover.
- **Command palette** — grouped results, status-dotted, key-hint footer.
- **Status atoms** — dot + colored text label; tinted chip; live nub (with halo + pulse).

---

## 31. Decision Log

- **Screen = orchestrator's session;** Inbox + Settings are the two deliberate exceptions.
- **Conversation = rendered stream;** no "chat vs terminal." Your turns are terminal entries, not bubbles.
- **One dock, two modes, never two conversations;** live edge + nub consistent open/closed; nub trails the name for gutter alignment.
- **Navigation = sidebar + breadcrumb + drill + ⌘K, all first-class;** jump rewrites the breadcrumb; drill uses it as a back-stack.
- **Sidebar shows only the current project expanded, only active goals;** state as colored text, no leading dots; quiet raised selection (no green accent bar — green stays reserved).
- **Top-bar nav, no icon rail;** breadcrumb is borderless text; ⌘K is a button.
- **roster + work unifies the Goal screen** across the lifecycle.
- **Composer is state-driven;** Stop is removed (not disabled) when the agent isn't live; no "take over" verb.
- **Autonomy per-project, YOLO common, interactive first-class;** YOLO posture lives in Agent CLI (maps to harness auto-accept); non-disableable safety net.
- **Planning is a user-shapable architecture board** that deliberates to consensus then presents; co-planning is a loop; **bead decomposition stays internal;** plan is a plan.md + plan.json companion pair, rendered in full; **decision points are a rail/Decisions list in V1, not inline-anchored callouts.**
- **One creation input spans Draft / Extend / Review** (auto-detected), so pasting a full plan for review is first-class.
- **Conflict resolution is a supervised agent,** not a human git handoff; ESCALATION is the fallback.
- **Stalled is orchestrator-owned** with stall + restart timeouts; distinct from Blocked, Dead, Capacity.
- **Nine auto-resolving conditions;** RESOLVED is log-only; GOAL_COMPLETE is informational; Inbox is a live queue + durable history, no manual dismissal of active items; read ≠ resolved.
- **Cost is real (Claude Code telemetry first), neutral mono, honest availability;** budgets are governance (amber meter only); Usage & cost owns budgets, project views own raw cost.
- **Settings = four pages** (Agent CLI, Lifecycle, Usage & cost, Appearance), each per-project-scoped; board management folds into Lifecycle/Plan; General, Planning board, Profile, and density toggles were cut as not earning their place.
- **Visual language:** deep neutral-cool dark theme; compressed small type, hierarchy by weight+color; reserved Orc green; harmonized soft amber/red/blue status family; Lucide icons; no emoji; panels-with-seams; anti-slop rules enforced.
- **Title Case for labels; lowercase mono for machine truth;** self-explanatory status copy ("Awaiting your answer").
- **Inbox rows pair icon+KIND** in one vertically-centered lead unit.
- **Mobile is a command-and-triage companion, not a workstation:** bottom-tab navigation (Hub · Inbox · Search · Settings), the conversation dock becomes a bar ⇄ pull-up sheet, deep-edit surfaces (plan, DAG, split review) go read-optimized while staying actionable, Session swaps Engineer/Reviewer instead of splitting, and co-planning surfaces decisions-first with sticky approve. Mobile is 1:1 with desktop (§29.13) from one shared design system.

---

## 32. Open Items & Deferred

- **Light theme** — required, not yet designed (token system is invertible); applies to both desktop and mobile.
- **The exact Fantastical label set** — preview established; full string map to be finalized.
- **Budget-alert microcopy** and the Deliver-phase body detail — to be specified.
- **Inline decision-point anchors** in the plan document — deliberate fast-follow after the V1 rail/Decisions list.
- **Onboarding / first-run** (point at a repo, select + auth the harness, empty states) — model acknowledged; screens to be designed (desktop + mobile).
- **Tablet / medium breakpoint** — between the phone companion and the desktop workstation; not yet specified.
