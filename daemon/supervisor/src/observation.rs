//! Observation logic (§5): **normalization** (so spinner/counter churn never flaps state), the
//! **structured substrate** (Claude transcript JSONL → typed observation), and **hysteresis** (a
//! dwell window so a single ambiguous frame can't flap the agent between states).
//!
//! Precedence — structured beats capture — is [`orc_protocol::domain::arbitrate`] (a total,
//! exhaustively-matched function). This module supplies the inputs (normalized capture + transcript)
//! and the dwell filter that the supervisor's observation loop composes.

use std::path::Path;

use orc_protocol::domain::{
    AgentObservation, AwaitingDetail, CostFigure, DomainSignal, MenuOption,
};

/// A rough blended `$`/token estimate for harnesses that report **tokens but no cost** (the
/// `Estimated` arm). Real Claude telemetry carries `total_cost_usd` (the `Known` arm), so this only
/// drives the honest-but-derived fallback — never the authoritative figure.
const ESTIMATED_USD_PER_TOKEN: f64 = 0.000_006;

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

/// Derive an agent's **domain signal** from the structured substrate — the channel distinct from
/// liveness (ADR-006: the supervisor reports facts; this is the agent's *asserted intent*, not a
/// health observation). The **one** parser for the **one** [`DomainSignal`] union: each marker line
/// IS the union's serde shape (`{"type":"worker_signal",…}` / `{"type":"reviewer_verdict",…}` —
/// recorded from the real CLI), so classification is a direct tagged parse dispatching on `type` —
/// no per-signal sibling pipelines, no marker→internal mapping layer. The **last** marker line
/// decides. Only structured harnesses emit these; capture-fallback harnesses produce none, so a
/// domain signal/verdict is **never** fabricated from a screen scrape — the agent stays on the
/// liveness path (fail-safe-to-human).
pub fn observe_domain_signal(jsonl: &str) -> Option<DomainSignal> {
    jsonl.lines().rev().find_map(classify_domain_signal_line)
}

/// Read and classify a signals file for the latest domain signal. `None` if absent/none present.
pub fn observe_domain_signal_file(path: &Path) -> Option<DomainSignal> {
    let src = std::fs::read_to_string(path).ok()?;
    observe_domain_signal(&src)
}

/// The **full ordered marker stream** — every domain signal in the substrate, in emission order.
/// The producer consumes this behind a per-run cursor so each marker folds **exactly once per
/// daemon run** (a repeated identical signal — an engineer re-signalling `NeedsReview` after
/// addressing feedback — is a NEW marker line, not a suppressed "no change"; a latest-value edge
/// trigger would silently swallow it and hang the review loop).
pub fn observe_domain_signals(jsonl: &str) -> Vec<DomainSignal> {
    jsonl
        .lines()
        .filter_map(classify_domain_signal_line)
        .collect()
}

/// Read and classify a signals file into the full ordered marker stream (empty if absent).
pub fn observe_domain_signals_file(path: &Path) -> Vec<DomainSignal> {
    std::fs::read_to_string(path)
        .map(|src| observe_domain_signals(&src))
        .unwrap_or_default()
}

/// Classify one line as a [`DomainSignal`] — a strict tagged parse of the union's own serde shape.
/// A non-marker line (incl. every liveness transcript line) yields `None`, so the two channels never
/// collide; an unknown `type` is rejected, never defaulted.
fn classify_domain_signal_line(line: &str) -> Option<DomainSignal> {
    serde_json::from_str(line.trim()).ok()
}

/// Classify the harness's transcript into **per-turn cost figures** (3c) — the same structured
/// substrate liveness reads, off a different field. A line carrying a `usage` object (Claude emits one
/// per turn, with `total_cost_usd` on the terminal `result`) yields a [`CostFigure`]: `Known` when a
/// real `total_cost_usd` is present, else `Estimated` (tokens × a documented blended rate). A line with
/// no usable usage yields nothing; a harness whose transcript carries no usage at all yields an empty
/// stream, so the run's cost is **`Unavailable`** — **never** a fabricated `$0`. The cost context
/// subscribes to these (the supervisor never lets cost open a *second* harness reader).
pub fn observe_costs(jsonl: &str) -> Vec<CostFigure> {
    jsonl.lines().filter_map(classify_cost_line).collect()
}

/// Read + classify a transcript file into the ordered per-turn cost figures (empty if absent).
pub fn observe_costs_file(path: &Path) -> Vec<CostFigure> {
    std::fs::read_to_string(path)
        .map(|src| observe_costs(&src))
        .unwrap_or_default()
}

fn classify_cost_line(line: &str) -> Option<CostFigure> {
    let v: serde_json::Value = serde_json::from_str(line.trim()).ok()?;
    let usage = v.get("usage")?;
    let token = |k: &str| {
        usage
            .get(k)
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0)
    };
    let tokens = token("input_tokens") + token("output_tokens");
    let cost = v.get("total_cost_usd").and_then(serde_json::Value::as_f64);
    match (cost, tokens) {
        // No usable telemetry on this line — not a cost turn.
        (None, 0) => None,
        // A real dollar figure (Claude's `result`) — authoritative.
        (Some(cost_usd), tokens) => Some(CostFigure::Known { cost_usd, tokens }),
        // Tokens but no dollars — an honest, flagged estimate (never silently $0).
        (None, tokens) => Some(CostFigure::Estimated {
            cost_usd: tokens as f64 * ESTIMATED_USD_PER_TOKEN,
            tokens,
        }),
    }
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
            detail: parse_awaiting_detail(&v),
        }),
        // user/init/system carry no decisive liveness signal on their own.
        _ => None,
    }
}

/// Build the option-bearing [`AwaitingDetail`] from a structured awaiting line. A `menu` carries its
/// options from a structured `options` array (`[{index,label},…]` or `["label",…]`); a menu with no
/// segmentable options **fails safe to `Unknown`** (never a fabricated option), consistent with the
/// capture path. `permission`/`question` map one-to-one; anything else is `Unknown`.
fn parse_awaiting_detail(v: &serde_json::Value) -> AwaitingDetail {
    match v.get("kind").and_then(|k| k.as_str()) {
        Some("permission") => AwaitingDetail::Permission,
        Some("question") => AwaitingDetail::Question,
        Some("menu") => {
            let options = parse_structured_options(v.get("options"));
            if options.is_empty() {
                AwaitingDetail::Unknown
            } else {
                AwaitingDetail::Menu { options }
            }
        }
        _ => AwaitingDetail::Unknown,
    }
}

/// Extract menu options from a structured transcript `options` value: either an array of
/// `{index,label}` objects or a bare array of label strings (index = position). Never fabricates.
fn parse_structured_options(value: Option<&serde_json::Value>) -> Vec<MenuOption> {
    let Some(arr) = value.and_then(|v| v.as_array()) else {
        return Vec::new();
    };
    arr.iter()
        .enumerate()
        .filter_map(|(i, item)| {
            if let Some(label) = item.as_str() {
                Some(MenuOption {
                    index: i as u32,
                    label: label.to_string(),
                })
            } else {
                let label = item.get("label")?.as_str()?.to_string();
                let index = item
                    .get("index")
                    .and_then(serde_json::Value::as_u64)
                    .map(|n| n as u32)
                    .unwrap_or(i as u32);
                Some(MenuOption { index, label })
            }
        })
        .collect()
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
                detail: AwaitingDetail::Permission
            })
        );

        // A structured `menu` line carrying an options array surfaces `Menu{options}`; one without
        // options fails safe to `Unknown` (consistent with the capture path).
        let menu_line = r#"{"type":"awaiting","kind":"menu","options":[{"index":0,"label":"Yes"},{"index":1,"label":"No"}]}"#;
        assert_eq!(
            observe_transcript(menu_line),
            Some(AgentObservation::AwaitingInput {
                detail: AwaitingDetail::Menu {
                    options: vec![
                        MenuOption {
                            index: 0,
                            label: "Yes".into()
                        },
                        MenuOption {
                            index: 1,
                            label: "No".into()
                        },
                    ]
                }
            })
        );
        let bare_menu = r#"{"type":"awaiting","kind":"menu"}"#;
        assert_eq!(
            observe_transcript(bare_menu),
            Some(AgentObservation::AwaitingInput {
                detail: AwaitingDetail::Unknown
            })
        );

        assert_eq!(observe_transcript("{\"type\":\"init\"}"), None);
        assert_eq!(observe_transcript(""), None);
    }

    #[test]
    fn domain_signals_classify_off_the_structured_channel_and_dont_collide_with_liveness() {
        use orc_protocol::domain::{ReviewVerdict, WorkerSignal};

        // The ONE observer dispatches both union arms off the same substrate — the worker arm…
        let needs = r#"{"type":"worker_signal","signal":"NeedsReview"}"#;
        assert_eq!(
            observe_domain_signal(needs),
            Some(DomainSignal::Worker(WorkerSignal::NeedsReview))
        );
        let question = r#"{"type":"worker_signal","signal":"Question","text":"which db?"}"#;
        assert_eq!(
            observe_domain_signal(question),
            Some(DomainSignal::Worker(WorkerSignal::Question {
                text: "which db?".into()
            }))
        );
        // …including `Found` (discovery rides the worker arm — no separate scout channel)…
        let found =
            r#"{"type":"worker_signal","signal":"Found","kind":"OutOfScope","detail":"auth"}"#;
        assert_eq!(
            observe_domain_signal(found),
            Some(DomainSignal::Worker(WorkerSignal::Found {
                kind: orc_protocol::domain::FoundKind::OutOfScope,
                detail: "auth".into(),
            }))
        );
        // …and the reviewer-verdict arm, in the shape recorded from the real CLI (the spike).
        let approved = r#"{"type":"reviewer_verdict","verdict":"Approved"}"#;
        assert_eq!(
            observe_domain_signal(approved),
            Some(DomainSignal::ReviewerVerdict(ReviewVerdict::Approved))
        );
        let changes =
            r#"{"type":"reviewer_verdict","verdict":"ChangesRequested","feedback":"add tests"}"#;
        assert_eq!(
            observe_domain_signal(changes),
            Some(DomainSignal::ReviewerVerdict(
                ReviewVerdict::ChangesRequested {
                    feedback: "add tests".into()
                }
            ))
        );

        // The last marker line wins.
        let many = format!(
            "{}\n{}",
            r#"{"type":"worker_signal","signal":"Working"}"#,
            r#"{"type":"reviewer_verdict","verdict":"Approved"}"#
        );
        assert_eq!(
            observe_domain_signal(&many),
            Some(DomainSignal::ReviewerVerdict(ReviewVerdict::Approved))
        );

        // The two channels never collide: a marker line is NOT a liveness observation, and a
        // liveness line is NOT a domain signal; an unknown marker type is rejected, never defaulted.
        assert_eq!(observe_transcript(needs), None);
        assert_eq!(observe_transcript(approved), None);
        assert_eq!(
            observe_domain_signal(r#"{"type":"assistant","text":"x"}"#),
            None
        );
        assert_eq!(observe_domain_signal(r#"{"type":"stop"}"#), None);
        assert_eq!(observe_domain_signal(r#"{"type":"telepathy"}"#), None);
    }

    #[test]
    fn costs_classify_off_the_transcript_with_an_honest_availability() {
        // Claude's terminal `result` carries `total_cost_usd` + usage → Known; a bare assistant turn
        // with only usage tokens → Estimated; a line with no usage → not a cost turn.
        let jsonl = concat!(
            r#"{"type":"assistant","usage":{"input_tokens":100,"output_tokens":50}}"#,
            "\n",
            r#"{"type":"stop"}"#,
            "\n",
            r#"{"type":"result","total_cost_usd":0.0123,"usage":{"input_tokens":200,"output_tokens":80}}"#,
        );
        let figs = observe_costs(jsonl);
        assert_eq!(figs.len(), 2, "two turns carry usage; `stop` carries none");
        assert!(matches!(figs[0], CostFigure::Estimated { tokens: 150, .. }));
        assert_eq!(
            figs[1],
            CostFigure::Known {
                cost_usd: 0.0123,
                tokens: 280
            }
        );
        // A transcript with no usage at all → no figures → the run stays Unavailable (never $0).
        assert!(observe_costs(r#"{"type":"assistant","text":"hi"}"#).is_empty());
        assert!(observe_costs(r#"{"type":"stop"}"#).is_empty());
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
