//! A thin, typed wrapper over the tmux CLI on a **private socket**.
//!
//! Each agent runs in its own tmux pane; identity lives in the event log, while pane `@orc_*`
//! user options are a durable, reconcilable cache (ADR-013). `remain-on-exit` keeps a crashed
//! agent's pane discoverable (`pane_dead = 1`) so a death is never mistaken for a live agent and the
//! boot reconcile can rebuild identity from pane metadata.
//!
//! Phase 0 uses one tmux session per agent (named by run id) — the minimal topology that proves the
//! launch → observe → reconcile loop; the product window/pane layout is Phase 4+.

use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{bail, Context, Result};

/// Field separator for `list-panes` formats (a value that never appears in our fields).
const FS: char = '\u{1f}';

static SOCKET_COUNTER: AtomicU64 = AtomicU64::new(0);

/// A handle to a tmux server bound to a private socket.
#[derive(Debug, Clone)]
pub struct TmuxServer {
    socket: String,
    width: u16,
    height: u16,
}

/// One pane as seen by `list-panes`, with its durable `@orc_*` identity cache.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PaneInfo {
    pub pane_id: String,
    pub pid: i64,
    pub dead: bool,
    pub run_id: Option<String>,
    pub role: Option<String>,
    pub harness: Option<String>,
}

impl TmuxServer {
    /// A server on an explicit socket name (no config file: `-f /dev/null`).
    pub fn with_socket(socket: impl Into<String>) -> Self {
        Self {
            socket: socket.into(),
            width: 120,
            height: 40,
        }
    }

    /// A server on a unique private socket — for an isolated test or daemon instance.
    pub fn ephemeral() -> Self {
        let n = SOCKET_COUNTER.fetch_add(1, Ordering::Relaxed);
        Self::with_socket(format!("orc-{}-{}", std::process::id(), n))
    }

    pub fn socket(&self) -> &str {
        &self.socket
    }

    fn cmd(&self) -> Command {
        let mut c = Command::new("tmux");
        c.args(["-L", &self.socket, "-f", "/dev/null"]);
        c
    }

    fn run(&self, args: &[&str]) -> Result<String> {
        let out = self
            .cmd()
            .args(args)
            .output()
            .with_context(|| format!("tmux {args:?} (is tmux installed?)"))?;
        if !out.status.success() {
            bail!(
                "tmux {:?} failed: {}",
                args,
                String::from_utf8_lossy(&out.stderr).trim()
            );
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    /// Run a tmux command feeding `stdin_data` to its stdin (for `load-buffer -`, which reads the
    /// buffer from stdin — no argv-length or shell-escaping limit on the prompt body).
    fn run_with_stdin(&self, args: &[&str], stdin_data: &[u8]) -> Result<()> {
        use std::io::Write as _;
        use std::process::Stdio;
        let mut child = self
            .cmd()
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .with_context(|| format!("tmux {args:?} (is tmux installed?)"))?;
        child
            .stdin
            .take()
            .context("tmux stdin")?
            .write_all(stdin_data)?;
        let out = child.wait_with_output()?;
        if !out.status.success() {
            bail!(
                "tmux {:?} failed: {}",
                args,
                String::from_utf8_lossy(&out.stderr).trim()
            );
        }
        Ok(())
    }

    /// Load `text` into a **named** paste buffer from stdin (`load-buffer -b <name> -`). The named
    /// buffer is per-pane so concurrent deliveries to different panes never collide on the anonymous
    /// buffer stack; stdin delivery imposes no argv/escaping limit on the prompt body.
    pub fn load_buffer(&self, name: &str, text: &str) -> Result<()> {
        self.run_with_stdin(&["load-buffer", "-b", name, "-"], text.as_bytes())
    }

    /// Bracketed-paste a named buffer into a pane (`paste-buffer -p -d`): with `-p` tmux wraps the
    /// block in paste markers **only if the app requested bracketed-paste mode** (2004), so the whole
    /// multi-line block is delivered atomically; `-d` deletes the buffer after. Submission is a
    /// separate keystroke — never bundled here.
    pub fn paste_buffer_bracketed(&self, pane_id: &str, name: &str) -> Result<()> {
        self.run(&["paste-buffer", "-p", "-d", "-b", name, "-t", pane_id])
            .map(|_| ())
    }

    /// Send a single key by name (e.g. `Enter`/`C-m`) — the explicit, separate submit keystroke.
    pub fn send_key(&self, pane_id: &str, key: &str) -> Result<()> {
        self.run(&["send-keys", "-t", pane_id, key]).map(|_| ())
    }

    /// The name of the holder session that keeps the server alive across agent deaths.
    const HOLDER: &'static str = "orc-holder";

    /// The holder session name — the target a control-mode client attaches to.
    pub fn holder_session() -> &'static str {
        Self::HOLDER
    }

    /// Whether this server currently has a running tmux process.
    pub fn is_running(&self) -> bool {
        self.cmd()
            .args(["has-session", "-t", Self::HOLDER])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    }

    /// Ensure the server is up with a persistent holder (so the server survives every agent dying)
    /// and `remain-on-exit` set globally **before** any agent can exit, so a death is always
    /// observable and reconcilable rather than vanishing.
    pub fn ensure_started(&self) -> Result<()> {
        if self.is_running() {
            return Ok(());
        }
        let w = self.width.to_string();
        let h = self.height.to_string();
        self.run(&[
            "new-session",
            "-d",
            "-s",
            Self::HOLDER,
            "-x",
            &w,
            "-y",
            &h,
            "--",
            "sleep",
            "2147483647",
        ])?;
        self.run(&["set-option", "-g", "remain-on-exit", "on"])?;
        Ok(())
    }

    /// Launch a program in a fresh pane (a window in the holder server), stamping the durable
    /// `@orc_*` identity cache. The interactive agent runs with `cwd` as its working directory (its
    /// git worktree). Returns the tmux `pane_id`.
    pub fn spawn_pane(
        &self,
        run_id: &str,
        role: &str,
        harness: &str,
        cwd: Option<&str>,
        program: &str,
        args: &[&str],
    ) -> Result<String> {
        self.ensure_started()?;
        let mut spawn = vec!["new-window", "-t", Self::HOLDER, "-P", "-F", "#{pane_id}"];
        if let Some(dir) = cwd {
            spawn.push("-c");
            spawn.push(dir);
        }
        spawn.push("--");
        spawn.push(program);
        spawn.extend_from_slice(args);
        let pane_id = self.run(&spawn)?.trim().to_owned();
        self.set_pane_opt(&pane_id, "@orc_run_id", run_id)?;
        self.set_pane_opt(&pane_id, "@orc_role", role)?;
        self.set_pane_opt(&pane_id, "@orc_harness", harness)?;
        Ok(pane_id)
    }

    /// The pane's current working directory (`#{pane_current_path}`) — proves an interactive agent was
    /// launched in its worktree.
    pub fn pane_current_path(&self, pane_id: &str) -> Result<String> {
        Ok(self
            .run(&[
                "display-message",
                "-p",
                "-t",
                pane_id,
                "#{pane_current_path}",
            ])?
            .trim()
            .to_owned())
    }

    /// The pane window's last-activity epoch (`#{window_activity}`, seconds) — the watchdog heartbeat
    /// source. Advances when the pane produces output.
    pub fn window_activity(&self, pane_id: &str) -> Result<u64> {
        let v = self.run(&["display-message", "-p", "-t", pane_id, "#{window_activity}"])?;
        Ok(v.trim().parse().unwrap_or(0))
    }

    pub fn set_pane_opt(&self, pane_id: &str, name: &str, value: &str) -> Result<()> {
        self.run(&["set-option", "-p", "-t", pane_id, name, value])
            .map(|_| ())
    }

    pub fn get_pane_opt(&self, pane_id: &str, name: &str) -> Result<Option<String>> {
        let v = self.run(&["show-options", "-p", "-v", "-t", pane_id, name])?;
        let v = v.trim();
        Ok((!v.is_empty()).then(|| v.to_owned()))
    }

    /// Every pane across the server, with its identity cache — the reconcile substrate.
    pub fn list_panes(&self) -> Result<Vec<PaneInfo>> {
        let fmt = format!(
            "#{{pane_id}}{FS}#{{pane_pid}}{FS}#{{pane_dead}}{FS}#{{@orc_run_id}}{FS}#{{@orc_role}}{FS}#{{@orc_harness}}"
        );
        let out = self.run(&["list-panes", "-a", "-F", &fmt])?;
        let mut panes = Vec::new();
        for line in out.lines().filter(|l| !l.trim().is_empty()) {
            let f: Vec<&str> = line.split(FS).collect();
            if f.len() < 6 {
                continue;
            }
            let opt = |s: &str| (!s.is_empty()).then(|| s.to_owned());
            panes.push(PaneInfo {
                pane_id: f[0].to_owned(),
                pid: f[1].parse().unwrap_or(-1),
                dead: f[2] == "1",
                run_id: opt(f[3]),
                role: opt(f[4]),
                harness: opt(f[5]),
            });
        }
        Ok(panes)
    }

    /// Only the agent panes (those carrying an `@orc_run_id`), excluding the holder — the set the
    /// boot reconcile rebuilds.
    pub fn agent_panes(&self) -> Result<Vec<PaneInfo>> {
        Ok(self
            .list_panes()?
            .into_iter()
            .filter(|p| p.run_id.is_some())
            .collect())
    }

    /// The pane for a run id, rediscovered from its durable metadata (the boot reconcile path).
    pub fn find_pane_by_run(&self, run_id: &str) -> Result<Option<PaneInfo>> {
        Ok(self
            .list_panes()?
            .into_iter()
            .find(|p| p.run_id.as_deref() == Some(run_id)))
    }

    /// Capture the pane's current visible content (wrapped lines joined).
    pub fn capture_pane(&self, pane_id: &str) -> Result<String> {
        self.run(&["capture-pane", "-p", "-J", "-t", pane_id])
    }

    /// Open a durable `pipe-pane` log at the pane: mirror the pane's raw output (`-O`) by appending to
    /// `log_path`, so nothing is lost while the daemon is down (gap recovery on reconnect). Opened at
    /// pane birth.
    pub fn pipe_pane_to(&self, pane_id: &str, log_path: &str) -> Result<()> {
        // The log path is interpolated into a shell command; single-quote it against spaces.
        let cmd = format!("cat >> '{}'", log_path.replace('\'', r"'\''"));
        self.run(&["pipe-pane", "-O", "-t", pane_id, &cmd])
            .map(|_| ())
    }

    /// Close the pane's pipe (no shell-command argument toggles it off).
    pub fn pipe_pane_off(&self, pane_id: &str) -> Result<()> {
        self.run(&["pipe-pane", "-t", pane_id]).map(|_| ())
    }

    /// Send literal text (no Enter) — the keystroke route the human and daemon share.
    pub fn send_text(&self, pane_id: &str, text: &str) -> Result<()> {
        self.run(&["send-keys", "-t", pane_id, "-l", "--", text])
            .map(|_| ())
    }

    /// Press Enter as a separate keystroke (never bundled with the text, so a half-typed line can't
    /// submit a destructive default).
    pub fn send_enter(&self, pane_id: &str) -> Result<()> {
        self.run(&["send-keys", "-t", pane_id, "Enter"]).map(|_| ())
    }

    pub fn pane_is_dead(&self, pane_id: &str) -> Result<bool> {
        Ok(self
            .list_panes()?
            .iter()
            .find(|p| p.pane_id == pane_id)
            .map(|p| p.dead)
            .unwrap_or(true))
    }

    /// Whether the pane still exists at all (alive or `remain-on-exit` dead). False once it is gone.
    pub fn has_pane(&self, pane_id: &str) -> Result<bool> {
        Ok(self.list_panes()?.iter().any(|p| p.pane_id == pane_id))
    }

    /// The exit status of a dead pane (`#{pane_dead_status}`); 0 if the pane is still alive.
    pub fn pane_dead_status(&self, pane_id: &str) -> Result<i32> {
        let v = self.run(&[
            "display-message",
            "-p",
            "-t",
            pane_id,
            "#{pane_dead_status}",
        ])?;
        Ok(v.trim().parse().unwrap_or(0))
    }

    /// The full [`PaneInfo`] (identity cache included) for a pane id.
    pub fn pane_info(&self, pane_id: &str) -> Result<Option<PaneInfo>> {
        Ok(self
            .list_panes()?
            .into_iter()
            .find(|p| p.pane_id == pane_id))
    }

    pub fn kill_pane(&self, pane_id: &str) -> Result<()> {
        self.run(&["kill-pane", "-t", pane_id]).map(|_| ())
    }

    /// Stop the whole server (idempotent — ignores "no server" errors).
    pub fn kill_server(&self) {
        let _ = self.cmd().args(["kill-server"]).output();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A test server that always reaps itself.
    struct Guard(TmuxServer);
    impl Drop for Guard {
        fn drop(&mut self) {
            self.0.kill_server();
        }
    }

    fn server() -> Guard {
        Guard(TmuxServer::ephemeral())
    }

    #[test]
    fn spawn_sets_identity_cache_and_reconciles() {
        let g = server();
        let s = &g.0;
        let pane = s
            .spawn_pane("run-xyz", "engineer", "fake", None, "sleep", &["30"])
            .unwrap();

        // The pane is discoverable and carries its durable identity.
        let found = s
            .find_pane_by_run("run-xyz")
            .unwrap()
            .expect("pane reconciled by run id");
        assert_eq!(found.pane_id, pane);
        assert_eq!(found.role.as_deref(), Some("engineer"));
        assert_eq!(found.harness.as_deref(), Some("fake"));
        assert!(!found.dead);

        assert_eq!(
            s.get_pane_opt(&pane, "@orc_run_id").unwrap().as_deref(),
            Some("run-xyz")
        );
    }

    #[test]
    fn dead_pane_remains_discoverable() {
        let g = server();
        let s = &g.0;
        // A program that exits immediately; remain-on-exit keeps the pane.
        let pane = s
            .spawn_pane("run-dead", "engineer", "fake", None, "true", &[])
            .unwrap();
        // Poll until tmux marks it dead (no sleeps — bounded spin).
        let mut dead = false;
        for _ in 0..200 {
            if s.pane_is_dead(&pane).unwrap() {
                dead = true;
                break;
            }
            std::thread::yield_now();
        }
        assert!(dead, "exited pane should be observable as dead, not vanish");
        // Still reconcilable by its run id even though dead.
        assert!(s.find_pane_by_run("run-dead").unwrap().is_some());
    }
}
