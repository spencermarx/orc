# Per-harness fidelity matrix (Phase 1)

This is the **published, honest** record of how each harness is observed and driven — the rendered
form of `orc_supervisor::fidelity_matrix()` (the single source of truth). The health model degrades
honestly where a harness's signals are weaker; it never claims a fidelity a harness does not have.

A harness is **supported** only when its behavior is *recorded from the real CLI* (a committed
cassette under `harness/cassettes/`) and *verifiable against the real CLI* (the gated
`ORC_REAL_AGENT_SMOKE` lane). A harness without a committed recording is **not yet supported** —
honestly excluded, never stubbed with hand-authored detection. **All four real harnesses plus the
`fake` binary are recorded and verified** in this environment.

| Harness    | Observation source | Mints session id | Permission grammar | Bracketed paste | Supported |
|------------|--------------------|------------------|--------------------|-----------------|-----------|
| `claude`   | Structured (hooks + transcript JSONL) | yes (`--session-id`) | **recorded** ✓ (trust menu) | yes | **yes** ✓ |
| `codex`    | Capture            | no               | **recorded** ✓ (trust menu) | yes             | **yes** ✓ |
| `gemini`   | Capture            | no               | **recorded** ✓ (trust menu) | yes             | **yes** ✓ |
| `opencode` | Capture            | no               | not yet¹ | yes             | **yes** ✓ (ready-only) |
| `fake`     | Structured (transcript JSONL) | no    | **recorded** ✓     | yes             | **yes** ✓ |

All cassettes are **recorded from the real CLI** in real tmux (`recorded_from_real_cli: true`),
capturing each harness's stable startup signatures + answer grammar, and verified by the gated lane.
*Working* is detected at runtime by the **activity watchdog** (`#{window_activity}` → OutputDelta vs
Heartbeat), so a cassette needs only the ready frame + the menu grammar — both observable at startup
with **no LLM API call**. The gated lane re-records and verifies the **signatures** still appear
(robust to version-banner noise).

Each adapter's launch argv is grounded in the real CLI contract — interactive by default, **never the
headless path**:

- **`claude`** — interactive by default (never `-p`/`--print`); `--session-id <uuid>` mints the
  session, `--append-system-prompt <persona>` carries the persona. Trust-gate menu on first run
  (recorded grammar: option 1 pre-selected → Enter). Structured observation via the transcript JSONL.
- **`codex`** — interactive by default (headless is the `exec` subcommand, never used); resumes via a
  picker (no minted session id), persona via `~/.codex/config.toml`/AGENTS.md. Trust-gate menu
  (recorded grammar). Capture observation + the activity watchdog.
- **`gemini`** — interactive by default (never `-p`/`--prompt`); resumes by index (no minted session
  id), persona via context files. Trust-gate menu (recorded grammar). Network-backed startup is slow
  (~8 s) — the recorder waits on the signature, not a timer. Capture observation + the watchdog.
- **`opencode`** — TUI by default (headless is the `run` subcommand, never used); continues via
  `--session` (no minted session id), persona via config/AGENTS.md. Capture observation.

¹ **opencode — recorded ready-only.** opencode is supported for **observation** (its `Ask anything`
TUI ready frame is recorded + verified), but no AI provider is configured in this environment
(`0 credentials` — run `opencode auth login`), so it cannot run a turn and its tool-permission grammar
is not yet recorded. Until then, permission answering for opencode **fails safe to a human** (no
recorded grammar → no blind keystroke), which is the correct honest behavior. Connecting a provider
and re-running the recorder upgrades its permission fidelity.

## The domain-signal channel (recorded with a real LLM turn)

The **domain-signal channel** (worker signals + reviewer verdicts — `agent-domain-signals`) rides
the structured substrate, distinct from liveness. Its marker schema was **frozen from a real Claude
reviewer recording** (a persona-instructed append of the typed JSON marker to the supervisor-owned
signals file): the two recorded verdict arms are committed in `claude.json`'s
`structured.domain_signals`, and `fake-agent` replays the identical shape (asserted by the ungated
contract test). Unlike the startup signatures, re-verifying this **requires a real LLM turn**, so
it has its own gate: `ORC_REAL_DOMAIN_SIGNALS=1 cargo test -p orc-harness --test
real_cli_verification real_claude_reviewer_emits_the_typed_verdict_marker`. A capture-only harness
yields **no** domain signal (never fabricated from a screen scrape) — its agents stay on the
liveness fail-safe-to-human path.

## Re-recording / extending fidelity

1. (As needed) authenticate/configure the CLI (e.g. `opencode auth login`).
2. Re-run the recorder: `ORC_RECORD_CASSETTES=1 cargo test -p orc-harness --test record_cassettes`
   — `record_real` drives each real CLI in tmux and (re)writes `harness/cassettes/<h>.json`
   (preserving the committed `structured` domain-signal profile, which the startup recorder cannot
   produce).
3. Verify against reality: `ORC_REAL_AGENT_SMOKE=1 cargo test -p orc-harness --test real_cli_verification`.
4. For the domain-signal markers (a real LLM turn): `ORC_REAL_DOMAIN_SIGNALS=1 cargo test -p
   orc-harness --test real_cli_verification`.
5. The adapter, contract suite, and fidelity matrix pick up the changes automatically.
