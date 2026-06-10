# agent-write-path Specification

## Purpose
TBD - created by archiving change add-rewrite-phase-1-supervision. Update Purpose after archive.
## Requirements
### Requirement: Readiness-gated bracketed-paste delivery
Multi-line prompts SHALL be delivered by loading the text into a **per-pane named tmux buffer** (via
`load-buffer -` from stdin, so argv length and shell escaping impose no limit), pasting it with bracketed
paste (`paste-buffer -p`), then submitting with a **separate keystroke** — the harness's configured submit
key (default Enter / `C-m`) — and only after a prompt-ready check confirms the pane is awaiting input. No
fixed sleeps SHALL be used to time delivery. Where the harness does not request bracketed-paste mode
(2004), delivery SHALL still arrive without premature line-by-line submission (tmux suppresses the paste
markers safely; submission happens only on the explicit submit keystroke).

#### Scenario: Multi-line prompt delivered as one paste
- **WHEN** a multi-line prompt is sent to a ready pane
- **THEN** the whole block arrives as a single bracketed paste and is submitted by a separate submit keystroke
- **AND** the submit key is never bundled with the text, so a partially-arrived line cannot submit early

#### Scenario: Large prompt avoids argv limits
- **WHEN** a prompt larger than a shell argv limit is sent
- **THEN** it is loaded into the pane's named buffer from stdin and pasted, with no truncation or escaping error

#### Scenario: Bracketed-paste-disabled harness still delivers safely
- **WHEN** a multi-line prompt is delivered to a harness that has not requested bracketed-paste mode
- **THEN** the block is delivered without premature line-by-line submission, submitting only on the explicit submit keystroke

#### Scenario: Delivery waits for readiness, not a sleep
- **WHEN** a prompt is queued while the pane is not yet ready
- **THEN** delivery waits on a readiness condition (not a timer) and then pastes

### Requirement: Per-pane single-writer queue
The daemon and the human composer share one PTY per agent; all writes to a pane SHALL serialize through a
single-writer queue so concurrent writers can never interleave keystrokes. Deliveries to different panes
SHALL use **distinct per-pane named buffers** so concurrent pastes never collide on tmux's shared
anonymous buffer stack.

#### Scenario: Concurrent writers serialize
- **WHEN** the daemon and a human submit to the same pane concurrently
- **THEN** the writes are applied one at a time in order, with no interleaved or corrupted input

#### Scenario: Concurrent deliveries to different panes do not collide
- **WHEN** prompts are delivered to two different panes at the same time
- **THEN** each uses its own named buffer and neither is corrupted by the other

### Requirement: Write-intent journal with consumption ack
Each prompt SHALL be recorded in a write-intent journal and acknowledged only on observed consumption, so
a crash mid-write neither drops nor duplicates the prompt on restart.

#### Scenario: Crash mid-write replays exactly once
- **WHEN** the daemon crashes after journaling a prompt but before the consumption ack
- **THEN** on restart the prompt is delivered exactly once (not dropped, not duplicated)

### Requirement: Fail-safe permission and question answering
Permission, yes/no, and menu prompts SHALL be answered via a typed `answer → keystrokes` mapping derived
from the harness's **real recorded** permission grammar, with the result verified after the fact against
the resulting pane state. For any prompt not covered by a supported harness's recorded grammar — or any
harness outside the supported set — the system SHALL fail safe to a human (surface "awaiting input") and
SHALL NEVER send a blind Enter that could select a destructive default.

#### Scenario: Recorded permission menu answered deterministically
- **WHEN** a permission menu covered by the harness's recorded grammar appears
- **THEN** the chosen decision is mapped to the exact keystrokes, sent, and verified against the resulting
  pane state

#### Scenario: Unrecognized prompt escalates, never auto-selects
- **WHEN** a prompt appears that is not covered by a recorded grammar
- **THEN** the agent is surfaced as awaiting human input and no key is auto-pressed

