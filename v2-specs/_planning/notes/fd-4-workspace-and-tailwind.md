# FD-4 — Design Workspace Analysis & Tailwind v4 Porting Strategy

Source: `v2-specs/_design-workspace-orc-ui-v2/project/`
Scope: extract (a) component architecture and (b) a concrete CSS→Tailwind v4 + cva porting plan for the greenfield desktop+mobile UI.

The workspace is a **static design mockup**, not production code: React 18 UMD + Babel-standalone in two HTML files, plus a Figma-style design-canvas wrapper. It carries TWO design languages stacked by CSS load order:

1. `wireframe.css` — low-fi grayscale "paper" wireframe language (Phase 2).
2. `hifi.css` — dark "Linear/Raycast/Cursor-grade" skin (Phase 3), loaded AFTER wireframe.css and **overriding the same `:root` token names**. This is the production target.
3. `mobile.css` — mobile hi-fi layer, loaded after both, inherits the dark token system.

CRITICAL: hifi.css redefines the same CSS variable names (`--paper`, `--ink`, `--green`, etc.) that wireframe.css defines. The dark hi-fi values are the real product palette. Wireframe values are the light-theme seed (see §2c).

---

## 1. COMPONENT INVENTORY & COMPOSITION HIERARCHY

### 1a. Files and what they define

| File | Role | Exports (to `window`) |
|------|------|-----------------------|
| `design-canvas.jsx` | Figma-ish pan/zoom canvas host (mockup tooling — NOT product) | `DesignCanvas, DCSection, DCArtboard, DCPostIt` |
| `ios-frame.jsx` | iOS 26 device bezel + status bar + nav + list + keyboard (mockup chrome) | `IOSDevice, IOSStatusBar, IOSNavBar, IOSGlassPill, IOSList, IOSListRow, IOSKeyboard` |
| `shell.jsx` | **Desktop app shell** + shared primitives | `WFShell, WFSidebar, WFTopbar, WFDock, WFComposer, WFCrumbs, WFCmdk, WFRail, Prog, Rail8, ProjDot` |
| `screens-a.jsx` | Survey screens | `ScHome, ScInbox, ScProject` + `ProjCard, InRow, GoalCard, HomeBody, HomeDock` |
| `screens-b.jsx` | Create/Plan/Build/Leaf/Settings screens | `ScNewGoal, ScGoalPlan, ScGoalBuild, ScGoalGraph, ScSession, ScPalette, ScSettings, ScAgentCLI, ScUsageCost, ScAppearance` + `BeadCard, PRow, Hook, Gate2, HarnessPick, CliRow, SettingsNav, StatCard, BudRow, Radio` |
| `mobile-nav.jsx` | Mobile shared atoms + tab destinations | `Ico, MTabBar, MHub, MInbox, MProject, MSettings, MAgentCLI` |
| `mobile-goal.jsx` | Mobile work surfaces | `MRail, MGoalHead, MBead, MGoalBuild, MGoalGraph, MGoalPlan, MSession, MConversation, MPalette, MNewGoal` |
| `mobile-settings.jsx` | Mobile settings detail | `MHook, MGate, MCap, MLifecycle, MUsageCost, MAppearance` |

### 1b. Desktop composition tree (the product)

```
WFShell(active, crumbs, dock, overlay, side, collapsedSide)   ← layout frame, owns sidebar open/close state
├── WFSidebar(project, goal, dest, onClose)                   ← left nav: hub/inbox links, project tree, goal sub-tree, footer
│     └── IcoHub / IcoInbox / IcoGear / IcoChevron            ← inline SVG icon fns
├── shell-main
│   ├── WFTopbar(crumbs, collapsed, onOpen)
│   │     ├── WFCrumbs(items[])                               ← monospace breadcrumb switcher (the nav)
│   │     └── WFCmdk()                                        ← ⌘K command button
│   ├── body
│   │   ├── main → {children}                                ← the screen body (page)
│   │   └── dock = WFDock(who, reach, collapsed, children, composer)
│   │         └── WFComposer(status, btn, drive)
│   └── overlay = {scrim + modal}                             ← palette / new-goal / etc.
```

Screen-level pattern is uniform: every `Sc*` returns `<WFShell ...><div className="page">…</div></WFShell>`. The `page` contains a `phead` (title block + actions), then content blocks: `metrics` (4-col), `bento` (2-col cards), `panel` (titled container), `tbl` (history table), `set-wrap` (settings nav + body).

Repeated card/row family (all flat data-driven, props-as-config today):
- `ProjCard` (Home project tile), `GoalCard` (goal tile w/ `Prog` + `feed`), `BeadCard` (bead mini-terminal), `InRow` (inbox row), `PRow` (palette result), `StatCard`, `BudRow`, `CliRow`, `Hook`/`Gate2` (settings rows).
- Shared cross-cutting atoms expressed as **class combos, not components**: `.dot.{green|amber|red|blue|idle}`, `.lab.{color}`, `.kind`, `.term` (terminal stream block + `.l/.c/.a/.r/.d` line classes), `.feed`, `.seg` (segmented toggle), `.chip`, `.btn(.send/.queue/.prim)`, `.toggle .sw(.off)`, `.posture(.yolo)`, `.radio(.on)`, `.tagchip`.

### 1c. Mobile composition tree

```
IOSDevice(dark) (mockup bezel)
└── .mscreen
    ├── .m-top (app bar; clears dynamic island via 58px top pad)
    ├── .m-scroll → .m-pad / .m-sech sections   ← the only scroll region
    └── footer: MTabBar | .m-convbar | .m-composer | .m-actions | .m-sheet (bottom sheet)
```
Mobile mirrors desktop screens 1:1 (`MHub↔ScHome`, `MInbox↔ScInbox`, `MGoalBuild↔ScGoalBuild`, etc.) but is a **command-and-triage companion**: monitor/approve/answer/unblock/steer. It reuses the shared dark tokens and a few shared atoms (`.dot`, `.term`, `.tagchip`, glyph color classes `.c/.a/.r/.d`) but otherwise has a parallel `m-`-prefixed class set.

### 1d. Recommended React decomposition (Kent Dodds: composition over configuration, compound components, primitives)

The mockup leans heavily on **configuration props** (e.g. `GoalCard({foot:[…]})`, `WFDock({composer})`). For the product, convert the high-variance ones to **compound components**; keep genuinely-flat leaves prop-driven.

PRIMITIVES (shared, single-responsibility, strongly typed):
- `<StatusDot kind="building|reviewing|blocked|question|idle" />` — replaces `.dot.{color}`. Map semantic state → color centrally (one discriminated union `WorkerState`), never pass raw color.
- `<KindLabel kind=… />` — replaces `.lab.{color}` + `.kind`.
- `<Terminal>` / `<Terminal.Line tone="cmd|ok|warn|err|dim">` — replaces `.term` + `.l/.c/.a/.r/.d`. The `.took` (you-took-over) and `.cur` (blinking cursor) become `<Terminal.TakeOver>` / `<Terminal.Cursor>`.
- `<Segmented>` + `<Segmented.Option active>` — replaces `.seg`/`.seg b.on` (Bento/Graph, Draft/Extend/Review, Engineer/Reviewer/Split, $/tok).
- `<Toggle checked>`, `<RadioGroup>/<Radio>` (ask/auto gates), `<Chip active>`, `<Button variant="default|send|queue|primary">`, `<Posture yolo>`, `<TagChip>`.
- `<Meter value max tone>` (budget/cap bars), `<Slider>`, `<MoneyInput>`.

COMPOUND COMPONENTS (composition over the current config props):
- `<Card>` w/ `<Card.Head>`, `<Card.Body>`, `<Card.Foot>`, `<Card.Status>`. `GoalCard`, `BeadCard`, `ProjCard` become compositions of `Card.*` + primitives instead of `foot={[…]}`/`feed={…}` arrays.
- `<Shell>` compound: `<Shell.Sidebar>`, `<Shell.Topbar>` (with `<Breadcrumbs>` + `<CommandButton>`), `<Shell.Body>`, `<Shell.Dock>` (`<Dock.Stream>`, `<Dock.Composer>`), `<Shell.Overlay>`. Sidebar-open state stays in `Shell` (already does via `useState`).
- `<Page>`: `<Page.Head title sub actions>`, then free children. `<Metrics>` + `<Metric>`. `<Panel title actions>`. `<Inbox>` + `<Inbox.Row>` + `<Inbox.Divider>`.
- `<LifecycleRail current phases>` (the 8-phase `Rail8`) — keep prop-driven (`current:number`), pure render; phases enum is fixed: Investigate · Plan · Decompose · Dispatch · Setup · Build · Review · Deliver.
- Settings: `<HookRow label nl>{value}</HookRow>`, `<GateRow label value>`, `<SettingsNav active>` (list-driven, fine as config).
- `<Modal>` (`<Modal.Top>`, `<Modal.Foot>`) for palette + new-goal; `<CommandPalette>` w/ `<Palette.Group label>` + `<Palette.Result>`.

PROPS vs COMPOSITION rule of thumb: data that is *rendered verbatim and uniform* (a metric's number, a budget %, an inbox row's age) stays a prop; anything that today is passed as a JSX array (`foot`, `feed`, `lines`, `composer`, `children`) becomes a slot/compound child. Discriminated-union props (`kind`, `state`, `tone`, `variant`) drive cva variants (§4).

Mobile: same primitives, responsive via Tailwind breakpoints rather than a forked `m-` component set — see §4f. The `IOSDevice`/`DesignCanvas`/iOS keyboard code is **mockup-only tooling and must NOT be ported.**

---

## 2. COMPLETE DESIGN-TOKEN SET (actual values)

### 2a. Wireframe (light) palette — `wireframe.css :root`

| Token | Value | Role |
|-------|-------|------|
| `--paper` | `#f7f6f3` | app bg |
| `--paper2` | `#efede8` | sidebar / raised strip |
| `--white` | `#fffefb` | card/panel surface |
| `--ink` | `#2c2b28` | primary text |
| `--ink2` | `#6c6a64` | secondary text |
| `--ink3` | `#9c9a92` | tertiary/muted |
| `--ink4` | `#bbb9b0` | faint/disabled |
| `--stroke` | `#cbc8c0` | hairline border |
| `--stroke2` | `#b1aea4` | stronger border |
| `--strokek` | `#3a3936` | strong/ink border |
| `--amber` | `#bf8e2e` | warn/needs-you |
| `--red` | `#bb564b` | error/blocked |
| `--blue` | `#4d7cae` | info/review |
| `--green` | `#4e9a42` | accent/live/success |

Fonts (wireframe): `--hand:'Architects Daughter',cursive`, `--mono:'JetBrains Mono',ui-monospace,monospace`, `--sans:-apple-system,BlinkMacSystemFont,'Segoe UI',Roboto,sans-serif`.

### 2b. Hi-fi (DARK — production) palette — `hifi.css :root` (OVERRIDES the above)

| Token | Value | Role |
|-------|-------|------|
| `body` bg | `#060607` | true-black page behind app |
| `--paper` | `#0a0a0b` | app background (zinc near-black) |
| `--paper2` | `#0d0d0f` | sidebar / raised strip |
| `--white` | `#0f0f12` | panel + card surface (a hair above bg) |
| `--raise` | `#1a1a1d` | controls, kbd, inputs |
| `--stroke` | `rgba(255,255,255,.055)` | barely-there hairline |
| `--stroke2` | `rgba(255,255,255,.10)` | seam |
| `--strokek` | `rgba(255,255,255,.16)` | strongest seam |
| `--ink` | `#e8eaed` | primary text |
| `--ink2` | `#9096a0` | secondary text |
| `--ink3` | `#646a73` | tertiary |
| `--ink4` | `#42474f` | faint |
| `--green` | `#5bd06b` | accent (Orc green, reserved hard) |
| `--acc2` | `#82e592` | brighter green (terminal ok / take-over) |
| `--amber` | `#e0af68` | warn |
| `--red` | `#ec6a5e` | error |
| `--blue` | `#7aa2f7` | info |

Special hi-fi surfaces (literal hex used inline): terminal block bg `#060607`; `.term.warm` bg `#110e07`; `.btn:hover` `#232327`; `.dock.collapsed:hover` `#141417`.
Translucent accent washes (recurring, must become tokens): green `rgba(91,208,107,.14/.18/.2/.35/.4)`; amber `rgba(224,175,104,.07/.15/.16/.4)`; red `rgba(236,106,94,.5)`; blue `rgba(122,162,247,.18)`; white overlays `rgba(255,255,255,.012/.028/.05)`.

Fonts (hi-fi): `--sans:'Inter',-apple-system,…`; `--mono:'JetBrains Mono',ui-monospace,monospace`; `--hand:'Inter',sans-serif` (hand-drawn collapses to Inter italic in hi-fi).

### 2c. Light/dark relationship
Same semantic token names, two value sets. Wireframe = light seed, hifi = dark (default/only shipped — Appearance screen shows "Light · soon"). This is a clean two-theme token system: ship dark now, keep the light values as the future light theme.

### 2d. Typography scale (px, from both sheets — hi-fi compresses)
Body base: wireframe `13px`, hi-fi `.wf{font-size:11.5px; letter-spacing:-0.005em}`. Mobile `.mscreen{13px}`.
Notable sizes (hi-fi-adjusted where overridden): page title `.ptitle` 19→**13px**/600; `.psub` 11.5→10.5; metric num 20→**14px**; metric lab 10.5→9.5px (uppercase, `letter-spacing:.08em`); card-head 12.5→11.5; inbox title 13→12; mono breadcrumbs 12.5px; plandoc h1 16→14, h2 13→12. Mobile titles: `.m-ttl` 15px, `.m-metric .num` 21px, big numbers up to 21px.
Hierarchy principle (stated in hifi.css): **"hierarchy by weight+color not size"** — weights cluster at 450/500/550/600/650/700; most "bold" is 550–600, not 700.
Letter-spacing: tight on display (`-0.01em`/`-0.005em`/`-0.4` on canvas titles), wide on uppercase eyebrows/labels (`.05em`–`.08em`).

### 2e. Line-heights
`--wf` 1.4; `.term` 1.5; `.feed` 1.7; `.stream` 1.6; `.m-stream` 1.7; `.plandoc` 1.6; `.ptitle` 1.05 (wf) → 1.2 (hifi); status-bar/iOS literals 22px/41px.

### 2f. Spacing
No spacing token scale exists — all spacing is **ad-hoc px** in padding/gap/margin (common values: 2,3,4,5,6,7,8,9,10,11,12,13,14,16,18,20,22,24px; mobile pads 13/14/16; safe-area pads 58px top, 26px bottom). This is the single biggest normalization job (§4d).

### 2g. Radii (px / values)
`btn/in-act` 6; `card/panel/cmdk/seg/chip/field/input/gnode` 7→**8** (hifi `.card,.pcard,.panel{border-radius:8px}`); `metrics` 9→10; `modal` 11→12 (mobile 11); `dot/nub/pulse` 50% (full); pills/`m-tab badge` 8; toggle track 10–12; meter/slider track 3; thumb 50%; mobile cards 10–11; bottom sheet `20px 20px 0 0`; chip pill 13; iOS list 26, device 48, glass pill 9999.

### 2h. Shadows
- `.dot.green` halo: `0 0 0 2px rgba(91,208,107,.14)`.
- live nub/pulse halos: `0 0 0 3px rgba(91,208,107,.18)` (blue variant `…122,162,247,.18`).
- `.phase.now .node`: `0 0 0 4px rgba(91,208,107,.13)`.
- `.modal` (hifi): `0 32px 90px rgba(0,0,0,.7)`; wireframe modal `0 18px 50px rgba(0,0,0,.18)`.
- popover/beadpop: `0 14px 40px rgba(0,0,0,.55)` / `0 16px 44px rgba(0,0,0,.5)`.
- selection state on sidebar uses `box-shadow: inset 0 0 0 1px var(--stroke)` (ring, not border) in wireframe; hifi removes it (`box-shadow:none`) and uses bg wash instead.
- Most surfaces are **borderless / hairline-only** by design (Linear-grade restraint) — shadows are reserved for overlays + accent halos.

### 2i. Z-index
`rail.it.on::before` n/a; `.dock::before` 1; `.scrim` 5 (wf) ; `.popover` 20; `.beadpop` 30; `.m-sheet-scrim` 40 / `.m-sheet` 41; `.dc-*` menu/overlay 10/100 (canvas tooling); iOS island 50 / status 10 / home-indicator 60 (frame tooling). Product set is small: base, dock-edge(1), scrim(5), popover(20), beadpop(30), sheet(40/41), modal(within scrim).

### 2j. Transitions / easings
Explicit transitions are sparse and short: `.btn` `background .12s,border-color .12s`; `.action` `border-color .12s`; `.in-act` `background .12s,border-color .12s`; canvas tooling uses `transform .18s cubic-bezier(.2,.7,.3,1)` and `.12s/.15s` micro-transitions. **Keyframe animations:** `orcspin .9s linear infinite` (lifecycle spinner), `orcblink 1.15s step-end infinite` (terminal cursor), `orcpulse 2.4s ease-in-out infinite` (live pulse). Standard duration token ≈ **120ms**, with 150/180ms for larger moves.

---

## 3. INTERACTION / STATE PATTERNS & JS-DRIVEN BEHAVIOR

The product screens are essentially **static render demos** — almost no interactive JS lives in the screen/shell code. Interactions to design for (currently faked via CSS class toggles):

- **Shell sidebar collapse/expand**: only real React state in the product shell — `WFShell` `const [open,setOpen]=useState(!collapsedSide)`; `☰` reopens, `⟨` collapses. Dock collapse is render-prop driven (`WFDock collapsed`), not stateful here.
- **Status as data → color/label**: `.dot`/`.lab`/`.gs`/`.bp-st` color classes encode worker/goal state (green=building/live, blue=reviewing, amber=question/needs-you, red=blocked/stalled, idle=paused). This is the core state→view mapping to formalize as a `WorkerState`/`GoalState` discriminated union.
- **Segmented toggles** (`.seg b.on`): Bento↔Graph view, Draft/Extend/Review board mode, Engineer/Reviewer/Split session view, $/token unit, Active/History tabs — all need a controlled `value`/`onChange`.
- **Approval gates**: `ask|auto` radio per phase (`Gate2`/`MGate`); YOLO master toggle. Maps to config (`ask_before_*`).
- **Composer "drive" mode**: `WFComposer drive` → "you're driving, Send re-spins"; non-drive → "live, message queued, Stop". Two states of the same control.
- **Reach mode**: `WFDock reach` → "talking to: X / ← back to {who}" — temporary conversation redirection.
- **Hover/focus reveals** (hifi): `.inrow:hover`, `.sn-item:hover`, `.beadnav:hover .beadpop` (popover on hover), `.force-pop` class to pin. `.infodot:hover .popover` tooltip.
- **CSS-only animations**: lifecycle "now" node spinner, terminal cursor blink, live pulse, dock green-edge.
- **Mobile**: bottom-sheet conversation (scrim + slide-up `.m-sheet`), tab bar active state, horizontal-scroll lifecycle rail, swap (not split) Engineer/Reviewer.

JS that is REAL but **mockup-only (do not port)**: `design-canvas.jsx` pan/zoom/reorder/focus/export pipeline + `.design-canvas.state.json` sidecar + `window.omelette` bridge + `window.parent.postMessage`; `ios-frame.jsx` device/keyboard. These are the harness that displays artboards, not the app.

---

## 4. CSS → TAILWIND v4 PORTING PLAN

Project rule (must obey): styling = Tailwind v4 utilities + `@theme` tokens + `cva` variants ONLY. `styles.css` holds only `@theme` / `@keyframes` / `@layer base`. NO hand-rolled CSS class definitions, NO `[data-foo]` cascade overrides.

### 4a. `@theme` token mapping (dark = default)

Tailwind v4 auto-generates utilities from `@theme` namespaces (`--color-*`→`bg-*/text-*/border-*`, `--radius-*`→`rounded-*`, `--font-*`→`font-*`, `--shadow-*`→`shadow-*`, `--ease-*`, `--animate-*`). Define:

```css
@theme {
  /* surfaces */
  --color-paper: #0a0a0b;
  --color-paper2: #0d0d0f;
  --color-surface: #0f0f12;     /* was --white */
  --color-raise: #1a1a1d;
  --color-void: #060607;        /* body + terminal bg */
  /* seams (use as border-*/ ring-*) */
  --color-stroke: rgb(255 255 255 / 0.055);
  --color-stroke2: rgb(255 255 255 / 0.10);
  --color-stroke3: rgb(255 255 255 / 0.16);   /* was --strokek */
  /* text */
  --color-ink: #e8eaed;
  --color-ink2: #9096a0;
  --color-ink3: #646a73;
  --color-ink4: #42474f;
  /* accent + status */
  --color-green: #5bd06b;
  --color-green-bright: #82e592;   /* was --acc2 */
  --color-amber: #e0af68;
  --color-red: #ec6a5e;
  --color-blue: #7aa2f7;
  /* accent washes (so bg-green-soft etc. exist, no inline rgba) */
  --color-green-soft: rgb(91 208 107 / 0.14);
  --color-green-ring: rgb(91 208 107 / 0.18);
  --color-amber-soft: rgb(224 175 104 / 0.07);
  --color-amber-ring: rgb(224 175 104 / 0.40);
  --color-red-soft: rgb(236 106 94 / 0.10);
  --color-blue-ring: rgb(122 162 247 / 0.18);
  /* type */
  --font-sans: 'Inter', -apple-system, BlinkMacSystemFont, 'Segoe UI', sans-serif;
  --font-mono: 'JetBrains Mono', ui-monospace, monospace;
  /* radii */
  --radius-control: 6px;   --radius-card: 8px;
  --radius-lg: 10px;       --radius-modal: 12px;
  --radius-sheet: 20px;
  /* shadows / halos */
  --shadow-modal: 0 32px 90px rgb(0 0 0 / 0.7);
  --shadow-pop: 0 14px 40px rgb(0 0 0 / 0.55);
  --shadow-dot: 0 0 0 2px rgb(91 208 107 / 0.14);
  --shadow-nub: 0 0 0 3px rgb(91 208 107 / 0.18);
  /* motion */
  --ease-snap: cubic-bezier(.2,.7,.3,1);
  --animate-spin-orc: orcspin .9s linear infinite;
  --animate-blink: orcblink 1.15s step-end infinite;
  --animate-pulse-orc: orcpulse 2.4s ease-in-out infinite;
}
```

Light theme: provide the wireframe values under a `.light { ... }` (or `@media`) by re-declaring the same `--color-*` variables (Tailwind reads CSS vars at use-time, so a class/attribute scope flips the whole palette without new utilities). Default ships dark.

### 4b. Which rules become Tailwind UTILITIES (inline, no class needed)
Nearly all pure layout/spacing/typography rules. The mockup's class definitions are 1:1 utility bundles — port them onto the JSX as `className` utility strings:
- Flex/grid scaffolds (`.body`, `.main`, `.page`, `.metrics` grid-cols-4, `.bento` grid-cols-2, `.set-wrap`, `.panes`) → `flex`/`grid grid-cols-4`/`gap-*`/`min-w-0`/`overflow-hidden`.
- Text rules (`.psub`, `.ptitle`, `.in-ctx`, `.metric .lab`) → `text-[10.5px] text-ink3 font-mono uppercase tracking-[.08em]` etc. (until normalized — see 4d).
- Borders/hairlines → `border-stroke`, `border-l-2`, `divide-stroke`.
- Surfaces → `bg-surface`, `bg-paper2`, `bg-raise`.

### 4c. Which become `cva` VARIANTS (state-bearing, discriminated)
Anything driven by a state/kind/variant class today maps to a cva component-variant config (one per primitive in §1d):
- `statusDot = cva('inline-block w-2 h-2 rounded-full', { variants:{ kind:{ building:'bg-green shadow-dot', reviewing:'bg-blue', question:'bg-amber', blocked:'bg-red', idle:'bg-ink4' } } })`.
- `button = cva(base, { variants:{ variant:{ default:'…', send:'border-green/40 text-ink', queue:'border-dashed', primary:'bg-green-soft border-green/40 text-green-bright' } } })`.
- `segOption`, `chip`, `toggle` (on/off), `radio` (on), `posture` (yolo), `kindLabel` (color), `terminalLine` (tone: cmd/ok/warn/err/dim), `goalState`/`card` (alert/recede), `lifecyclePhase` (done/now/pending), `meter` (tone). Each variant key is a TS discriminated-union prop, narrowed exhaustively.

### 4d. Spacing normalization (REQUIRED cleanup)
The mockup uses raw px everywhere. Snap to Tailwind's default 4px-based scale where it lands cleanly (8→`2`, 12→`3`, 16→`4`, 20→`5`, 24→`6`), and add named `--spacing-*` only for the load-bearing odd values that recur: the safe-area pads (`--spacing-safe-top: 58px`, `--spacing-safe-bottom: 26px`) and any 1.5px hairline widths (use `border` + ring instead of `1.2/1.4px` borders — Tailwind has no sub-px border util; collapse all `1.2/1.4/1.5/1.6px` borders to `1px` hairline `border-stroke`, which matches the hi-fi "barely-there" intent anyway). Odd font sizes (10.5/11.5/12.5px) → either arbitrary values `text-[11.5px]` or a small `--text-*` token set; recommend a tokenized micro-scale (`--text-2xs:9.5px`, `--text-xs:10.5px`, `--text-sm:11.5px`, `--text-base:13px`, …) so utilities stay semantic.

### 4e. `@layer base`
Put global resets/typography only: `body{background:var(--color-void)}`, `-webkit-font-smoothing:antialiased; text-rendering:optimizeLegibility` (from hifi `*` rule), default `font-sans` + base size + `letter-spacing:-0.005em` on the app root, and the `@keyframes orcspin/orcblink/orcpulse`. Nothing component-specific.

### 4f. Mobile / responsive approach
Do NOT port the parallel `m-`-prefixed CSS as a separate stylesheet. The desktop and mobile screens are the SAME information at two widths. Build ONE component set with Tailwind responsive prefixes (`max-md:` / `md:`), e.g. metrics `grid-cols-2 md:grid-cols-4`, bento `grid-cols-1 md:grid-cols-2`, dock as right-rail on `md:` and bottom-sheet on mobile. The genuinely mobile-only chrome (tab bar, bottom sheet, safe-area pads, horizontal-scroll lifecycle rail) are conditional renders, not a forked CSS file. The Tauri app targets desktop+mobile from one codebase.

### 4g. RAW CSS THAT WON'T MAP CLEANLY — flags + handling

1. **`::before`/`::after` decorations** — `.term::before` (top fade gradient), `.dock::before`/`.dock.collapsed::before` (green left edge), `.toggle .sw::after` (knob), `.m-sheet::after` (grab handle), `.rail .it.on::before` (active marker), `.pop-arrow`. Tailwind has `before:`/`after:` variants — port them as `before:content-[''] before:absolute …` utilities on the element. The gradient (`linear-gradient(#060607,rgba(6,6,7,0))`) → `before:bg-gradient-to-b before:from-void before:to-transparent`. Workable, just verbose; acceptable per rules (still utilities, not a hand-rolled class).
2. **`writing-mode: vertical-rl`** (`.dh-label` collapsed dock label) — no core Tailwind util. Use arbitrary property `[writing-mode:vertical-rl]` (allowed — it's a utility, not a class def) or rotate.
3. **`backdrop-filter: blur()`** (`.scrim` blur(2px); iOS glass) — `backdrop-blur-[2px]`. Fine. (iOS glass is mockup-only.)
4. **CSS grid hairline tables** (`.metrics` w/ `border-right` per cell, `.labelmap`/`.lm-row` 2-col with per-cell borders, history `.tbl`) — port with `divide-x divide-stroke` / `divide-y` utilities; per-cell `border-r` where divide doesn't fit. Workable.
5. **SVG graph edges** (`.gedge` stroke, dependency-graph `<path>`s with hardcoded bezier coords) — these are data-positioned SVG; keep as a real `<DependencyGraph>` component computing paths, style stroke via `stroke-ink4`/arbitrary. Coordinates must be computed, not hardcoded as in the mockup.
6. **`container-type`/`@container` + CSS `zoom` + `--dc-inv-zoom`** — all in `design-canvas.jsx`; **mockup tooling, do not port.**
7. **`-webkit-overflow-scrolling`, `::-webkit-scrollbar{display:none}`** (hide scrollbars) — arbitrary variant `[&::-webkit-scrollbar]:hidden` + `[scrollbar-width:none]`. Workable.
8. **Sub-pixel borders (1.2–1.6px)** — flagged in 4d; collapse to 1px hairline. The visual intent (near-invisible seams) is preserved by the low-alpha stroke colors, not the width.
9. **`.cur` blinking cursor / spinner / pulse** — `@keyframes` in `@layer`/`@theme --animate-*`, applied via `animate-blink` etc.
10. **iOS Liquid-Glass recipe** (`ios-frame.jsx` inline styles) — mockup-only; the product is a Tauri window, not an iOS device frame. Do not port.

### 4h. Net porting verdict
~90% of the styling is plain utility-mappable. The state-bearing class families (~15 of them: dot/lab/seg/chip/btn/toggle/radio/posture/tagchip/term-line/card-state/goal-state/lifecycle-phase/meter/inbox-kind) become a clean set of cva variants keyed on TS discriminated unions. Real edge cases are all pseudo-element decorations (use `before:`/`after:`), `writing-mode`, scrollbar-hiding, and SVG graphs — none require hand-rolled CSS classes or `[data-foo]` cascade overrides; all fit utilities/arbitrary-properties. The two things to explicitly DISCARD: the design-canvas harness and the iOS frame (pure mockup tooling).
