# Research: Claude Code Interactive Session Driving — Print Mode & Automation (June 2026)

**Author:** Research Agent  
**Date:** June 9, 2026  
**Scope:** Validate `-p`/headless mode lifecycle, supporting mechanisms for externally-driven multi-session orchestration via tmux+pipes or Agent SDK.

---

## 1. Print Mode (`--print`/`-p`) Deprecation & Timeline

### Current Status (June 2026)
- **NOT deprecated.** `--print` is ACTIVE, maintained, and recommended for CI/CD and scripted automation.
- The older `--headless` flag was replaced by `--print`; no further plan to remove `--print`.
- **Future enhancement (not a removal):** `--bare` flag will become the *default* for `-p` in a future release, not a replacement.

### Official Citation
> "--bare is the recommended mode for scripted and SDK calls, and will become the default for -p in a future release."  
> Source: [Run Claude Code programmatically](https://code.claude.com/docs/en/headless)

### Supported Replacement for Programmatic Use
There is **NO planned removal**. For automation, three supported paths exist:
1. **`claude -p` (CLI headless mode)** — entry point for scripts and CI/CD
2. **Claude Agent SDK (Python/TypeScript)** — full programmatic control with hooks, session management, and concurrent sessions
3. **Agent SDK with streaming** — real-time message streams via `stream-json` format

---

## 2. Launching Interactive Sessions Designed to Be Externally Driven

### Two Models

#### A. CLI Model: `claude` Interactive + External Prompt Injection (tmux approach)
**Spawn once, then feed prompts over time via `tmux send-keys`:**

```bash
# Launch interactive session in a new tmux pane
tmux new-window -t orc -n "engineer-session" "cd /project && claude"

# Feed prompts from external supervisor
tmux send-keys -t orc:engineer-session "Fix the auth bug" Enter
tmux send-keys -t orc:engineer-session "Now refactor this module" Enter
```

**Relevant flags for this mode:**
- `--session-id <uuid>` — Explicitly set the session ID for persistence and resumption
- `--resume` / `-r` — Resume the most recent or a named session
- `--continue` / `-c` — Shorthand for resume; useful in scripts  
- `--permission-mode <mode>` — Set baseline: `auto`, `acceptEdits`, `dontAsk`, `plan`, or `default`
- `--allowedTools <tools>` — Pre-approve specific tools (e.g., `"Bash,Read,Edit"`)
- `--dangerously-skip-permissions` — Bypass all prompts (sandboxes only)
- `--append-system-prompt <text>` — Add project-specific instructions
- `--mcp-config <json>` — Load MCP servers for external integrations
- `--bare` — Skip auto-discovery (hooks, CLAUDE.md, skills, plugins) for deterministic CI behavior

**Architecture note:**  
The interactive CLI does NOT natively support stdin-piped prompts after launch. It expects live TTY interaction. The tmux `send-keys` approach simulates this by sending keystrokes, but is fragile for large multi-line prompts or binary ordering guarantees.

#### B. Agent SDK Model: Programmatic Control in Python/TypeScript
**Spawn concurrent agents with native session management:**

```python
import asyncio
from claude_agent_sdk import query, ClaudeAgentOptions

async def main():
    # First prompt
    session_id = None
    async for message in query(
        prompt="Find the auth bug",
        options=ClaudeAgentOptions(
            allowed_tools=["Read", "Edit", "Bash"],
            permission_mode="acceptEdits"
        )
    ):
        if hasattr(message, 'type') and message.type == 'system':
            session_id = message.session_id
    
    # Resume the same session for a follow-up
    async for message in query(
        prompt="Now refactor the module",
        options=ClaudeAgentOptions(resume=session_id)
    ):
        print(message)

asyncio.run(main())
```

**Advantages over tmux approach:**
- Native session resumption via `resume=session_id` (no file-path guessing)
- Hooks (PreToolUse, PostToolUse, Stop, etc.) for state inspection
- Structured message objects with type safety
- Proper async/await concurrency for many sessions
- Built-in error handling and retry logic

---

## 3. Session Identity & Transcripts

### Session Lifecycle
**Interactive (`claude` CLI):**
- Each session is stored in: `~/.claude/projects/<encoded-cwd>/<uuid>.jsonl`
- The `<encoded-cwd>` is a hash of the working directory path
- Session ID is a UUID; printed on startup if `--session-id` is not specified

**Headless (`claude -p`):**
- Same JSONL location by default
- To suppress persistence, use `--no-session-persistence`
- To explicitly set session ID, use `--session-id <uuid>`

### Reading Transcripts
**JSONL Format:**  
Each line is a JSON object representing a message, tool use, or metadata entry:

```jsonl
{"type":"system","subtype":"init","session_id":"550e8400-e29b-41d4-a716-446655440000","tools":["Read","Edit","Bash"],"mcp_servers":[]}
{"type":"user","content":"Fix the auth bug","timestamp":"2026-06-09T10:00:00Z"}
{"type":"assistant","content":[{"type":"text","text":"I'll help..."},{"type":"tool_use","id":"t1","name":"Read","input":{"file_path":"auth.py"}}],"usage":{"input_tokens":500,"output_tokens":200}}
{"type":"result","subtype":"success","total_cost_usd":0.003,"duration_ms":2500}
```

**Programmatic Reading (Agent SDK):**
```python
from claude_agent_sdk import list_sessions, get_session_messages

sessions = list_sessions()  # TypeScript: listSessions()
for session in sessions:
    messages = get_session_messages(session.id)  # getSessionMessages(sessionId)
    for msg in messages:
        print(msg)  # Each message is a typed Message object
```

**Manual Inspection:**
```bash
# View the JSONL file directly
cat ~/.claude/projects/some-hash-of-cwd/550e8400-e29b-41d4-a716-446655440000.jsonl

# Or pipe through jq to extract user turns
jq -r 'select(.type == "user") | .content' ~/.claude/projects/.../session-id.jsonl
```

---

## 4. State Detection: BUSY, IDLE, AWAITING-INPUT, or DEAD

### Signals Available

#### A. Transcript/JSONL Events
**Read the transcript in real time or post-hoc:**
- Last event type == `"assistant"` ➜ Claude is generating a response (busy)
- Last event type == `"user"` or `"result"` ➜ Idle, waiting for next user message
- Stream of `"stream_event"` / `"content_block_delta"` events ➜ Claude actively streaming (busy)

#### B. Stream-JSON Events (if using `--output-format stream-json`)
**When launched in headless mode with real-time streaming:**

```bash
claude -p "Fix the bug" --output-format stream-json --verbose --include-partial-messages
```

**Event types:**
- `{"type":"system","subtype":"init"}` → Session started, awaiting work
- `{"type":"stream_event","event":{"type":"content_block_start"}}` → Claude started generating
- `{"type":"stream_event","event":{"type":"content_block_delta","delta":{"type":"text_delta","text":"..."}}}` → Token arriving (busy)
- `{"type":"stream_event","event":{"type":"content_block_stop"}}` → Generation block ended
- `{"type":"assistant"}` → Full assistant message (can extract and evaluate)
- `{"type":"result","subtype":"success"}` → Execution complete, idle

#### C. Hooks (Agent SDK only)
**Inject callbacks to react to agent lifecycle:**

```python
async def on_tool_start(input_data, tool_use_id, context):
    # Invoked before tool execution — Claude is BUSY
    print(f"Tool use: {input_data}")

async def on_tool_end(input_data, tool_result, tool_use_id, context):
    # Invoked after tool execution
    return {}

async def on_stop(input_data, context):
    # Invoked when Claude finishes responding — transition to IDLE
    print("Claude finished, awaiting next prompt")
    return {}

options = ClaudeAgentOptions(
    hooks={
        "PreToolUse": [{"matcher": "Bash", "hooks": [on_tool_start]}],
        "PostToolUse": [{"matcher": "*", "hooks": [on_tool_end]}],
        "Stop": [{"hooks": [on_stop]}]
    }
)
```

#### D. Process State (Interactive CLI)
**If driving via tmux:**
- Monitor the pane's output buffer with `tmux capture-pane`
- Detect prompt readiness by pattern-matching against known prompt markers (brittle; not recommended)
- Pane still active ➜ process running; pane dead ➜ session ended

#### E. API Exit Code (Headless/SDK)
- Exit code `0` ➜ success
- Exit code non-0 ➜ error or timeout; check stderr

### Recommended Approach for Supervision
1. **For Agent SDK:** Use hooks (PreToolUse, PostToolUse, Stop) for synchronous state inspection. Hooks are idiomatic and reliable.
2. **For CLI headless (`-p`):** Use `--output-format stream-json --verbose` and parse events in real time. Most robust for external supervision.
3. **For interactive CLI (tmux):** Read the JSONL transcript periodically and check last event type. Less reliable than streaming, but doesn't require re-architecture.

---

## 5. Sending New User Turns to a Running Session (Supported Mechanisms)

### A. Agent SDK: Native Resumption (Recommended for Programmatic)
**Best for:** Custom agents spawned as a library

```python
session_id = None

# First turn
async for message in query(
    prompt="Analyze auth.py",
    options=ClaudeAgentOptions(allowed_tools=["Read"])
):
    if hasattr(message, 'type') and message.type == 'system':
        session_id = message.session_id

# Second turn (same session, full context retained)
async for message in query(
    prompt="Now refactor it",
    options=ClaudeAgentOptions(resume=session_id, allowed_tools=["Read", "Edit"])
):
    print(message)
```

**Pros:**
- Native, first-class support for multiple turns
- No file-path gymnastics; session ID is the handle
- Concurrent sessions trivial (track N session IDs)
- Hooks and callbacks for state inspection

**Cons:**
- Requires embedding the SDK in your daemon
- Python 3.10+ or Node.js 18+

---

### B. CLI Headless with `--continue` / `--resume` (Semi-Supported)
**Best for:** Lightweight scripting or CI/CD

```bash
# First invocation
session_id=$(claude -p "Analyze auth.py" --output-format json | jq -r '.session_id')

# Subsequent invocations reuse the session
claude -p "Now refactor it" --resume "$session_id"
```

**Pros:**
- No SDK required; pure CLI
- Works in shell scripts and CI systems
- Session ID explicit and portable

**Cons:**
- Each invocation spawns a new process (overhead)
- Must manually extract and store session ID
- No streaming state detection between turns (each invocation is discrete)

---

### C. CLI Interactive via tmux `send-keys` (Fragile, Not Officially Supported)
**Best for:** Prototyping; not production

```bash
tmux send-keys -t pane "Your prompt here" Enter
# Wait for response (poll transcript, watch pane output, or use hooks if available)
```

**Pros:**
- Simulates live user input
- Low-level control

**Cons:**
- No ordering guarantees for rapid multi-line prompts
- TTY escape sequences and special characters need escaping
- Large prompts may get truncated or split unpredictably
- No native session resumption (depends on tmux pane persistence)
- Claude's prompt parser expects interactive TTY; can behave unexpectedly

---

### D. Stream-JSON Input (Experimental; Not Yet Fully Documented)
**Best for:** Real-time bidirectional communication

The CLI supports `--input-format stream-json` (flag exists) but is **underdocumented** and usage is discouraged pending finalizations. Intended for piping newline-delimited JSON prompts into a headless session, but semantics are not yet stabilized.

```bash
# Hypothetical; not recommended
echo '{"type":"user","content":"Fix auth.py"}' | \
  claude -p --input-format stream-json --output-format stream-json
```

**Status:** Avoid for production; prefer SDK or `--resume`.

---

## 6. Agent SDK vs. tmux-Wrapped CLI: Trade-offs

| Dimension | CLI + tmux | Agent SDK |
|-----------|-----------|----------|
| **Session continuity** | Per-pane; manual JSONL parsing | Native `.resume(session_id)` |
| **Concurrent sessions** | One per tmux pane; tmux overhead grows | Native async; scale to 100s |
| **State detection** | Poll JSONL or pane output (brittle) | Hooks + callbacks (robust) |
| **Prompt ordering** | `send-keys` is unordered for rapid turns | Async queue; proper ordering |
| **Large prompts** | Risk of truncation or escaping issues | Native string handling |
| **Headless dependency** | Does NOT require `-p`; uses interactive | Can use `-p` OR SDK |
| **Development overhead** | Bash scripting + tmux knowledge | Python/TypeScript + async |
| **Portability** | Bash portable; tmux varies by OS | SDK portable (Python 3.10+, Node 18+) |
| **Debugging** | Pane output visible in terminal | Logs + hook callbacks |
| **Hosted/remote** | No native support (local tmux only) | Can be deployed as a service |

### Headless Mode Does NOT Require CLI Removal
Both SDKs and the CLI support headless modes:
- **CLI:** `claude -p` is stable headless entry point
- **SDK:** Python/TypeScript query() is async-native headless
- **Neither depends on the other for removal**

---

## 7. Agent SDK Capabilities for Orchestration

### Multi-Session Concurrency
```python
import asyncio
from claude_agent_sdk import query, ClaudeAgentOptions

async def spawn_worker(task_id, prompt):
    """Spawn an isolated worker for a single task."""
    async for message in query(
        prompt=prompt,
        options=ClaudeAgentOptions(
            allowed_tools=["Read", "Edit", "Bash"],
            permission_mode="acceptEdits"
        )
    ):
        if hasattr(message, 'result'):
            print(f"Worker {task_id} result: {message.result}")

async def main():
    # Spawn 5 workers concurrently, each with its own context
    await asyncio.gather(
        spawn_worker("task1", "Fix auth.py"),
        spawn_worker("task2", "Refactor config.py"),
        spawn_worker("task3", "Optimize db queries"),
        spawn_worker("task4", "Add tests to utils.py"),
        spawn_worker("task5", "Update docs"),
    )

asyncio.run(main())
```

### Session Resumption & State Preservation
```python
async def supervisor():
    """Track session IDs and resume as needed."""
    workers = {}
    
    # Spawn first batch
    for i in range(3):
        session_id = None
        async for message in query(
            prompt=f"Task {i}: initial analysis",
            options=ClaudeAgentOptions(allowed_tools=["Read", "Glob"])
        ):
            if message.type == "system" and message.subtype == "init":
                session_id = message.session_id
                workers[i] = session_id
    
    # Resume for second batch
    for task_id, session_id in workers.items():
        async for message in query(
            prompt=f"Task {task_id}: now implement the fix",
            options=ClaudeAgentOptions(resume=session_id, allowed_tools=["Edit", "Bash"])
        ):
            print(f"Task {task_id} progress: {message}")
```

### Hooks for Observability
```python
from claude_agent_sdk import query, ClaudeAgentOptions, HookCallback

hooks_executed = []

async def log_tool_use(input_data, tool_use_id, context):
    """Log all tool invocations."""
    tool = input_data.get("tool_name", "unknown")
    hooks_executed.append({"tool": tool, "tool_use_id": tool_use_id})
    return {}

async def log_completion(input_data, context):
    """Log when Claude finishes."""
    hooks_executed.append({"event": "stop"})
    return {}

async def main():
    async for message in query(
        prompt="Fix the bug",
        options=ClaudeAgentOptions(
            hooks={
                "PreToolUse": [{"matcher": "*", "hooks": [log_tool_use]}],
                "Stop": [{"hooks": [log_completion]}]
            }
        )
    ):
        pass
    
    print(f"Hooks fired: {hooks_executed}")
```

### Billing & Cost Tracking
Starting June 15, 2026, Agent SDK and `claude -p` usage on subscription plans draw from a new monthly **Agent SDK credit pool**, separate from interactive usage limits.

- Query result includes `total_cost_usd` and per-model cost breakdown
- Track spend per invocation programmatically
- No additional configuration required

---

## Summary & Recommendations

### Key Findings (Confidence: HIGH)

1. **`--print` is NOT being removed.** It is the official entry point for automation. Future enhancement: `--bare` will become the default, not a replacement.

2. **Two robust paths for externally-driven multi-session orchestration:**
   - **Agent SDK (Python/TypeScript):** Native session resumption, hooks, async concurrency. Idiomatic for production daemons.
   - **CLI `--resume`/`--continue`:** Lightweight, no SDK required. One process per turn (overhead); session ID is the handle.

3. **State detection:**
   - **Agent SDK:** Use hooks (PreToolUse, PostToolUse, Stop). Reliable and synchronous.
   - **CLI headless:** Use `--output-format stream-json` and parse events. Most robust for external supervision.
   - **Interactive (tmux):** Poll JSONL transcript. Less reliable; not recommended for production.

4. **Interactive CLI + tmux `send-keys` is fragile.** Not officially supported for multi-turn orchestration. Risk of prompt ordering issues, escaping, and truncation.

5. **Agent SDK is a superior substrate for a daemon orchestrating many concurrent sessions.**
   - Native async/await concurrency
   - Built-in session management with explicit session IDs
   - Hooks for lifecycle observability
   - No dependency on headless mode being maintained (SDK works regardless)
   - Proper error handling and retry logic

6. **Stream-JSON input (`--input-format stream-json`) exists but is underdocumented and not recommended for production.** Prefer Agent SDK or `--resume`.

### Open Questions

1. **Stream-JSON input format stability:** Will the `--input-format stream-json` input channel be documented and stabilized? (Answer: pending; avoid for now.)
2. **Transcript retention policy:** Default 30 days; can be overridden. Is this sufficient for long-running daemon supervision?
3. **MCP-to-daemon communication:** Does the Agent SDK support MCP servers that provide "write prompts to session" capabilities? (Answer: Yes, via custom tools/agents, but not standardized.)

### Citations

- [Run Claude Code programmatically](https://code.claude.com/docs/en/headless)
- [Manage sessions (CLI)](https://code.claude.com/docs/en/sessions)
- [Agent SDK overview](https://code.claude.com/docs/en/agent-sdk/overview)
- [Agent SDK sessions (Python/TypeScript)](https://code.claude.com/docs/en/agent-sdk/sessions)
- [How Claude Code works](https://code.claude.com/docs/en/how-claude-code-works)
- [Claude Code Hooks Reference](https://code.claude.com/docs/en/hooks)
- [WebSearch: Claude Code print mode headless (2026)](https://www.amux.io/guides/claude-code-headless/)

---

**END OF RESEARCH DOCUMENT**
