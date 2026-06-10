//! The tmux **control-mode** client (§5.5) — a single persistent `tmux -C` client per server that
//! turns pane output and lifecycle into a **lossless, asynchronous** event stream, with **flow
//! control** so a chatty fleet can neither overwhelm the daemon nor drop output.
//!
//! `%output` carries every byte a pane produces (octal-escaped), `%window-add`/`%window-close` carry
//! structure, and `%pause`/`%continue` carry backpressure: a pane that outruns the consumer is paused
//! (`refresh-client -f pause-after=…`) and resumed once caught up (`refresh-client -A '%pane:continue'`).
//! `capture_pane` remains the signature-matching source and the durable `pipe-pane` log the
//! gap-recovery source; this channel is the live, lossless delta.

use std::process::Stdio;

use anyhow::{Context, Result};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::{Child, ChildStdin, Command};
use tokio::sync::mpsc;

/// A structured control-mode notification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ControlEvent {
    /// Raw output a pane produced (de-escaped to bytes) — lossless, real-time, pane-attributed.
    Output { pane: String, data: Vec<u8> },
    /// A new window/pane appeared.
    WindowAdd { window: String },
    /// A window/pane closed.
    WindowClose { window: String },
    /// Flow control: this pane was paused because the consumer fell behind (backpressure engaged).
    Paused { pane: String },
    /// Flow control: this pane resumed.
    Continued { pane: String },
    /// The control client exited.
    Exit,
}

/// A persistent control-mode client over a tmux server.
pub struct ControlClient {
    child: Child,
    stdin: ChildStdin,
    rx: mpsc::Receiver<ControlEvent>,
}

impl ControlClient {
    /// Attach a control-mode client to `session` on `socket`. A background task parses the `%`-stream
    /// into [`ControlEvent`]s on a bounded channel (itself a backpressure point).
    pub async fn attach(socket: &str, session: &str) -> Result<ControlClient> {
        let mut child = Command::new("tmux")
            .args([
                "-L",
                socket,
                "-f",
                "/dev/null",
                "-C",
                "attach",
                "-t",
                session,
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .context("spawn tmux -C control client")?;
        let stdout = child.stdout.take().context("control client stdout")?;
        let stdin = child.stdin.take().context("control client stdin")?;

        let (tx, rx) = mpsc::channel(1024);
        tokio::spawn(async move {
            let mut lines = BufReader::new(stdout).lines();
            while let Ok(Some(line)) = lines.next_line().await {
                if let Some(ev) = parse_line(&line) {
                    let exit = ev == ControlEvent::Exit;
                    if tx.send(ev).await.is_err() || exit {
                        break;
                    }
                }
            }
            let _ = tx.send(ControlEvent::Exit).await;
        });

        Ok(ControlClient { child, stdin, rx })
    }

    /// Receive the next control event (awaits one).
    pub async fn recv(&mut self) -> Option<ControlEvent> {
        self.rx.recv().await
    }

    /// Try to receive a buffered event without awaiting.
    pub fn try_recv(&mut self) -> Option<ControlEvent> {
        self.rx.try_recv().ok()
    }

    /// Enable flow control: pause any pane whose output the consumer has not drained within `secs`
    /// seconds (a paused pane buffers in tmux rather than flooding the client). The supervisor resumes
    /// it via [`Self::resume`] once caught up — so output is throttled, never dropped.
    pub async fn pause_after(&mut self, secs: u32) -> Result<()> {
        self.send(&format!("refresh-client -f pause-after={secs}"))
            .await
    }

    /// Resume a paused pane once the consumer has caught up.
    pub async fn resume(&mut self, pane: &str) -> Result<()> {
        self.send(&format!("refresh-client -A '{pane}:continue'"))
            .await
    }

    async fn send(&mut self, cmd: &str) -> Result<()> {
        self.stdin.write_all(cmd.as_bytes()).await?;
        self.stdin.write_all(b"\n").await?;
        self.stdin.flush().await?;
        Ok(())
    }

    /// Detach the control client.
    pub async fn detach(mut self) {
        let _ = self.child.start_kill();
        let _ = self.child.wait().await;
    }
}

/// Parse one control-mode line into an event, or `None` for lines we don't model (`%begin`/`%end`,
/// layout changes, renames, …).
fn parse_line(line: &str) -> Option<ControlEvent> {
    if let Some(rest) = line.strip_prefix("%output ") {
        let (pane, data) = rest.split_once(' ')?;
        return Some(ControlEvent::Output {
            pane: pane.to_string(),
            data: unescape_octal(data),
        });
    }
    // With flow control enabled, tmux delivers output as `%extended-output %<pane> <age> : <data>`.
    if let Some(rest) = line.strip_prefix("%extended-output ") {
        let (pane, remainder) = rest.split_once(' ')?;
        let data = remainder
            .split_once(" : ")
            .map(|(_age, d)| d)
            .unwrap_or(remainder);
        return Some(ControlEvent::Output {
            pane: pane.to_string(),
            data: unescape_octal(data),
        });
    }
    if let Some(w) = line.strip_prefix("%window-add ") {
        return Some(ControlEvent::WindowAdd {
            window: w.trim().to_string(),
        });
    }
    if let Some(w) = line.strip_prefix("%window-close ") {
        return Some(ControlEvent::WindowClose {
            window: w.split_whitespace().next()?.to_string(),
        });
    }
    if let Some(p) = line.strip_prefix("%pause ") {
        return Some(ControlEvent::Paused {
            pane: p.trim().to_string(),
        });
    }
    if let Some(p) = line.strip_prefix("%continue ") {
        return Some(ControlEvent::Continued {
            pane: p.trim().to_string(),
        });
    }
    if line.starts_with("%exit") {
        return Some(ControlEvent::Exit);
    }
    None
}

/// De-escape tmux control-mode `%output` data: bytes `< 0x20` and `\` are emitted as `\nnn` (octal).
fn unescape_octal(s: &str) -> Vec<u8> {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' && i + 3 < b.len() + 1 && i + 4 <= b.len() {
            let oct = &s[i + 1..i + 4];
            if oct.bytes().all(|c| (b'0'..=b'7').contains(&c)) {
                if let Ok(n) = u8::from_str_radix(oct, 8) {
                    out.push(n);
                    i += 4;
                    continue;
                }
            }
        }
        out.push(b[i]);
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_output_with_octal_escapes() {
        // %output %0 \015\012hello → CR LF "hello"
        let ev = parse_line(r"%output %0 \015\012hello").unwrap();
        assert_eq!(
            ev,
            ControlEvent::Output {
                pane: "%0".into(),
                data: b"\r\nhello".to_vec()
            }
        );
    }

    #[test]
    fn parses_extended_output_under_flow_control() {
        // Flow control switches output to %extended-output %<pane> <age> : <data>.
        let ev = parse_line(r"%extended-output %1 0 : \015\012hi").unwrap();
        assert_eq!(
            ev,
            ControlEvent::Output {
                pane: "%1".into(),
                data: b"\r\nhi".to_vec()
            }
        );
    }

    #[test]
    fn parses_lifecycle_and_flow_control() {
        assert_eq!(
            parse_line("%window-add @3"),
            Some(ControlEvent::WindowAdd {
                window: "@3".into()
            })
        );
        assert_eq!(
            parse_line("%pause %2"),
            Some(ControlEvent::Paused { pane: "%2".into() })
        );
        assert_eq!(
            parse_line("%continue %2"),
            Some(ControlEvent::Continued { pane: "%2".into() })
        );
        assert_eq!(parse_line("%exit"), Some(ControlEvent::Exit));
        // Unmodeled lines are ignored, never mis-parsed.
        assert_eq!(parse_line("%begin 123 1 1"), None);
        assert_eq!(parse_line("%layout-change @0 ..."), None);
    }

    #[test]
    fn unescapes_a_literal_backslash() {
        // '\' itself is escaped as \134.
        assert_eq!(unescape_octal(r"a\134b"), b"a\\b".to_vec());
    }
}
