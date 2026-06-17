## ADDED Requirements

### Requirement: A menu await is observed with its options, or fails safe to Unknown

When a harness presents a multiple-choice menu, the adapter SHALL populate `AwaitingDetail::Menu{options}`
by extracting the option labels + indices from the **recorded cassette grammar** (a recorded option pattern
on the menu prompt, symmetric with the already-recorded answer grammar) or the harness's structured signal
— never from a hand-authored guess. The extracted `index` SHALL be the index the deployed answer grammar
injects for `PromptAnswer::Choice{index}`. If extraction yields **zero options** (unrecorded grammar, an
unparseable frame, a mid-redraw capture), the adapter SHALL emit **`AwaitingDetail::Unknown`** (which fails
safe to a human, with the raw pane available) — it SHALL NOT fabricate an option, auto-pick an index, or
degrade a menu to a free-text box. A `Menu{options: []}` SHALL never be emitted.

#### Scenario: A recorded menu yields its options; an unrecognized one fails safe

- **WHEN** the adapter observes a menu whose options the recorded grammar can segment
- **THEN** it emits `AwaitingDetail::Menu{options}` with each option's index + label, the index aligned to
  the answer grammar
- **WHEN** instead it observes a menu it cannot segment into options
- **THEN** it emits `AwaitingDetail::Unknown` (→ human), never a fabricated option or a free-text fallback

### Requirement: The live terminal stream is the raw pipe-pane byte tail

The agent's streamed terminal output SHALL be broadcast on `Topic::AgentStream` by **incrementally tailing
the durable raw `pipe-pane <run>.log`** (the byte-honest source, opened at pane birth) — tracking a per-run
**byte offset** and a **partial-UTF-8 carry buffer** so each emitted `AgentOutput.bytes` (`TerminalBytes`)
is valid UTF-8 and **no byte is dropped or duplicated** across reads. The deployed `capture-pane → AgentOutput`
plain-text snapshot broadcast SHALL be **deleted** (direct cutover); `capture-pane` SHALL remain **only** the
classification/signature-matching source (the two readers serve two purposes and SHALL be independent).
`AgentStream` SHALL remain **ephemeral and non-resumable** (a late subscriber tails from the current
position; the durable log is the archive); the tail offset SHALL reset on pane (re)birth consistent with
how the durable log is (re)opened on respawn.

#### Scenario: SGR bytes reach the stream byte-exact, classification still uses capture

- **WHEN** an agent emits SGR-colored output and a multibyte glyph straddling a tail-read boundary
- **THEN** the concatenated `AgentOutput.bytes` equals the raw `<run>.log` bytes (SGR sequences intact, the
  glyph never mangled), every emitted chunk is valid UTF-8, and `classify_capture` continues to observe
  liveness from `capture-pane` independently of the stream — the old plain-text snapshot broadcast is gone
