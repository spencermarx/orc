//! The correctness-first **write path** (§6).
//!
//! A prompt is delivered by loading it into the pane's **named** buffer from stdin (`load-buffer -`,
//! no argv/escaping limit), bracketed-pasting it (`paste-buffer -p`, atomic block), then submitting
//! with a **separate** keystroke — only after a **readiness** check (no fixed sleep). All writes to a
//! pane serialize through a **single-writer queue** (the daemon and the human composer share one
//! PTY), and deliveries to different panes use distinct named buffers so they never collide.
//!
//! Permission/menu prompts are answered via the harness's **recorded grammar**, the result verified
//! against the resulting pane state. Anything outside the recorded grammar **fails safe to a human** —
//! never a blind Enter that could select a destructive default.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use anyhow::{bail, Result};
use orc_protocol::domain::{AwaitingKind, PromptAnswer};

use crate::adapter::HarnessAdapter;
use crate::tmux::TmuxServer;

/// The poll granularity for readiness/verification — a frame-stability interval, not a timing sleep.
const POLL: Duration = Duration::from_millis(10);

/// The per-pane named buffer (distinct per pane → no collision on tmux's anonymous buffer stack).
pub fn buffer_name(pane_id: &str) -> String {
    format!("orc-{}", pane_id.trim_start_matches('%'))
}

/// Poll `cond` until true or `timeout` elapses (no fixed delivery sleep — returns as soon as ready).
fn poll(cond: impl Fn() -> bool, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    loop {
        if cond() {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(POLL);
    }
}

/// Deliver a prompt to a ready pane: readiness-gate → named-buffer load (stdin) → bracketed paste →
/// separate submit. The submit key is never bundled with the text, so a partially-arrived line cannot
/// submit early.
pub fn deliver_prompt(
    server: &TmuxServer,
    pane_id: &str,
    text: &str,
    submit_key: &str,
    ready: impl Fn() -> bool,
    timeout: Duration,
) -> Result<()> {
    if !poll(ready, timeout) {
        bail!("write: pane {pane_id} not ready for delivery within {timeout:?}");
    }
    let buffer = buffer_name(pane_id);
    server.load_buffer(&buffer, text)?;
    server.paste_buffer_bracketed(pane_id, &buffer)?;
    server.send_key(pane_id, submit_key)
}

/// A per-pane single-writer queue. Acquiring a pane's lock serializes all writers (daemon + human) so
/// keystrokes can never interleave on one PTY; different panes hold different locks (full parallelism).
#[derive(Default)]
pub struct WriteQueue {
    locks: Mutex<HashMap<String, Arc<Mutex<()>>>>,
}

impl WriteQueue {
    pub fn new() -> Self {
        Self::default()
    }

    fn pane_lock(&self, pane_id: &str) -> Arc<Mutex<()>> {
        self.locks
            .lock()
            .unwrap()
            .entry(pane_id.to_string())
            .or_default()
            .clone()
    }

    /// Deliver under the pane's single-writer lock — one writer touches the PTY at a time.
    pub fn deliver(
        &self,
        server: &TmuxServer,
        pane_id: &str,
        text: &str,
        submit_key: &str,
        ready: impl Fn() -> bool,
        timeout: Duration,
    ) -> Result<()> {
        let lock = self.pane_lock(pane_id);
        let _guard = lock.lock().unwrap();
        deliver_prompt(server, pane_id, text, submit_key, ready, timeout)
    }
}

/// The disposition of answering a prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnswerOutcome {
    /// Answered via the recorded grammar and verified against the resulting pane state.
    Verified,
    /// The recorded keys were sent but the expected post-answer signature did not appear.
    Unverified,
    /// No recorded grammar covers this prompt — surfaced to a human; **no key was pressed**.
    FailSafe,
}

/// Answer a permission/question/menu prompt via the harness's recorded grammar, verifying the result.
/// Fails safe (no keystroke) for anything outside the recorded grammar — never a blind Enter.
pub fn answer_prompt(
    server: &TmuxServer,
    adapter: &dyn HarnessAdapter,
    pane_id: &str,
    kind: AwaitingKind,
    answer: &PromptAnswer,
    verify_timeout: Duration,
) -> Result<AnswerOutcome> {
    let Some(keys) = adapter.answer_keys(kind, answer) else {
        // Outside the recorded grammar → fail safe to a human; press nothing.
        return Ok(AnswerOutcome::FailSafe);
    };
    for key in &keys {
        if is_key_name(key) {
            server.send_key(pane_id, key)?;
        } else {
            server.send_text(pane_id, key)?;
        }
    }
    // Verify against the resulting pane state using the recorded post-answer signature.
    let resolved = adapter
        .grammar(kind)
        .and_then(|g| g.rule_for(answer))
        .map(|r| r.resolved_signature.clone())
        .unwrap_or_default();
    if resolved.is_empty() {
        return Ok(AnswerOutcome::Unverified);
    }
    let verified = poll(
        || {
            server
                .capture_pane(pane_id)
                .map(|f| f.contains(&resolved))
                .unwrap_or(false)
        },
        verify_timeout,
    );
    Ok(if verified {
        AnswerOutcome::Verified
    } else {
        AnswerOutcome::Unverified
    })
}

/// Whether a grammar key is a tmux **key name** (sent without `-l`) vs literal text (sent with `-l`).
fn is_key_name(key: &str) -> bool {
    matches!(
        key,
        "Enter"
            | "Tab"
            | "Escape"
            | "Space"
            | "BSpace"
            | "Up"
            | "Down"
            | "Left"
            | "Right"
            | "Home"
            | "End"
            | "PageUp"
            | "PageDown"
    ) || key.contains('-') // C-x / M-x / S-x chords
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinct_buffers_per_pane() {
        assert_eq!(buffer_name("%3"), "orc-3");
        assert_ne!(buffer_name("%1"), buffer_name("%2"));
    }

    #[test]
    fn key_names_vs_literal_text() {
        assert!(is_key_name("Enter"));
        assert!(is_key_name("C-c"));
        assert!(is_key_name("Down"));
        assert!(!is_key_name("y"));
        assert!(!is_key_name("2"));
        assert!(!is_key_name("hello"));
    }

    #[test]
    fn poll_returns_immediately_when_ready_and_times_out_loudly() {
        assert!(poll(|| true, Duration::from_millis(50)));
        assert!(!poll(|| false, Duration::from_millis(20)));
    }
}
