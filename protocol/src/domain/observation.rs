//! `AgentObservation` — the typed observation every harness adapter yields, and the
//! per-harness [`FidelityMatrix`] that records *how* each harness is observed.
//!
//! Observation is **inverted**: where a harness emits structured signals (Claude: hooks + transcript
//! JSONL) those are the substrate; otherwise normalized screen capture is the fallback. Both sources
//! produce the *same* typed [`AgentObservation`] union, so the supervisor consumes observations
//! uniformly regardless of which harness produced them. When the two disagree the **structured**
//! source wins ([`arbitrate`]).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::agent::Harness;
use super::liveness::AwaitingDetail;

/// Which channel an observation was derived from — the substrate (structured) or the fallback
/// (capture). Used for precedence arbitration and recorded in the [`FidelityMatrix`]. Serializes as
/// a bare string (a TS string union).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum ObservationSource {
    /// Derived from the harness's structured signals (hooks + transcript JSONL).
    Structured,
    /// Derived from normalized `capture_pane` content matched against recorded signatures.
    Capture,
}

impl ObservationSource {
    pub const ALL: [ObservationSource; 2] =
        [ObservationSource::Structured, ObservationSource::Capture];
}

/// What an adapter observed about its agent. Internally tagged on `observation` → a TS discriminated
/// union, narrowed exhaustively (no catch-all): adding a variant fails to compile until handled.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "observation")]
pub enum AgentObservation {
    /// The agent is actively producing output / mid-turn.
    Producing,
    /// The agent finished its turn and is now idle.
    TurnComplete,
    /// The agent is blocked awaiting human input it cannot proceed without — carrying the
    /// option-bearing [`AwaitingDetail`] (a `Menu` await carries its extracted options).
    AwaitingInput { detail: AwaitingDetail },
    /// The agent's process exited with this status.
    Exited { status: i32 },
}

impl AgentObservation {
    /// Representative values covering every variant, for round-trip tests.
    #[cfg(test)]
    fn samples() -> Vec<AgentObservation> {
        vec![
            AgentObservation::Producing,
            AgentObservation::TurnComplete,
            AgentObservation::AwaitingInput {
                detail: AwaitingDetail::Menu {
                    options: vec![super::liveness::MenuOption {
                        index: 0,
                        label: "Yes".into(),
                    }],
                },
            },
            AgentObservation::Exited { status: 0 },
        ]
    }
}

/// Arbitrate, for the same instant, between a structured observation and a capture-derived one.
///
/// The **structured signal always wins** (it is the substrate; capture is the fallback). Total and
/// exhaustively matched over the `(structured, capture)` product — no catch-all arm — so the
/// precedence rule is a complete function, never a silent default.
pub fn arbitrate(
    structured: Option<AgentObservation>,
    capture: Option<AgentObservation>,
) -> Option<AgentObservation> {
    match (structured, capture) {
        (Some(s), Some(_)) => Some(s),
        (Some(s), None) => Some(s),
        (None, Some(c)) => Some(c),
        (None, None) => None,
    }
}

/// One harness's entry in the [`FidelityMatrix`] — recorded honestly so the health model never
/// claims a fidelity a harness does not have.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FidelityEntry {
    pub harness: Harness,
    /// The richest observation source this harness provides.
    pub observation: ObservationSource,
    /// Whether the harness mints/accepts an explicit session id at launch.
    pub mints_session_id: bool,
    /// Whether a permission/menu grammar was recorded from the real CLI for this harness.
    pub permission_grammar: bool,
    /// Whether the harness requests bracketed-paste mode (2004) for multi-line input.
    pub bracketed_paste: bool,
    /// Whether the harness is in Phase 1's supported set (recorded + verifiable against the real CLI).
    pub supported: bool,
}

/// The published per-harness fidelity matrix.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct FidelityMatrix {
    pub entries: Vec<FidelityEntry>,
}

impl FidelityMatrix {
    pub fn new(entries: Vec<FidelityEntry>) -> Self {
        Self { entries }
    }

    /// The entry for a harness, if present.
    pub fn entry(&self, harness: Harness) -> Option<&FidelityEntry> {
        self.entries.iter().find(|e| e.harness == harness)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_observation_round_trips() {
        for o in AgentObservation::samples() {
            let json = serde_json::to_string(&o).unwrap();
            assert!(json.contains(r#""observation":"#), "tagged: {json}");
            assert_eq!(serde_json::from_str::<AgentObservation>(&json).unwrap(), o);
        }
        assert!(serde_json::from_str::<AgentObservation>(r#"{"observation":"Nope"}"#).is_err());
    }

    #[test]
    fn structured_always_wins_arbitration() {
        let structured = AgentObservation::TurnComplete;
        let capture = AgentObservation::Producing;
        // A stale capture frame (spinner = "producing") is overridden by the structured "turn done".
        assert_eq!(
            arbitrate(Some(structured.clone()), Some(capture.clone())),
            Some(structured)
        );
        // Capture is used only when there is no structured signal.
        assert_eq!(arbitrate(None, Some(capture.clone())), Some(capture));
        assert_eq!(arbitrate(None, None), None);
    }

    #[test]
    fn fidelity_matrix_round_trips_and_looks_up() {
        let m = FidelityMatrix::new(vec![FidelityEntry {
            harness: Harness::Claude,
            observation: ObservationSource::Structured,
            mints_session_id: true,
            permission_grammar: true,
            bracketed_paste: true,
            supported: true,
        }]);
        let json = serde_json::to_string(&m).unwrap();
        assert_eq!(serde_json::from_str::<FidelityMatrix>(&json).unwrap(), m);
        assert_eq!(
            m.entry(Harness::Claude).unwrap().observation,
            ObservationSource::Structured
        );
        assert!(m.entry(Harness::Codex).is_none());
    }
}
