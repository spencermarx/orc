# Research: tmux multiplexing layer for the agent-orchestration daemon

**Scope.** The daemon orchestrates many long-lived *interactive* coding-agent CLIs (Claude Code, etc.), each running in its own pane. The daemon must reliably **write** prompts to each agent, **read** its (full-screen TUI) output, keep all agents alive, and robustly detect stale/blocked/idle/dead agents. This note validates the tmux layer for that role.

All local experiments below were run against **tmux 3.6a** on macOS (arm64), each on a dedicated server socket (`tmux -L <name>`). Commands shown are exactly what was executed and the observed output is reported inline. Authoritative behavior is cross-checked against the OpenBSD/man7 `tmux(1)` man page and the tmux Control-Mode wiki (citations at end).

---

## 0. TL;DR recommendation

**Use tmux as the multiplexer.** Run a *dedicated, private tmux server* on its own socket (`tmux -L orcd`), one **pane per agent**, agent identity stored in **`@orc_*` pane user-options**. For each agent:

- **Write** prompts with **`load-buffer` + `paste-buffer -p`** (bracketed paste) then a **separate `send-keys … Enter`** to submit. Never rely on a multi-line `send-keys` for submission.
- **Read** with **`capture-pane -p`** on a fixed pane size for clean rendered text (snapshots/diffs), and run a **single control-mode client** (`tmux -CC` with `refresh-client -f no-output`) for **structured async events** (pane/window add/close, `%output` only where you opt in, death via hooks).
- **Detect death** via the **`pane-died` hook** + `remain-on-exit on` + `#{pane_dead}`/`#{pane_dead_status}`.
- **Detect idle/hung** via content-hash diffing of successive captures + `#{window_activity}` epoch heartbeat.
- **Survive daemon restart** by re-discovering everything with one `list-panes -a -F '…@orc_*…'` query — the tmux server outlives the daemon and keeps every agent process alive.

Rationale and trade-offs vs. raw PTY libs and control-mode client libs are in §6.

---

## 1. WRITING input — sending prompts and submitting reliably

### 1.1 `send-keys`: key-name lookup vs literal

Man page (`send-keys [-FHKlMRX] [-c target-client] [-N repeat-count] [-t target-pane] [key ...]`):

> Each argument key is the name of the key (such as 'C-a' or 'NPage') to send; if the string is not recognised as a key, it is sent as a series of characters. … The `-l` flag disables key name lookup and processes the keys as literal UTF-8 characters. … The `-R` flag causes the terminal state to be reset.

**Implication:** always send *prompt text* with `-l` so a word that happens to match a key name (e.g. `Enter`, `Up`, `C-c`, `Space`, `BSpace`) is not interpreted as a keystroke. Send *control keys* (Enter, C-c, Escape) as separate `send-keys` calls **without** `-l`.

**Verified — literal text is sent verbatim, incl. shell metacharacters:**

```
tmux send-keys -t t -l 'echo a; echo b'
tmux send-keys -t t Enter
```
The pane received the literal string `echo a; echo b` (the `;` was *not* treated as a tmux command terminator, because `-l` text is not parsed as a command). This matters: prompt bodies routinely contain `;`, `{`, `}`, `#`, quotes — all safe under `-l`. (Without `-l`, an unquoted trailing `;` inside the *tmux command line* can terminate the command — tmux/tmux#1849 — but that is a shell-quoting concern of how you build the argv, orthogonal to `-l`.)

### 1.2 Submitting a prompt to a TUI: Enter / C-m

`Enter` (== `C-m`, carriage return) is the submit key for line-based and most TUI inputs. Send it as its own call: `send-keys -t <pane> Enter`. Do **not** embed the newline in the prompt text and expect a single submit — see §1.4.

### 1.3 Large / multi-line prompts via `load-buffer` + `paste-buffer`

Man page:

> `load-buffer [-w] [-b buffer-name] [-t target-client] path` — Load the contents of the specified paste buffer from path. If path is '-', the contents are read from stdin.
> `paste-buffer [-dpr] [-b buffer-name] [-s separator] [-t target-pane]` — Insert the contents of a paste buffer into the specified pane. With `-d`, also delete the paste buffer. When output, any linefeed (LF) characters in the paste buffer are replaced with a separator, by default carriage return (CR). … The `-r` flag means to do no replacement (equivalent to a separator of LF). **If `-p` is specified, paste bracket control codes are inserted around the buffer if the application has requested bracketed paste mode.**

**Verified — multi-line buffer pastes correctly:**
```
printf 'multi\nline\nbuffer\npaste\n' | tmux load-buffer -
tmux paste-buffer -t t -d
```
All four lines arrived in the pane. `load-buffer -` from stdin avoids any argv length/escaping limits — preferred for large prompts.

### 1.4 The bracketed-paste gotcha (THE central correctness finding for prompt submission)

A multi-line prompt sent as plain keys/paste will fire **one Enter per line**, prematurely submitting to a TUI. Demonstrated against a real app that enables bracketed paste (`ESC[?2004h`) and reports raw bytes received:

**A. `paste-buffer` WITHOUT `-p`:** every `\n` → CR:
```
GOT:first line<CR>second line<CR>third line
```
A TUI like Claude Code interprets each `<CR>` as *submit* → the prompt is sent line-by-line. **Wrong.**

**B. `paste-buffer -p` WITH the app having requested bracketed paste:** the whole block is wrapped in paste markers:
```
GOT:<ESC>[200~first line<CR>second line<CR>third line<ESC>[201~
```
The app sees `ESC[200~ … ESC[201~` and buffers the entire multi-line block as a *single paste* without submitting on the interior CRs. **Correct.**

Note tmux only emits the `200~/201~` brackets **if the application requested bracketed-paste mode**; a recent tmux change explicitly suppresses the bracket bytes when the app has *not* asked for them (tmux commit "Do not write bracketed paste keys themselves if the pane has not asked for them"). So `-p` is safe to always use: it adapts to the app.

**Recipe (write a prompt + submit):**
```
printf '%s' "$PROMPT" | tmux load-buffer -b orc-prompt -
tmux paste-buffer  -t <pane> -b orc-prompt -d -p      # bracketed, deletes buffer
tmux send-keys     -t <pane> Enter                    # explicit, separate submit
```
Use a **named buffer** (`-b orc-prompt`) per agent so concurrent prompts to different panes never collide on the anonymous buffer stack.

### 1.5 Avoiding races where keys arrive mid-render

- A TUI redraw does not lose injected input — tmux feeds keystrokes to the pane's PTY input; the app's own input handling buffers them. But *bracketed paste* is what guarantees a multi-line block is treated atomically regardless of redraw timing (§1.4).
- For agents that show a "still thinking / busy" state, gate the *submit* (`Enter`) on the agent being idle/ready — detect readiness from the captured prompt box (§4/§5) before pasting, rather than firing blindly.
- `assume-paste-time` (session option, default 1ms): keys arriving faster than this are treated as a paste and tmux key-bindings are skipped. On the daemon's private server we don't bind keys anyway, so this is moot, but it confirms tmux already distinguishes fast injected input from typing.

---

## 2. READING output — capture-pane vs pipe-pane vs control mode

### 2.1 `capture-pane` (snapshot)

Man page: `capture-pane [-aepPqCJMN] [-b buffer-name] [-E end-line] [-S start-line] [-t target-pane]`
> If `-p` is given, the output goes to stdout. If `-a` is given, the alternate screen is used, and the history is not accessible. … If `-e` is given, the output includes escape sequences for text and background attributes. `-C` also escapes non-printable characters as octal `\xxx`. `-T` ignores trailing positions that do not contain a character. `-N` preserves trailing spaces at each line's end and `-J` preserves trailing spaces and joins any wrapped lines; `-J` implies `-T`.
> `-S`/`-E`: zero is the first line of the visible pane and negative numbers are lines in the history. '-' to `-S` is the start of the history and to `-E` the end of the visible pane.

Properties: **synchronous, on-demand, gives clean *rendered* text** (terminal grid already interpreted). `-J` recommended to un-wrap soft-wrapped lines. `-S -<N>` to include scrollback (`battyterm` uses `-S -2000`). `-e` adds SGR escapes if you want color/attrs; otherwise plain text.

**Cost:** ~1–5ms per call (battyterm), so polling at a few-second cadence is cheap.

### 2.2 `pipe-pane` (continuous stream)

Man page: `pipe-pane [-IOo] [-t target-pane] [shell-command]`
> Pipe output sent by the program in target-pane to a shell command or vice versa. A pane may only be connected to one command at a time… If no shell-command is given, the current pipe (if any) is closed. With `-O` stdin is connected (so any output in the pane is piped to shell-command); with `-I` stdout is connected (anything shell-command prints is written to the pane as if typed). … `-o` only opens a new pipe if no previous pipe exists (toggle).

**Verified — continuous raw capture + clean toggle-off:**
```
tmux pipe-pane -t t -O "cat >> /tmp/log"
# … input produced: piped-line-1<CR> piped-line-1<CR> piped-line-2<CR> piped-line-2<CR>  (raw, incl CRs and app echo)
tmux pipe-pane -t t        # no command => pipe closed; subsequent output NOT captured (verified count=0)
```
**Properties:** continuous, low-overhead, but it captures the **raw byte stream** (control chars, CRs, the app's own redraw escapes) — *not* a rendered grid. For a full-screen TUI this is the entire ANSI redraw firehose. Useful as a *durable transcript log* (mirror to a file so reattaching gets full history), poor as a "clean text" source. One pipe per pane only.

### 2.3 Control mode (`tmux -CC` / `-C`)

Control mode turns a tmux *client* into a structured protocol stream over stdout. Man/wiki:

- Start: `tmux -C` (canonical, for testing) or `tmux -CC` (for applications; sends `ESC P 1000 p` on entry, `%exit` + ST on exit).
- **Command results** are wrapped: `%begin <ts> <cmdnum> <flags>` … output … `%end`/`%error <ts> <cmdnum> <flags>`. The ts+cmdnum on `%begin` match the closing `%end`/`%error` — lets you correlate each command's output unambiguously.
- **`%output %<paneid> <data>`** — pane produced output. **Data is escaped: bytes < ASCII 32 and `\` are replaced by their octal form** (e.g. CR LF → `\015\012`, `\` → `\134`).
- Async notifications: `%window-add @id`, `%window-close @id`, `%unlinked-window-add`, `%window-renamed @id name`, `%session-changed $id name`, `%client-session-changed`, `%session-window-changed $id @id`, `%sessions-changed`, `%layout-change`, `%pane-mode-changed %id`, `%continue`/`%pause %id` (flow control), `%exit [reason]`.
- **Flow control:** `refresh-client -f pause-after=<secs>`; a slow consumer gets `%pause %<pane>`; resume with `refresh-client -A '%<pane>:continue'`. Prevents a chatty pane from unbounded buffering.
- **`refresh-client -f no-output`**: suppress `%output` entirely (events-only client).
- **Format subscriptions:** `refresh-client -B name:type:format` → `%subscription-changed` pushes computed format values (per pane `%*`, per window `@*`, etc.), at most once/sec. Lets the daemon get *pushed* state (e.g. a subscription on `#{pane_dead}`/`#{window_activity}`) instead of polling.

**Verified — live structured stream from a real `-C` client:**
```
%begin 1781012955 282 1
PANE=%0
%end 1781012955 282 1
%output %0 output-from-pane-12345
%window-renamed @0 cat
%output %0 \015\012output-from-pane-12345\015\012
%exit
```
→ command output is fenced by matching `%begin/%end` (cmdnum 282); pane output is attributed to `%0` and octal-escaped; async `%window-renamed` is interleaved cleanly.

**Verified — `no-output` flag:**
```
( printf 'refresh-client -f no-output\n'; sleep 1.5; printf '\n' ) | tmux -C attach -t t
```
→ `%output` count = **0**, while `%window-add @1` and other async notifications were **still delivered** (4 events). Confirms a control-mode client can be an *events-only* feed.

**Verified — control mode on a constantly-redrawing curses TUI:** `%output` carried the **full raw ANSI**: alternate-screen enter `\033[?1049h`, scroll-region `\033[1;15r`, cursor moves `\033[2;1H`, SGR colors, etc. (22 `%output` events in ~2s for a slow spinner). i.e. control mode is *complete and lossless* but delivers raw escapes you must run through a VT parser to recover clean text.

### 2.4 Which is best?

| Need | Best tool |
|---|---|
| Clean rendered text now (review, diff, "what's on screen") | `capture-pane -p -J` |
| Full lossless transcript / live deltas, pane-attributed, real-time | control-mode `%output` (parse ANSI) **or** `pipe-pane -O` to a file |
| Structured lifecycle events (pane/window add/close/death, layout) | control-mode async notifications (`no-output`) |
| Pushed state (dead flag, activity ts) without polling | control-mode `refresh-client -B` subscriptions |

**For this daemon:** combine them. Control-mode events-only client for *liveness/structure*; `capture-pane` for *content snapshots & diffs*; optional `pipe-pane`→file for a durable raw transcript that survives daemon restarts. (See §6 for why not control-mode `%output` as the *sole* content source.)

---

## 3. SERVER / SESSION model for the daemon

### 3.1 Private server

Run the daemon's own tmux server on a dedicated socket so it never collides with the user's interactive tmux:
```
tmux -L orcd new-session -d -s <project> -x <W> -y <H> '<agent-cli>'
```
`-L <name>` selects a socket under the tmux tmpdir; `-S <path>` selects an explicit socket path. All `tmux …` commands the daemon issues must carry the same `-L/-S`.

### 3.2 Mapping agents → panes/windows + per-pane metadata

Store agent identity as **pane user-options** (`@…`). Man page: *"tmux also supports user options which are prefixed with '@' … set to any string"*, set per-pane with `set -p`.

**Verified — metadata set, queried, and survives into the dead state:**
```
tmux set -p -t <pane> @orc_agent 'claude'
tmux set -p -t <pane> @orc_bead  'bd-001'
tmux set -p -t <pane> @orc_role  'engineer'
```
One whole-server query rebuilds the model (also used for restart, §5):
```
tmux -L orcd list-panes -a -F \
 '#{session_name}|#{window_id}|#{pane_id}|pid=#{pane_pid}|dead=#{pane_dead}|st=#{pane_dead_status}|alt=#{alternate_on}|role=#{@orc_role}|agent=#{@orc_agent}|bead=#{@orc_bead}'
# proj1|@0|%0|pid=98820|dead=0|st=|alt=0|role=engineer|agent=claude|bead=bd-001
# proj1|@1|%1|pid=98825|dead=0|st=|alt=0|role=|agent=claude|bead=bd-002
```
**Always key on IDs (`$session`, `@window`, `%pane`), never names/indexes** — the control-mode wiki: *"Using session, window and pane IDs rather than names or indexes is strongly recommended because they are unambiguous."* (Names can be auto-renamed by the app, as `%window-renamed @1 Python` showed.)

### 3.3 Detecting pane death

Man page: `remain-on-exit [on | off | failed]` — *"A pane with this flag set is not destroyed when the program running in it exits. If set to failed, then only when the program exit status is not zero. The pane may be reactivated with the respawn-pane command."* Variables: `pane_dead` (1 if dead), `pane_dead_status` (exit status), `pane_dead_signal`, `pane_dead_time`.

**Verified — exact exit code captured, metadata retained, capture still works:**
```
tmux set -p -t t remain-on-exit on
# program does: exit 7
tmux display -p -t t 'dead=#{pane_dead} status=#{pane_dead_status} agent=#{@orc_agent}'
# dead=1 status=7 agent=claude-1
tmux capture-pane -p -t t   # => "Pane is dead (status 7, …)" banner appended; prior content preserved
```

**Verified — `pane-died` hook fires with full format expansion:**
```
tmux set -g remain-on-exit on
tmux set-hook -g pane-died "run-shell 'echo DIED pane=#{pane_id} status=#{pane_dead_status} >> /tmp/mark'"
# program exits 42  =>  /tmp/mark contains:  DIED pane=%1 status=42
```
Use `remain-on-exit on` + the `pane-died` hook to get a **push** death signal carrying the pane id and exit status straight to a daemon handler (`run-shell` could `nc`/write to the daemon's control socket). `respawn-pane -k` can restart a crashed agent in place. Distinguish `pane-died` (program exited, pane retained because of remain-on-exit) from `pane-exited` (program exited).

### 3.4 wait-for, hooks, alerts

- **`wait-for [-L|-S|-U] channel`** — cross-process rendezvous: a client blocks on `wait-for chan` until another process runs `wait-for -S chan` (or `-L`/`-U` lock/unlock). Useful to make a `run-shell` step block the daemon until a condition, or to serialize critical sections.
- **`alert-bell` hook** verified firing: an agent that emits `\a` (BEL) — many CLIs ring the bell when they finish/need attention — triggers `alert-bell` (with `monitor-bell on`). Verified: `BELL win=@1`. This is a cheap "agent wants attention" signal. `alert-activity` / `alert-silence` (with `monitor-activity` / `monitor-silence`) similarly fire on any output / on N seconds of silence — directly usable as working/idle signals.
- Hooks are global or scoped; `run-shell` actions expand FORMATS, so the handler receives `#{pane_id}` etc.

---

## 4. ANSI / TUI noise — getting clean text from a full-screen redrawing app

### 4.1 Does `capture-pane -p` give usable content for a full-screen TUI? — YES.

**Verified** against a curses app that uses the alternate screen and redraws a spinner + multi-line "assistant" text every 250ms. Mid-redraw:
```
tmux display -p -t t 'alt=#{alternate_on}'      # alt=1   (alternate screen detected)
tmux capture-pane -p -t t
```
returned exactly the rendered grid, clean, no escapes:
```
=== ORC TUI DEMO (alternate screen) ===

tick 1  spinner /

Assistant: here is a multi-line answer
  - point one
  - point two

> _ (input box)
```
With `-e` the only escapes present were a leading SGR color run (`^[[37m^[[40m`) — i.e. tmux already collapsed all the cursor-move/redraw churn into a final rendered screen. **`capture-pane` is the right way to get clean TUI text;** you do *not* need to parse the raw ANSI yourself for snapshots.

### 4.2 The alternate-screen / no-scrollback limitation (important)

`-a` man note: *"the alternate screen is used, and the history is not accessible."* A full-screen TUI runs on the alternate screen, which **has no scrollback** — verified: `capture-pane -S -` on the alt screen returned only the visible viewport (6 non-empty lines), not a long transcript. So for a full-screen agent TUI, **`capture-pane` only ever yields the current viewport**, never the full conversation history. To reconstruct the full transcript you must either (a) parse the control-mode/`pipe-pane` raw stream through a VT emulator, or (b) read the agent's own session/log files (Claude `~/.claude/projects/…`), as battyterm does. `#{alternate_on}` reliably tells you which regime a pane is in.

### 4.3 Fix the pane size deterministically — YES.

Create panes at a fixed size (`new-session -x W -y H`, or `resize-window`/`resize-pane -x/-y`) and keep `window-size` manual so the agent's layout doesn't reflow when a human attaches/detaches a viewing client. Deterministic geometry makes capture diffs stable and avoids SIGWINCH-driven full redraws that would otherwise look like "new output". `aggressive-resize off` for interactive panes.

### 4.4 Diffing successive captures for "new output"

Because `capture-pane -p -J` yields a stable rendered grid at fixed size, **hashing the capture and comparing across polls** is a robust "did anything change" signal (battyterm independently uses exactly this: *"Hash the captured pane content. If the hash hasn't changed across multiple poll cycles, the agent is probably idle."*). Spinners defeat naive hashing — strip/normalize known spinner glyphs (`|/-\`, braille dots) and volatile regions (status line, clock) before hashing, or diff only the content region above the input box.

---

## 5. ROBUSTNESS

### 5.1 hung vs idle vs working

Layered signals (most cheaply available first):
1. **Activity heartbeat:** `#{window_activity}` is a Unix-epoch timestamp updated on output. **Verified** it populates (`win_act=1781013103`; `#{t:window_activity}` renders human-readable). `now - window_activity` → seconds since last byte. (Per-window; combine with `monitor-activity`/`window_activity_flag`. `alert-silence` with `monitor-silence <secs>` pushes an event after N seconds of silence.)
2. **Content delta:** hash of `capture-pane -p -J` content region (§4.4). Changing = *working*; stable but recent activity = *streaming whitespace/spinner*; stable + no activity for T = *idle/awaiting input*; stable + a recognizable input-box/prompt = *waiting on user*.
3. **Hung vs idle disambiguation:** *idle* = settled at an input prompt (matches the agent's ready-prompt pattern). *Hung* = no activity AND not at a ready prompt AND not dead, past a timeout. *Working* = activity within the last few seconds or changing content.
4. **Dead:** `#{pane_dead}` / `pane-died` hook (§3.3).
5. **Bell / attention:** `alert-bell` (§3.4).

### 5.2 Surviving daemon restarts (tmux outlives the daemon)

The tmux **server is a separate process** that owns every agent's PTY and keeps it running whether or not the daemon (a *client*/controller) is alive. **Verified:** after simulating a restart (the daemon just re-runs queries), panes were still live and writable — `send-keys` after "restart" landed (`still-alive-after-restart` appeared). Re-discovery is a single query (§3.2): `list-panes -a -F` reconstructs sessions/windows/panes/pids/dead-state/`@orc_*` metadata. Because identity lives in pane user-options (not daemon memory), the model is fully rebuildable from the server. Detaching/attaching a control-mode client does **not** disturb panes (control mode `%exit` just ends that client; with `wait-exit` you can flush cleanly).

Make the daemon **idempotent on startup**: enumerate panes → match `@orc_*` to known agents → reattach control-mode client and resume capture/diff loops. Optionally persist a durable transcript via `pipe-pane -O <pane> 'cat >> <project>/<agent>.log'` so reconnecting recovers content emitted while the daemon was down (control-mode `%output` *is not buffered* for a disconnected client — capture loss is real without a file mirror).

### 5.3 Reconnection / capture loss

- Control-mode `%output` is live-only; if no control client is attached, those deltas are gone. Mitigate with `pipe-pane`→file (durable) and/or rely on `capture-pane` (always reflects current screen) + agent log files for history.
- Flow control (`pause-after` / `%pause` / `refresh-client -A …:continue`) prevents a runaway pane from OOM-ing the control client; the daemon resumes when caught up.
- Version-probe at startup (battyterm pattern): `pipe-pane` ≥ 3.1, `pipe-pane -o` ≥ 3.2; `refresh-client -B` subscriptions ≥ 3.2; control-mode flow control ≥ 3.2. Degrade gracefully.

---

## 6. RECOMMENDATION: tmux vs raw PTY lib vs control-mode client lib

### Option A — tmux as multiplexer (RECOMMENDED)

The daemon shells out to / drives a private tmux server. tmux owns every PTY.

**Pros**
- **Persistence & decoupling for free:** the server outlives the daemon; agents survive daemon crashes/upgrades (verified §5.2). This is the single biggest win for "keep all agents alive."
- **Rendered text for free:** `capture-pane` gives clean TUI snapshots without writing a VT emulator (verified §4.1) — huge, since Claude Code is a full-screen redrawing TUI.
- **Robust death/idle primitives:** `pane_dead`/`pane_dead_status`, `pane-died`/`alert-bell`/`alert-silence` hooks, `window_activity` (all verified).
- **Human can attach** the same session in a real terminal to watch/intervene — invaluable for an agent supervisor.
- **Structured event/control plane** via control mode (verified) + format subscriptions for push state.
- Mature, battle-tested, present on every dev box; prior art exists (battyterm tmux-native supervisor; iTerm2's `-CC` integration).

**Cons**
- Out-of-process dependency (must be installed; version-probe). Mitigated: ubiquitous, and you control the socket.
- No scrollback on the alternate screen (§4.2) → full transcript needs `pipe-pane`/log-file or agent logs.
- `%output` is raw ANSI (need a parser) *if* you choose it for content; avoided by using `capture-pane` for content.
- Per-command process spawn (~1–5ms); fine at multi-second poll cadence, but a control-mode persistent client is better for high-rate events.

### Option B — direct PTY supervisor (portable-pty / node-pty / creack-pty)

The daemon opens one PTY per agent itself.

**Pros:** no external dependency; full control of bytes; cross-platform incl. Windows ConPTY (portable-pty is part of wezterm).

**Cons (decisive against, for this use case):** portable-pty *"explicitly omits session persistence across process exit, detach/reattach, built-in multiplexing or layout, or scrollback; raw output requires manual parsing."* That means **you must build yourself**: a detached daemon that holds the PTYs (so agents survive restarts — the very property tmux gives free), a transcript log/mirror, *and a full VT100/ANSI terminal emulator* to turn the alternate-screen redraw stream into clean text for a TUI like Claude Code. That emulator is the hard, bug-prone part tmux already solved. You'd essentially re-implement a chunk of tmux. The "~300-line mini-supervisor + Unix-socket + log mirror" pattern reported in the wild gets persistence but still leaves you owning ANSI parsing and state detection.

### Option C — control-mode client library (libtmux / tmux-CC client)

Use tmux but talk control-mode protocol from a library instead of shelling out.

**Pros:** structured, persistent, single connection, push events + subscriptions; best for the *event/liveness plane*. **Cons:** still raw-ANSI `%output` for content (same emulator problem if used as sole content source); libtmux specifically wraps the CLI (so it's Option A under the hood, just ergonomics).

### Verdict

**Adopt Option A (tmux), structured as a hybrid:**
- **Content plane:** `capture-pane -p -J` on fixed-size panes; hash/diff for deltas (§4). Optional durable transcript via `pipe-pane -O`→per-agent log file.
- **Control/event plane:** one persistent **control-mode client** (`tmux -CC`, `refresh-client -f no-output`) per server for async notifications (window/pane add/close, layout) + `refresh-client -B` subscriptions on `#{pane_dead}` / `#{window_activity}`; plus `pane-died`/`alert-bell` **hooks** that notify the daemon out-of-band.
- **Write plane:** `load-buffer` + `paste-buffer -p` (bracketed) + separate `send-keys Enter` (§1.4), using named per-agent buffers.
- **Identity/state:** `@orc_*` pane user-options; rediscover with `list-panes -a -F` on restart.
- Build the thin Rust wrapper over the tmux CLI (typed command builders + a control-mode line parser for the `%`-notifications). Do **not** hand-roll PTY+VT emulation (Option B) unless/until Windows-native support without tmux becomes a hard requirement.

Take from Option B only the *idea* of a per-agent durable log file (we get it via `pipe-pane`), and from Option C the *idea* of a persistent structured client (we get it via `-CC`).

---

## Appendix — verified command cheat-sheet

```bash
# server
tmux -L orcd new-session -d -s <proj> -x 200 -y 50 '<agent-cli>'
tmux -L orcd set -p -t <pane> @orc_agent claude
tmux -L orcd set -g remain-on-exit on
tmux -L orcd set-hook -g pane-died "run-shell 'notify-daemon DIED #{pane_id} #{pane_dead_status}'"

# write a prompt + submit (bracketed paste)
printf '%s' "$PROMPT" | tmux -L orcd load-buffer -b orc-$PANE -
tmux -L orcd paste-buffer -t <pane> -b orc-$PANE -d -p
tmux -L orcd send-keys   -t <pane> Enter

# read clean snapshot / with scrollback / with escapes
tmux -L orcd capture-pane -p -J -t <pane>
tmux -L orcd capture-pane -p -J -S -2000 -t <pane>
tmux -L orcd capture-pane -p -e -t <pane>

# durable raw transcript
tmux -L orcd pipe-pane -t <pane> -O 'cat >> <proj>/<agent>.log'
tmux -L orcd pipe-pane -t <pane>      # stop

# liveness / state
tmux -L orcd display -p -t <pane> 'dead=#{pane_dead} st=#{pane_dead_status} alt=#{alternate_on} act=#{window_activity}'
tmux -L orcd list-panes -a -F '#{session_name}|#{pane_id}|#{pane_dead}|#{@orc_agent}|#{@orc_bead}'   # restart rediscovery

# control-mode events-only client (parse the %-stream)
tmux -L orcd -CC attach -t <proj>     # then send: refresh-client -f no-output ; refresh-client -B '%*:%pane:#{pane_dead}'
```

## Citations

- tmux(1) man page (OpenBSD): https://man.openbsd.org/tmux.1
- tmux(1) man page (man7/Linux): https://www.man7.org/linux/man-pages/man1/tmux.1.html
- tmux Control Mode (official wiki): https://github.com/tmux/tmux/wiki/Control-Mode
- tmux send-keys / quoting edge cases: https://github.com/tmux/tmux/issues/1849 ; https://github.com/tmux/tmux/issues/1425
- bracketed-paste suppression when app hasn't requested it (tmux-git): https://www.mail-archive.com/tmux-git@googlegroups.com/msg02626.html
- "Building a tmux-native agent supervisor in Rust" (prior art: hash-diff idle detection, `pane_dead`, capability probe): https://dev.to/battyterm/building-a-tmux-native-agent-supervisor-in-rust-5hek
- portable-pty (what it does NOT provide — no persistence/detach/multiplex/scrollback; raw output): https://docs.rs/portable-pty ; https://lib.rs/crates/portable-pty
- iTerm2 tmux `-CC` integration (real-world control-mode consumer): https://iterm2.com/documentation-tmux-integration.html
- Local verification: tmux 3.6a on macOS arm64 (all `Verified` blocks above run on dedicated `-L` sockets).
```
