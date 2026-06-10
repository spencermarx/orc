//! Observation logic (§5): **normalization** (so spinner/counter churn never flaps state), the
//! **structured substrate** (Claude transcript JSONL → typed observation), and **hysteresis** (a
//! dwell window so a single ambiguous frame can't flap the agent between states).
//!
//! Precedence — structured beats capture — is [`orc_protocol::domain::arbitrate`] (a total,
//! exhaustively-matched function). This module supplies the inputs (normalized capture + transcript)
//! and the dwell filter that the supervisor's observation loop composes.

use std::path::Path;

use orc_protocol::domain::{AgentObservation, AwaitingKind, WorkerSignal};

/// Glyphs that spin/tick and must not be read as real activity. **Unambiguous** glyphs only — braille
/// and block rotators. ASCII spinners are deliberately excluded because they collide with real text
/// such as a slash in a path or the `[y/N]` in a prompt, where stripping would corrupt a signature.
const SPINNER_GLYPHS: &[char] = &[
    '⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧', '⠇', '⠏', '⠉', '⠁', '⠈', '◐', '◓', '◑', '◒', '⣾', '⣽',
    '⣻', '⢿', '⡿', '⣟', '⣯', '⣷', '◴', '◷', '◶', '◵', '◜', '◝', '◞', '◟',
];

/// Normalize a captured frame so that **ticking counters and spinners do not change its hash** while
/// the stable text (e.g. "thinking…") survives for signature matching. A line carrying a spinner
/// glyph has its glyphs and digit counters stripped; other lines keep their content.
pub fn normalize(frame: &str) -> String {
    frame
        .lines()
        .map(|line| {
            if line.chars().any(|c| SPINNER_GLYPHS.contains(&c)) {
                line.chars()
                    .filter(|c| !SPINNER_GLYPHS.contains(c) && !c.is_ascii_digit())
                    .collect::<String>()
                    .split_whitespace()
                    .collect::<Vec<_>>()
                    .join(" ")
            } else {
                line.trim_end().to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string()
}

/// A stable content hash of a normalized frame — equal across spinner ticks, different on real output.
pub fn content_hash(frame: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    normalize(frame).hash(&mut h);
    h.finish()
}

/// Derive an observation from a structured transcript (the JSONL Claude appends). The **last
/// meaningful event** decides the state. Returns `None` if the transcript carries no decisive event.
pub fn observe_transcript(jsonl: &str) -> Option<AgentObservation> {
    jsonl.lines().rev().find_map(classify_transcript_line)
}

/// Read and classify a transcript file (the structured substrate). `None` if absent/empty/undecisive.
pub fn observe_transcript_file(path: &Path) -> Option<AgentObservation> {
    let src = std::fs::read_to_string(path).ok()?;
    observe_transcript(&src)
}

/// Derive a worker's **domain signal** from a structured transcript — the channel distinct from
/// liveness (ADR-006: the supervisor reports facts; this is the worker's *asserted intent*, not a
/// health observation). The **last** worker-signal line decides. Only Claude/`fake` structured
/// harnesses emit these; capture-fallback harnesses produce none, so a domain verdict is **never**
/// fabricated from a screen scrape — the worker stays on the liveness path (fail-safe-to-human).
pub fn observe_worker_signal(jsonl: &str) -> Option<WorkerSignal> {
    jsonl.lines().rev().find_map(classify_worker_signal_line)
}

/// Read and classify a transcript file for the latest worker signal. `None` if absent/none present.
pub fn observe_worker_signal_file(path: &Path) -> Option<WorkerSignal> {
    let src = std::fs::read_to_string(path).ok()?;
    observe_worker_signal(&src)
}

/// Classify one transcript line as a `WorkerSignal` — only a `{"type":"worker_signal",…}` line, whose
/// remaining fields are the tagged `WorkerSignal` itself. A non-worker-signal line yields `None` (so it
/// never collides with the liveness classifier, which in turn ignores `worker_signal` lines).
fn classify_worker_signal_line(line: &str) -> Option<WorkerSignal> {
    let mut v: serde_json::Value = serde_json::from_str(line.trim()).ok()?;
    let obj = v.as_object_mut()?;
    if obj.get("type")?.as_str()? != "worker_signal" {
        return None;
    }
    obj.remove("type"); // leave the clean, `signal`-tagged WorkerSignal object
    serde_json::from_value(v).ok()
}

fn classify_transcript_line(line: &str) -> Option<AgentObservation> {
    let v: serde_json::Value = serde_json::from_str(line.trim()).ok()?;
    match v.get("type")?.as_str()? {
        // Claude streams assistant content / deltas while producing a turn.
        "assistant" | "stream_event" | "content_block_delta" => Some(AgentObservation::Producing),
        // A stop/result marks the turn complete (idle).
        "stop" | "result" => Some(AgentObservation::TurnComplete),
        // A notification/awaiting event blocks on human input.
        "awaiting" | "notification" => Some(AgentObservation::AwaitingInput {
            kind: parse_awaiting_kind(v.get("kind").and_then(|k| k.as_str())),
        }),
        // user/init/system carry no decisive liveness signal on their own.
        _ => None,
    }
}

fn parse_awaiting_kind(kind: Option<&str>) -> AwaitingKind {
    match kind {
        Some("permission") => AwaitingKind::Permission,
        Some("question") => AwaitingKind::Question,
        Some("menu") => AwaitingKind::Menu,
        _ => AwaitingKind::Unknown,
    }
}

/// A dwell-window hysteresis filter: a new state must be observed for `dwell` consecutive
/// observations before it is accepted, so a single transient/ambiguous frame cannot flap the agent
/// between states. A terminal `Exited` bypasses the window — a death is acted on immediately.
#[derive(Debug, Clone)]
pub struct Hysteresis {
    current: Option<AgentObservation>,
    candidate: Option<AgentObservation>,
    streak: u32,
    dwell: u32,
}

impl Hysteresis {
    /// `dwell` is the number of consecutive identical observations required to accept a transition
    /// (clamped to ≥ 1; `1` accepts every change immediately).
    pub fn new(dwell: u32) -> Self {
        Self {
            current: None,
            candidate: None,
            streak: 0,
            dwell: dwell.max(1),
        }
    }

    /// The currently-accepted stable state.
    pub fn current(&self) -> Option<&AgentObservation> {
        self.current.as_ref()
    }

    /// Feed an instantaneous observation. Returns `Some(state)` only when a **new** state becomes
    /// stable (accepted), so the caller emits a liveness fact exactly on a real transition.
    pub fn observe(&mut self, obs: AgentObservation) -> Option<AgentObservation> {
        // Death is authoritative and immediate — never held behind the dwell window.
        if matches!(obs, AgentObservation::Exited { .. }) {
            self.candidate = None;
            self.streak = 0;
            if self.current.as_ref() != Some(&obs) {
                self.current = Some(obs.clone());
                return Some(obs);
            }
            return None;
        }
        // Already in this state — clear any pending candidate, emit nothing.
        if self.current.as_ref() == Some(&obs) {
            self.candidate = None;
            self.streak = 0;
            return None;
        }
        // Same candidate as last time → extend the streak; accept once it dwells long enough.
        if self.candidate.as_ref() == Some(&obs) {
            self.streak += 1;
        } else {
            self.candidate = Some(obs.clone());
            self.streak = 1;
        }
        if self.streak >= self.dwell {
            self.current = Some(obs.clone());
            self.candidate = None;
            self.streak = 0;
            Some(obs)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spinner_ticks_normalize_to_a_stable_frame() {
        let a = normalize("⠋ thinking… 1\n> ready");
        let b = normalize("⠙ thinking… 2\n> ready");
        let c = normalize("⠹ thinking… 42\n> ready");
        assert_eq!(a, b, "ticking spinner must not change the normalized frame");
        assert_eq!(b, c);
        // The stable text survives so the working signature still matches.
        assert!(a.contains("thinking"), "got {a:?}");
        // The hashes are equal across ticks (no churn) …
        assert_eq!(content_hash("⠋ thinking… 1"), content_hash("⠙ thinking… 9"));
        // … but real new output changes the hash.
        assert_ne!(
            content_hash("⠋ thinking… 1"),
            content_hash("done: wrote file")
        );
    }

    #[test]
    fn transcript_last_event_decides_the_observation() {
        let jsonl = "\
{\"type\":\"user\",\"content\":\"go\"}
{\"type\":\"assistant\",\"text\":\"working\"}
{\"type\":\"stop\"}";
        assert_eq!(
            observe_transcript(jsonl),
            Some(AgentObservation::TurnComplete)
        );

        let mid = "{\"type\":\"user\"}\n{\"type\":\"assistant\",\"text\":\"...\"}";
        assert_eq!(observe_transcript(mid), Some(AgentObservation::Producing));

        let await_line = "{\"type\":\"awaiting\",\"kind\":\"permission\"}";
        assert_eq!(
            observe_transcript(await_line),
            Some(AgentObservation::AwaitingInput {
                kind: AwaitingKind::Permission
            })
        );

        assert_eq!(observe_transcript("{\"type\":\"init\"}"), None);
        assert_eq!(observe_transcript(""), None);
    }

    #[test]
    fn worker_signals_classify_off_the_structured_channel_and_dont_collide_with_liveness() {
        // Each WorkerSignal round-trips through the transcript line shape fake-agent emits.
        let needs = r#"{"type":"worker_signal","signal":"NeedsReview"}"#;
        assert_eq!(
            observe_worker_signal(needs),
            Some(WorkerSignal::NeedsReview)
        );

        let question = r#"{"type":"worker_signal","signal":"Question","text":"which db?"}"#;
        assert_eq!(
            observe_worker_signal(question),
            Some(WorkerSignal::Question {
                text: "which db?".into()
            })
        );

        let found =
            r#"{"type":"worker_signal","signal":"Found","kind":"OutOfScope","detail":"auth"}"#;
        assert_eq!(
            observe_worker_signal(found),
            Some(WorkerSignal::Found {
                kind: orc_protocol::domain::FoundKind::OutOfScope,
                detail: "auth".into(),
            })
        );

        // The last worker-signal line wins.
        let many = format!(
            "{}\n{}",
            r#"{"type":"worker_signal","signal":"Working"}"#,
            r#"{"type":"worker_signal","signal":"Completed"}"#
        );
        assert_eq!(observe_worker_signal(&many), Some(WorkerSignal::Completed));

        // The two channels never collide: a worker-signal line is NOT a liveness observation, and a
        // liveness line is NOT a worker signal.
        assert_eq!(observe_transcript(needs), None);
        assert_eq!(
            observe_worker_signal(r#"{"type":"assistant","text":"x"}"#),
            None
        );
        assert_eq!(observe_worker_signal(r#"{"type":"stop"}"#), None);
    }

    #[test]
    fn hysteresis_holds_a_transient_frame_but_accepts_a_stable_one() {
        let mut h = Hysteresis::new(2);
        // First stable state needs `dwell` consecutive observations.
        assert_eq!(h.observe(AgentObservation::Producing), None);
        assert_eq!(
            h.observe(AgentObservation::Producing),
            Some(AgentObservation::Producing)
        );

        // A single transient "TurnComplete" frame between "Producing" frames does NOT flap.
        assert_eq!(h.observe(AgentObservation::TurnComplete), None); // candidate, streak 1
        assert_eq!(h.observe(AgentObservation::Producing), None); // back to current — no emit
        assert_eq!(h.current(), Some(&AgentObservation::Producing));

        // A genuinely stable transition (dwell met) is accepted.
        assert_eq!(h.observe(AgentObservation::TurnComplete), None);
        assert_eq!(
            h.observe(AgentObservation::TurnComplete),
            Some(AgentObservation::TurnComplete)
        );
    }

    #[test]
    fn death_bypasses_the_dwell_window() {
        let mut h = Hysteresis::new(5);
        assert_eq!(
            h.observe(AgentObservation::Exited { status: 1 }),
            Some(AgentObservation::Exited { status: 1 }),
            "a death is acted on immediately, never held behind hysteresis"
        );
    }
}
