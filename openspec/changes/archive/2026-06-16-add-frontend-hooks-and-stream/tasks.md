# Tasks — Frontend hooks bridge + ANSI stream parser (Phase-4 change 3b)

The React binding layer + the ANSI parser + the bead-card molecule. **No new runtime deps** (TanStack +
Zustand CUT). Builds on the change-2 gateway observable + the 3a props-only primitives.

## 1. The ANSI parser (frontend-stream-parser) — pure module, hooks-layer-owned

- [x] 1.1 Hand-rolled SGR/CSI tokenizer (`hooks/ansi/` or a pure `app/src/ansi/` module, no React): `string[]`
  → the 3a **`StreamLine[]`/`StreamSegment`** shape (NOT "TerminalLine"). SGR color/intensity → `Treatment`
  (import domain types); the semantic glyph lexer (`$ › ✓ ! ⚠ ✕`); cursor show/hide; alt-screen `CSI ?1049h/l`;
  unknown CSI consumed-and-dropped. NOT xterm.js, NOT ansi-to-html.
- [x] 1.2 Incremental fold: a per-run carried state (open SGR, partial trailing line, alt-screen depth,
  monotonic line-seq → **stable non-index ids**); parse only `chunks.slice(parsedCount)`; bound the line output
  to the ring cap; reset + seam on `reconnected`.
- [x] 1.3 Golden-ANSI fixture unit tests (pure, zero React/I/O): SGR colors/bold/dim, a CSI split across two
  chunks, `\r` overwrite, alt-screen enter/exit, unknown-CSI drop, glyph-lead, reconnected reset.

## 2. The hooks bridge (frontend-hooks-bridge)

- [x] 2.1 `useProjection<T>(selector)` = `useSyncExternalStore(gateway.subscribe, () => selector(gateway.
  getSnapshot()))` with **stable per-slice selector identity** (no render thrash on unrelated deltas).
- [x] 2.2 `useTopic(project, topic)` (mount-scoped, ref-counted `gateway.subscribeTopic`; double-mount safe);
  `useConnection()`.
- [x] 2.3 `useCommand()` — `newIdempotencyKey()` per intent (reuse on retry) → `gateway.sendCommand`; a
  `commandResults[key]` selector surfaces `Rejected{reason}` → inline error (no optimistic layer).
- [x] 2.4 The domain-derivation hooks: `useComposerState(run)`, `useDockSource(entity)`, `useWarLog()`,
  `useInbox()`, `useAgentStream(run)` (the ring → parser → `{lines, cursor, reconnected}`), and
  `useBeadCard(runId): BeadCardVM`. All return view-models; **no JSX, no non-trivial computation in hook bodies**
  (delegate to `domain/` + the parser).
- [x] 2.5 **No `@tanstack/*`, no `zustand`** imports (the deployed dep-cruiser rules stay armed). Projection
  reads go through the gateway seed→fold→snapshot path; a `queryResults[id]` selector narrows `QueryResultKind`
  exhaustively (`never` default).
- [x] 2.6 Hook tests: RTL + jsdom over a **real `Gateway` driven by a fake transport** (reuse the change-2 fold
  test approach) — assert tail-only re-parse, ref-count balance across double-mount, `Rejected` surfacing,
  selector stability.

## 3. The bead-card molecule (frontend-stream-parser; props-only view/)

- [x] 3.1 `<BeadCard {...vm}/>` — props-only `view/` molecule composing `Card`/`Dot`/`StatusChip`/
  `TerminalStream`(bead)/`MetricCell` + the `beadMergeState` conflict tag; `<Text variant>` only (ADR-018).
- [x] 3.2 Storybook stories on fixture view-models → visual-regression: working/idle/awaiting, attention tone,
  reconnected seam, each `beadMergeState` (None/Conflicting/Resolving/Settled), cost Known/Estimated/Unavailable.

## 4. The scripted browser lane (R10 — the 3b transport+render leg)

- [x] 4.1 A thin **test-harness composition root** (like the walking-skeleton `App.tsx` — NOT a shipped layer)
  wires one live bead-card: real localhost build + real daemon + `fake-agent` emitting real ANSI (alt-screen,
  ticking counter, BEL). Assert the mini-terminal renders parsed lines, the cursor blinks, and a **forced
  reconnect shows the honest seam**. (The full Dock/composer end-to-end chain is change 4.)

## 5. Escalate + record

- [x] 5.1 Add **BF-3** to `v2-specs/_planning/backend-follow-ups.md`: no War-Log/RecentActivity cold-seed query
  (the War-Log is delta-only → a cold Hub/Project dock is empty until new activity). Blocks the Phase-5
  Hub/Project dock → close in the Phase-5 backend predecessor sweep.
- [x] 5.2 Record the **ADR** (TanStack cut: the gateway is the store; `useSyncExternalStore` is the bridge) and
  update `phase-4-frontend-plan.md` §1.5 prose (drop "TanStack passive cache + Zustand ephemeral").

## 6. Validate

- [x] 6.1 `openspec validate add-frontend-hooks-and-stream --strict`.
- [x] 6.2 `pnpm -r build` + `pnpm -r lint` (anti-slop + dep-cruiser; no `@tanstack`/`zustand`) green;
  `tsc --noEmit`; the golden-ANSI parser tests + the hook RTL tests + the BeadCard visual-regression green; the
  scripted browser lane green; `pnpm e2e` walking-skeleton green; `no-v1-survivors` green. Then **archive** and
  report.

## Out of scope (homed)

- The **Dock container** + reach/breadcrumb ephemeral state + Zustand + session-scrollback virtualization + the
  OrchestratorSurface command affordances + the R9 UI half → **change 4 / Phase 5**.
- The **DAG** → **3c**. The screens → **Phase 5**. BF-3 (War-Log cold query) → Phase-5 backend predecessor.
