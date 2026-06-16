# frontend-stream-parser Specification

## Purpose
TBD - created by archiving change add-frontend-hooks-and-stream. Update Purpose after archive.
## Requirements
### Requirement: A hand-rolled, pure-TS ANSI/alt-screen parser producing the View's StreamLine shape
The change SHALL provide a **hand-rolled SGR/CSI ANSI parser** as a **pure-TS module the hooks layer owns**
(called by `useAgentStream`) — NOT a terminal-emulator library (xterm.js owns its own DOM and is ~250KB —
wrong for a props-only render path) and NOT an HTML emitter (ansi-to-html forces `dangerouslySetInnerHTML` and
bypasses the token vocabulary). It SHALL turn `AgentStreamRing.chunks` (raw strings) into the **frozen 3a
`StreamLine[]` / `StreamSegment` shape** (segments with text + an SGR-derived `Treatment` tone + emphasis; the
semantic glyph lexer `$ › ✓ ! ⚠ ✕`; cursor show/hide; alt-screen `CSI ?1049h/l`), mapping SGR colors to a
domain `Treatment`/`ColorRole` (importing domain *types* only). Unknown CSI sequences SHALL be consumed and
dropped (never leak escape bytes as visible text). Scope is the subset Orc's harnesses emit (no full VT100/
mouse/DEC-modes beyond alt-screen). The parser is **byte-honest's consumer, not its replacement**: the gateway
keeps `chunks` raw; the parser is presentation-derivation, not orchestration `domain/`, not the props-only view.

#### Scenario: SGR and glyphs become typed segments; escapes never leak
- **WHEN** a chunk contains SGR color codes, a semantic glyph, and an unknown CSI sequence
- **THEN** the output `StreamLine[]` carries segments with the mapped `Treatment` tones and the glyph as text,
  and the unknown CSI is dropped (no raw escape bytes in any segment)

### Requirement: Incremental, bounded parsing with an honest reconnect seam
`useAgentStream(run)` SHALL parse **only the appended tail** (`chunks.slice(parsedCount)`) folded into a
per-run carried parser state (open SGR style, partial trailing line, alt-screen depth, a monotonic line-seq
for **stable non-index line ids**) — O(new bytes), never O(ring) — and SHALL keep the line output bounded
(mirroring the ring cap). On `reconnected`, it SHALL reset the carry and surface the honest seam — it SHALL
NOT fabricate a complete scrollback across the gap. The **bead variant** renders the last 3–6 lines (no
virtualization); **session-variant scrollback virtualization is deferred to Phase-5** (the Session surface is
Phase-5).

#### Scenario: A new chunk re-parses only the tail; a reconnect shows the seam
- **WHEN** a single chunk is appended to a long ring
- **THEN** only the new chunk is parsed (not the whole ring), with stable ids for prior lines
- **WHEN** the ring's `reconnected` flag is set
- **THEN** the stream shows the reconnected seam and no fabricated missing lines

### Requirement: The bead mini-terminal card molecule (props-only)
The change SHALL add the **bead mini-terminal card** as a **props-only `view/` molecule** (`<BeadCard {...vm}/>`)
composing 3a primitives — `Card` + `Dot` (run-state treatment) + `StatusChip` (`statusToChip`, round-bearing
"REVIEWING · R2") + `TerminalStream` (bead variant; attention tone for Question/Blocked) + the footer
(worktree / age via `created_at` / cost via `costFigureLabel`) + the conflict-resolver tag (`beadMergeState`).
It SHALL render typography via `<Text variant>` only (ADR-018), be Storybook-proven on fixture view-models,
and receive its data from a `useBeadCard(runId): BeadCardVM` hook (the connected wiring is Phase-5). No domain
gap blocks it — all inputs are on the views/fold.

#### Scenario: The bead card renders all its live-derived state from a view-model
- **WHEN** `<BeadCard>` is given a `BeadCardVM` fixture (status, parsed stream lines, worktree/age/cost, merge
  state)
- **THEN** it renders the status dot + round-bearing status word + 3–6-line scrollback + footer + the
  conflict-resolver tag — props-only, with no gateway/hook import in the component

