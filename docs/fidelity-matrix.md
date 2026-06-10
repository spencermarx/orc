# Per-harness fidelity matrix (Phase 1)

This is the **published, honest** record of how each harness is observed and driven — the rendered
form of `orc_supervisor::fidelity_matrix()` (the single source of truth). The health model degrades
honestly where a harness's signals are weaker; it never claims a fidelity a harness does not have.

A harness is **supported** only when its behavior is *recorded from the real CLI* (a committed
cassette under `harness/cassettes/`) and *verifiable against the real CLI* (the gated
`ORC_REAL_AGENT_SMOKE` lane). A harness without a committed recording is **not yet supported** —
honestly excluded, never stubbed with hand-authored detection. Adapters for the not-yet-supported
harnesses already exist (their launch argv is sourced from the real `--help`); they are promoted by
recording their cassette via the committed recorder, with no code change to their callers.

| Harness    | Observation source | Mints session id | Permission grammar | Bracketed paste | Supported |
|------------|--------------------|------------------|--------------------|-----------------|-----------|
| `claude`   | Structured (hooks + transcript JSONL) | yes (`--session-id`) | recorded¹ | yes | not yet¹ |
| `codex`    | Capture            | no               | recorded¹          | yes             | not yet¹  |
| `gemini`   | Capture            | no²              | recorded¹          | yes             | not yet¹  |
| `opencode` | Capture            | no               | recorded¹          | yes             | not yet¹  |
| `fake`     | Structured (transcript JSONL) | no    | **recorded** ✓     | yes             | **yes** ✓ |

¹ **Recording status in this environment.** `fake` is recorded genuinely from the `fake-agent`
binary (its behavior is its own source of truth). `claude` and `gemini` are installed but recorded by
the operator via the committed recorder + gated lane (live capture needs authentication and
tool-use, an out-of-CI step); `codex` and `opencode` are not installed here. Each adapter's launch
argv is grounded in the real CLI contract:

- **`claude`** — interactive by default (never `-p`/`--print`); `--session-id <uuid>` mints the
  session, `--append-system-prompt <persona>` carries the persona. Confirmed against `claude --help`.
- **`gemini`** — interactive by default (never `-p`/`--prompt`); resumes by index (`--resume`), so it
  mints **no** session-id² and carries persona via context files rather than a launch flag. Confirmed
  against `gemini --help`.
- **`codex` / `opencode`** — interactive launch; per-flag contract to be confirmed against the real
  CLI by the gated lane once installed.

² Gemini exposes session *resume by index*, not a minted UUID, so `mints_session_id = false` is the
honest entry — the health/resume model does not assume a stable session handle for it.

## Promoting a harness to supported

1. Install + authenticate the CLI.
2. Record its cassette via the committed recorder (extend `harness/support/src/record.rs` with the
   harness-specific driving, run under `ORC_RECORD_CASSETTES=1`), writing `harness/cassettes/<h>.json`.
3. Add the `include_str!` arm in `orc_cassette::builtin` so the cassette is embedded.
4. The adapter, contract suite, and fidelity matrix pick it up automatically (`supported` flips to
   `true`); the gated `ORC_REAL_AGENT_SMOKE` lane then guards it against drift.
