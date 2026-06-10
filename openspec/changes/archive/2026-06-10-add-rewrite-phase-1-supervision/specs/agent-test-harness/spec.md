## MODIFIED Requirements

### Requirement: Deterministic fake-agent CLI
The harness SHALL provide a deterministic TTY binary (`fake-agent`), launched through the same adapter
path a real harness uses, that renders an alternate-screen TUI, supports bracketed paste (and a mode with
bracketed paste **disabled**), displays ticking counters/spinners, raises permission and question prompts,
and can go idle, hang, crash, or ring the terminal bell on cue from a **script**. It SHALL additionally
**replay cassettes recorded from a real CLI** (`.cast` transcripts + per-harness permission grammars +
ready/awaiting/hung frames): the script controls *state and failure modes*, while the cassette supplies
*real-derived output fidelity* — so the binary is never a hand-authored guess of a harness's behavior. A
Claude-equivalent profile SHALL emit hooks and a transcript JSONL file. The daemon's transport tests
SHALL NOT be able to distinguish it from a real CLI at the transport boundary.

#### Scenario: Scripted behaviors reproduce deterministically
- **WHEN** `fake-agent` is driven by a script specifying a sequence of outputs, a permission prompt, then idle
- **THEN** it renders those outputs, presents the prompt, and enters idle, reproducibly on every run

#### Scenario: Cassette replay reproduces real-CLI output
- **WHEN** `fake-agent` replays a cassette recorded from a real harness
- **THEN** it renders that harness's real observable behavior (frames, prompt grammar) deterministically,
  indistinguishable at the transport boundary from the real CLI
