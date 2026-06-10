//! `LivenessFact` — the **raw** typed facts the supervisor emits (ADR-006).
//!
//! The supervisor reports *what it observed at the pane boundary* and **never names a domain-health
//! state** ("Stalled" is the engine's word, not the supervisor's). The engine's `HealthPolicy` folds
//! these facts + per-project timeouts + an injected clock into [`RunState`](super::RunState)
//! transitions. Keeping the supervisor's vocabulary to these five facts is the structural antidote to
//! the v1 entanglement of observation with judgment.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// The kind of input a paused agent is waiting on. Shared by [`LivenessFact::AwaitingInput`], the
/// observation union ([`super::AgentObservation`]), and the `AgentAwaitingInput` event — one
/// definition (DRY). Serializes as a bare string (a TS string union).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum AwaitingKind {
    /// A tool/permission prompt (e.g. "Allow edit to src/x.rs?").
    Permission,
    /// A free-form question the agent cannot proceed without an answer to.
    Question,
    /// A multiple-choice menu (a numbered/selectable list).
    Menu,
    /// A prompt that does not match the harness's recorded grammar — fail safe to a human; never a
    /// blind auto-answer (see the write-path capability).
    Unknown,
}

impl AwaitingKind {
    /// Every variant, for exhaustiveness tests.
    pub const ALL: [AwaitingKind; 4] = [
        AwaitingKind::Permission,
        AwaitingKind::Question,
        AwaitingKind::Menu,
        AwaitingKind::Unknown,
    ];

    /// Whether this prompt kind can be answered from a recorded grammar (vs. fail-safe-to-human).
    /// Exhaustive match (no catch-all).
    pub const fn is_answerable(self) -> bool {
        match self {
            AwaitingKind::Permission | AwaitingKind::Question | AwaitingKind::Menu => true,
            AwaitingKind::Unknown => false,
        }
    }
}

/// A raw liveness fact emitted by the supervisor. Internally tagged on `fact` → a TS discriminated
/// union. **No variant names a domain-health state** — that is the engine's `HealthPolicy` (ADR-006).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "fact")]
pub enum LivenessFact {
    /// The pane produced new (normalized) output since the last observation — the agent is alive and
    /// doing something.
    OutputDelta,
    /// The agent is blocked at a prompt awaiting human input.
    AwaitingInput { kind: AwaitingKind },
    /// The agent finished a turn (a structured "stop" signal) and is now idle.
    TurnDone,
    /// The pane's process exited with this status (a `remain-on-exit` death, never a vanish).
    PaneDead { status: i32 },
    /// A periodic supervisor tick carrying no output — proves the pane is still being watched even
    /// when the agent is silent (the watchdog's pulse; the engine decides if silence means stalled).
    Heartbeat,
}

impl LivenessFact {
    /// Representative values covering every variant, for round-trip tests.
    #[cfg(test)]
    fn samples() -> Vec<LivenessFact> {
        let mut v = vec![
            LivenessFact::OutputDelta,
            LivenessFact::TurnDone,
            LivenessFact::PaneDead { status: 7 },
            LivenessFact::Heartbeat,
        ];
        v.extend(
            AwaitingKind::ALL
                .into_iter()
                .map(|kind| LivenessFact::AwaitingInput { kind }),
        );
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_fact_round_trips() {
        for f in LivenessFact::samples() {
            let json = serde_json::to_string(&f).unwrap();
            assert!(json.contains(r#""fact":"#), "tagged on `fact`: {json}");
            assert_eq!(serde_json::from_str::<LivenessFact>(&json).unwrap(), f);
        }
    }

    #[test]
    fn awaiting_carries_its_kind_and_never_defaults() {
        let json = serde_json::to_string(&LivenessFact::AwaitingInput {
            kind: AwaitingKind::Permission,
        })
        .unwrap();
        assert_eq!(json, r#"{"fact":"AwaitingInput","kind":"Permission"}"#);
        // An unknown fact tag is rejected, never silently folded into a default.
        assert!(serde_json::from_str::<LivenessFact>(r#"{"fact":"Teleport"}"#).is_err());
        assert!(serde_json::from_str::<AwaitingKind>(r#""Bogus""#).is_err());
    }

    #[test]
    fn only_unknown_is_unanswerable() {
        let n = AwaitingKind::ALL
            .iter()
            .filter(|k| k.is_answerable())
            .count();
        assert_eq!(n, 3);
        assert!(!AwaitingKind::Unknown.is_answerable());
    }
}
