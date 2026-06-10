# Per-harness fidelity matrix (Phase 1)

This is the **published, honest** record of how each harness is observed and driven — the rendered
form of `orc_supervisor::fidelity_matrix()` (the single source of truth). The health model degrades
honestly where a harness's signals are weaker; it never claims a fidelity a harness does not have.

A harness is **supported** only when its behavior is *recorded from the real CLI* (a committed
cassette under `harness/cassettes/`) and *verifiable against the real CLI* (the gated
`ORC_REAL_AGENT_SMOKE` lane). A harness without a committed recording is **not yet supported** —
honestly excluded, never stubbed with hand-authored detection.

| Harness    | Observation source | Mints session id | Permission grammar | Bracketed paste | Supported |
|------------|--------------------|------------------|--------------------|-----------------|-----------|
| `claude`   | Structured (hooks + transcript JSONL) | yes (`--session-id`) | **recorded** ✓ (startup menu) | yes | **yes** ✓ |
| `codex`    | Capture            | no               | **recorded** ✓ (startup menu) | yes             | **yes** ✓ |
| `opencode` | Capture            | no               | not yet² | yes             | **yes** ✓ (ready-only) |
| `gemini`   | Capture            | no               | not yet¹ | yes             | not yet¹  |
| `fake`     | Structured (transcript JSONL) | no    | **recorded** ✓     | yes             | **yes** ✓ |

All cassettes are **recorded from the real CLI** in real tmux (`recorded_from_real_cli: true`),
capturing each harness's stable startup signatures + answer grammar. *Working* is detected at runtime
by the **activity watchdog** (`#{window_activity}` → OutputDelta vs Heartbeat), so a cassette needs
only the ready frame + the menu grammar — both observable at startup with **no LLM API call**. The
gated lane re-records and verifies the signatures still appear (robust to version-banner noise).

Each adapter's launch argv is grounded in the real CLI contract — interactive by default, **never the
headless path**:

- **`claude`** — interactive by default (never `-p`/`--print`); `--session-id <uuid>` mints the
  session, `--append-system-prompt <persona>` carries the persona. Trust-gate menu on first run
  (recorded grammar: select option 1). Structured observation via the transcript JSONL.
- **`codex`** — interactive by default (headless is the `exec` subcommand, never used); resumes via a
  picker (no minted session id), persona via `~/.codex/config.toml`/AGENTS.md. Trust-gate menu
  (recorded grammar). Capture observation + the activity watchdog.
- **`opencode`** — TUI by default (headless is the `run` subcommand, never used); continues via
  `--session` (no minted session id), persona via config/AGENTS.md. Capture observation.
- **`gemini`** — interactive by default (never `-p`/`--prompt`); resumes by index (no minted session
  id), persona via context files.

¹ **gemini — not yet supported.** It launches **blank** in headless tmux in this environment (an
onboarding/auth/render issue), so its startup is not reliably capturable. Its adapter exists and its
argv is grounded in the real `--help`; it is promoted the moment its CLI can be recorded + verified.

² **opencode — recorded ready-only.** opencode is supported for **observation** (its `Ask anything`
TUI ready frame is recorded), but no AI provider is configured in this environment (`0 credentials` —
run `opencode auth login`), so it cannot run a turn and its tool-permission grammar is not yet
recorded. Until then, permission answering for opencode **fails safe to a human** (no recorded
grammar → no blind keystroke), which is the correct honest behavior.

## Promoting a harness to fuller support

1. Install + authenticate the CLI (e.g. `opencode auth login`; resolve gemini's blank launch).
2. Re-run the recorder: `ORC_RECORD_CASSETTES=1 cargo test -p orc-harness --test record_cassettes`
   — `record_real` drives the real CLI in tmux and (re)writes `harness/cassettes/<h>.json`.
3. For a harness with no committed cassette (gemini), add its `include_str!` arm in
   `orc_cassette::builtin`. For one already present (opencode), enriching the recording with a
   recorded tool-permission grammar (a live turn) upgrades its permission fidelity.
4. The adapter, contract suite, and fidelity matrix pick the changes up automatically; the gated
   `ORC_REAL_AGENT_SMOKE` lane then guards it against drift.
