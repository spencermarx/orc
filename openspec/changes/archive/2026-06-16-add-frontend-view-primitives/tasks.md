# Tasks — Frontend View primitives + Storybook (Phase-4 change 3a)

Props-only View layer; ZERO hooks/gateway/`@tanstack`. Storybook-first. Populates `app/src/view/**`.

## 1. Toolchain (the gate spine)

- [x] 1.1 Add Storybook 8 (Vite builder, React) + `@storybook/test-runner` (Playwright/Chromium, **in-repo
  baselines — NOT Chromatic**); the determinism harness: **vendor + pin** Inter + JetBrains Mono woff2,
  `document.fonts.ready` gate, **freeze animations** in snapshot runs (`[data-snapshot]` `@layer` neutralizing
  `orcblink`/`orcpulse`, with the cursor's frozen opacity pinned), **fixed clock + literal ids/timestamps in
  fixtures** (no relative-time/random ids that would diff), fixed default + mobile viewports, near-zero diff
  threshold.
- [x] 1.2 Add **axe** (`jest-axe`/test-runner a11y hook) + **RTL**; add `react-aria` (unstyled behavior hooks),
  `clsx` + `tailwind-merge`.
- [x] 1.3 Wire CI gate: types → eslint/dep-cruiser (the `view ⊀ hooks/gateway/@tanstack` + `view ⊀
  domain-values` boundary) → Storybook visual-regression (every story) → axe + RTL. **Add `*.stories.tsx` to
  the dep-cruiser `exclude`** (alongside `__fixtures__`/`*.test.ts`) so a story may call domain *values* to
  build fixtures while the shipped components stay type-only — else the view-boundary + Storybook gates are
  mutually unsatisfiable.

## 2. Treatment→class + the cva consumers (view/)

- [x] 2.1 `roleClasses(role: ColorRole)` → `{text,bg,border,dot}` full static utilities; `treatmentToTone
  (Treatment): ChipTone` (lossy many→4, **no green codomain**); the `cn()` helper. All in `view/`.
- [x] 2.2 The glyph-per-`ConditionKind` map (exhaustive, `never`-defaulted) for `InboxRow`.

## 3. The primitives (props-only, each with its story-state matrix)

- [x] 3.1 Status atoms: `Dot`, `StatusChip` (consumes `tone` cva — no green/no pill), `LiveNub` (green
  role-door + `orcpulse` halo). `Surface` (elevation/seam steps). `MetricCell`. `Card` shell.
- [x] 3.2 `InboxRow` (lead glyph + KIND label + `inboxSeverity` color; needs-you/FYI/ack). `LifecycleRail`
  (data-driven over `railNodeStates`: done/active/pending).
- [x] 3.3 The **`Composer`** renderer — the 7-arm `ComposerState` switch (`never`-default); Stop-removed-not-
  disabled structural; `AwaitingChoice` → typed answer buttons via `onAnswer(PromptAnswer)`, never free-text;
  callbacks `onSend/onQueue/onHalt/onAnswer/onRelaunch`.
- [x] 3.4 The terminal-stream **block** (props = parsed lines + cursor + tone + topFade + reconnected +
  variant; **NO parser** — that's 3b); semantic glyphs + `orcblink` cursor + top fade + honest reconnected seam.
- [x] 3.5 `CommandTrigger` (`<button>`, ⌘K-is-a-button), `TurnEntry` (terminal entry, no bubble), the Lucide
  `Icon` wrapper (16px / 1.9 stroke).
- [x] 3.6 Story-state matrices per §"Every primitive ships a story-state matrix": the Composer's 7 arms (incl.
  AwaitingChoice Permission + Menu + Unknown→AwaitingText), the bead/status arms ("REVIEWING · R2"), rail
  states, cost honesty (Known/Estimated/Unavailable), stream empty/streaming/attention/reconnected, InboxRow
  needs-you/FYI/ack + glyph matrix, and **CommandTrigger default + Rejected/error** (proving
  `commandOutcomeTreatment`'s Rejected→inline-error surface).

## 4. Domain fix (MODIFY frontend-domain)

- [x] 4.1 Fix `app/src/domain/composer.ts` `AnswerOption` → `{ label: string; answer: PromptAnswer }`
  (carry `Choice{index}`/`Text`); Permission populates `[Approve, Deny]`. Update the domain tests.
- [x] 4.2 Menu options: model the arm shape with NO fabricated options (escalate the wire gap, §5); a Menu
  await does NOT degrade to free-text.

## 5. Escalate the wire gap (do not fake)

- [x] 5.1 Record (in the change + the plan) the backend read-projection follow-up: `AgentAwaitingInput`
  carries no Menu options → the daemon must surface the menu's options on the await fact before Menu awaits
  are renderable. Permission is fully renderable now.

## 6. Validate

- [x] 6.1 `openspec validate add-frontend-view-primitives --strict`.
- [x] 6.2 `pnpm -r build` + `pnpm -r lint` (anti-slop + dep-cruiser, view-boundary) green; `tsc --noEmit`;
  Storybook visual-regression (every story-state) green; axe + RTL green; the domain tests (AwaitingChoice)
  green; `pnpm e2e` walking-skeleton green; `no-v1-survivors` green.

## Out of scope (homed)

- The hooks bridge + TanStack(passive)/Zustand + the **ANSI parser** + the bead-card molecule + Dock → **3b**.
- The dependency-graph DAG → **3c**. The screens + the evicted single-surface primitives (board roster, bead
  picker, Settings primitives, plan-doc, ⌘K) → **Phase 5**. Light theme → Phase 8.
