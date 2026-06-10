//! Event kinds — what the daemon publishes to subscribers.
//!
//! These are the *domain* event payloads; the wire wraps each in a topic delta carrying the
//! per-topic monotonic sequence (see [`crate::wire`]). Phase 1 adds the supervision facts:
//! an agent awaiting input, an auto-respawn, and a reap (the engine-effect side of the vocabulary
//! triple `Halt` → `Reap` → `AgentReaped`).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::agent::{AgentRole, Harness};
use super::ids::RunId;
use super::liveness::AwaitingKind;
use super::run_state::RunState;

/// An event payload. Internally tagged on `event` → a TS discriminated union.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "event")]
pub enum EventKind {
    /// The daemon finished booting (migrate → reconcile → resume) and is serving.
    DaemonReady { version: String },
    /// An agent run was launched in a tmux pane.
    AgentSpawned {
        run: RunId,
        role: AgentRole,
        harness: Harness,
    },
    /// A chunk of an agent's streamed pane output.
    AgentOutput { run: RunId, chunk: String },
    /// An agent's liveness state changed (the engine's `HealthPolicy` output).
    AgentRunStateChanged { run: RunId, run_state: RunState },
    /// An agent is blocked awaiting human input of a particular kind.
    AgentAwaitingInput { run: RunId, kind: AwaitingKind },
    /// A stalled agent was auto-respawned in its existing worktree (an engine effect, never a user
    /// command).
    AgentRespawned { run: RunId },
    /// An agent was reaped (the terminal effect of a user `Halt`).
    AgentReaped { run: RunId },
}

/// The unit discriminant of [`EventKind`], for exhaustiveness checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum EventTag {
    DaemonReady,
    AgentSpawned,
    AgentOutput,
    AgentRunStateChanged,
    AgentAwaitingInput,
    AgentRespawned,
    AgentReaped,
}

impl EventKind {
    /// Exhaustive match (no catch-all).
    pub const fn tag(&self) -> EventTag {
        match self {
            EventKind::DaemonReady { .. } => EventTag::DaemonReady,
            EventKind::AgentSpawned { .. } => EventTag::AgentSpawned,
            EventKind::AgentOutput { .. } => EventTag::AgentOutput,
            EventKind::AgentRunStateChanged { .. } => EventTag::AgentRunStateChanged,
            EventKind::AgentAwaitingInput { .. } => EventTag::AgentAwaitingInput,
            EventKind::AgentRespawned { .. } => EventTag::AgentRespawned,
            EventKind::AgentReaped { .. } => EventTag::AgentReaped,
        }
    }
}

impl EventTag {
    pub const ALL: [EventTag; 7] = [
        EventTag::DaemonReady,
        EventTag::AgentSpawned,
        EventTag::AgentOutput,
        EventTag::AgentRunStateChanged,
        EventTag::AgentAwaitingInput,
        EventTag::AgentRespawned,
        EventTag::AgentReaped,
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    fn samples() -> Vec<EventKind> {
        vec![
            EventKind::DaemonReady {
                version: "0.0.0".into(),
            },
            EventKind::AgentSpawned {
                run: RunId::new("r1"),
                role: AgentRole::Engineer,
                harness: Harness::Fake,
            },
            EventKind::AgentOutput {
                run: RunId::new("r1"),
                chunk: "hello".into(),
            },
            EventKind::AgentRunStateChanged {
                run: RunId::new("r1"),
                run_state: RunState::Working,
            },
            EventKind::AgentAwaitingInput {
                run: RunId::new("r1"),
                kind: AwaitingKind::Permission,
            },
            EventKind::AgentRespawned {
                run: RunId::new("r1"),
            },
            EventKind::AgentReaped {
                run: RunId::new("r1"),
            },
        ]
    }

    #[test]
    fn every_event_round_trips_and_tags() {
        let kinds = samples();
        assert_eq!(kinds.len(), EventTag::ALL.len());
        for e in kinds {
            let json = serde_json::to_string(&e).unwrap();
            assert!(json.contains(r#""event":"#), "tagged: {json}");
            assert_eq!(serde_json::from_str::<EventKind>(&json).unwrap(), e);
            assert!(EventTag::ALL.contains(&e.tag()));
        }
    }

    #[test]
    fn unknown_event_never_defaults() {
        assert!(serde_json::from_str::<EventKind>(r#"{"event":"Telepathy"}"#).is_err());
    }
}
