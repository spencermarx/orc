//! The deterministic `fake-agent` script: a sequence of typed steps (JSONL or a JSON array).
//!
//! The step kinds cover the real-CLI fidelity bar and the v1 failure modes: scripted output,
//! ticking spinners, permission/question prompts, the terminal bell, going idle, hanging
//! (unresponsive), and crashing/exiting on cue.

use orc_protocol::domain::DomainSignal;
use serde::{Deserialize, Serialize};

/// One scripted step. Tagged on `step` (snake_case) → a discriminated union.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "step", rename_all = "snake_case")]
pub enum Step {
    /// Print a line of transcript output.
    Output { text: String },
    /// Emit a structured **domain signal** up to the supervisor (the one typed union — worker
    /// signals and reviewer verdicts — distinct from liveness): written verbatim as its own
    /// serde marker line (`{"type":"worker_signal",…}` / `{"type":"reviewer_verdict",…}`, the
    /// shape recorded from the real CLI) for the supervisor's one classifier.
    Signal { signal: DomainSignal },
    /// Show a ticking spinner/counter for `ticks` frames (proves the idle detector doesn't churn).
    Spinner { ticks: u32 },
    /// Ring the terminal bell (BEL).
    Bell,
    /// Render a permission prompt and block until a `y`/`n` line arrives.
    Permission { prompt: String },
    /// Render a multiple-choice menu and block until an answer arrives (with a cassette, the recorded
    /// menu frame + grammar drive it).
    Menu { prompt: String },
    /// Render a question and block until any answer line arrives.
    Question { text: String },
    /// Emit a **cost/usage** turn into the transcript (3c) — the `result`-shaped line Claude appends
    /// with `total_cost_usd` + token usage, which the supervisor classifies into a `CostObserved`
    /// fact. `micro_usd` is the dollar figure in micro-dollars (millionths) so the step stays `Eq`.
    Usage { micro_usd: u64, tokens: u64 },
    /// Block until an input line contains `pattern`.
    AwaitKeys { pattern: String },
    /// Go quiet for `ms` (or, if absent, effectively forever) — alive but idle/awaiting.
    Idle { ms: Option<u64> },
    /// Stop emitting *and* stop reading input forever — hung/unresponsive.
    Hang,
    /// Terminate with `code` — simulates a crash (DEAD).
    Crash { code: i32 },
    /// Exit cleanly with `code`.
    Exit { code: i32 },
}

/// A parsed script.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Script {
    pub steps: Vec<Step>,
}

impl Script {
    /// Parse a script from JSONL (one step per line) or a single JSON array of steps.
    pub fn parse(src: &str) -> anyhow::Result<Script> {
        let trimmed = src.trim_start();
        if trimmed.starts_with('[') {
            let steps: Vec<Step> = serde_json::from_str(trimmed)?;
            return Ok(Script { steps });
        }
        let mut steps = Vec::new();
        for line in src.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with("//") {
                continue;
            }
            steps.push(serde_json::from_str::<Step>(line)?);
        }
        Ok(Script { steps })
    }

    /// The default behavior when no script is supplied: greet, tick, then idle (a streamable,
    /// stable pane for the walking skeleton).
    pub fn default_for(label: &str) -> Script {
        Script {
            steps: vec![
                Step::Output {
                    text: format!("fake-agent ready: {label}"),
                },
                Step::Spinner { ticks: 3 },
                Step::Output {
                    text: "done thinking".into(),
                },
                Step::Idle { ms: None },
            ],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_jsonl() {
        let src = r#"
            {"step":"output","text":"hello"}
            {"step":"permission","prompt":"Allow edit? [y/N]"}
            {"step":"hang"}
        "#;
        let script = Script::parse(src).unwrap();
        assert_eq!(script.steps.len(), 3);
        assert_eq!(
            script.steps[0],
            Step::Output {
                text: "hello".into()
            }
        );
        assert_eq!(script.steps[2], Step::Hang);
    }

    #[test]
    fn parses_json_array() {
        let src = r#"[{"step":"bell"},{"step":"crash","code":1}]"#;
        let script = Script::parse(src).unwrap();
        assert_eq!(script.steps, vec![Step::Bell, Step::Crash { code: 1 }]);
    }

    #[test]
    fn unknown_step_is_rejected() {
        assert!(Script::parse(r#"{"step":"teleport"}"#).is_err());
    }
}
