# Spike record — the real-CLI domain-signal emission mechanism (task 0.1)

> Recorded 2026-06-11 against the real Claude CLI (v2.1.153) in real tmux (private socket
> `orc-spike`), per the board-locked "spike FIRST" decision. The marker schema below is **frozen
> from this recording**; the suite (union, observer, personas, fake-agent emitters) is built only
> on this proven shape. The committed recording lives in `harness/cassettes/claude.json`
> (`structured.domain_signals`); the gated real-CLI lane re-verifies it.

## The proven mechanism: persona-instructed write to the supervisor-owned signals file

A real Claude transcript is **harness-owned message JSONL** (`~/.claude/projects/...`) — an agent
cannot write top-level typed lines into it, and a hook cannot *author* a verdict (the verdict is
the agent's judgment; a lifecycle hook has no access to it as typed data). The mechanism that
demonstrably works, recorded end-to-end:

1. The reviewer is launched interactively (`--session-id`, `--append-system-prompt`) with the
   reviewer persona carrying a **verdict-emission clause** naming the concrete marker JSON and the
   absolute path of the run's **supervisor-owned signals file** (`{transcripts_dir}/{run}.jsonl` —
   the same per-run structured substrate `fake-agent` writes natively via `--transcript`, and the
   same file `observe_worker_signal` already classified).
2. On concluding its review, the agent appends exactly one marker line via the Bash tool
   (`echo '…' >> {signals}`), under the yolo permission posture.
3. The supervisor observes the file — the deployed structured-substrate path, no screen scraping.

Both verdict arms were recorded (two review rounds — an approving review of a clean commit, a
changes-requested review of a flawed one). The model emitted strict single-line JSON in both
cases, correctly escaping embedded quotes in the prose feedback.

## The frozen marker schema (recorded verbatim)

```json
{"type":"reviewer_verdict","verdict":"Approved"}
```

```json
{"type":"reviewer_verdict","verdict":"ChangesRequested","feedback":"1) div() does not handle division by zero — either guard b == 0 with a clear ValueError/documented behavior or document that ZeroDivisionError propagates. 2) No tests — add tests for div() covering normal division, negative/float inputs, and the b == 0 case. 3) Commit message \"stuff\" violates the repo convention (e.g. feat: add()); use something like feat: div(). 4) Missing docstring — replace the # divide comment with a docstring matching add.py style. 5) unused_helper() is dead code out of scope for this commit — remove it. 6) PEP 8: add two blank lines between top-level function definitions."}
```

The worker arm keeps its deployed, already-proven envelope (`fake-agent` emits it; the supervisor
classifies it): `{"type":"worker_signal","signal":"NeedsReview"}` etc.

## Consequences (what the suite is built on)

- **One `DomainSignal` union, internally serde-tagged on `type`**: `worker_signal` →
  `Worker(WorkerSignal)` (inner-tagged on `signal`); `reviewer_verdict` →
  `ReviewerVerdict(ReviewVerdict)` (inner-tagged on `verdict`). The deployed worker wire shape is
  unchanged byte-for-byte.
- **`ReviewVerdict` becomes serializable** (`{"verdict":"Approved"}` /
  `{"verdict":"ChangesRequested","feedback":…}`) as the marker payload — still off the WS wire.
- **The launch host names the signals file**: `fake-agent` via `--transcript`; a real CLI with no
  transcript flag receives the absolute path as a system-prompt addendum appended at launch (the
  persona clause references it).
- **`fake-agent`'s Claude profile emits the recorded shape verbatim** — the replay bar is the
  recording above, asserted by the contract suite against `claude.json`'s committed
  `structured.domain_signals`.
