//! Event kinds — what the daemon publishes to subscribers (skeleton-level; expanded in later phases).
//!
//! These are the *domain* event payloads; the wire wraps each in a topic delta carrying the
//! per-topic monotonic sequence (see [`crate::wire`]). Phase 0 ships only what the walking skeleton
//! needs: daemon readiness, agent spawn, streamed output, and run-state changes.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::agent::{AgentRole, Harness};
use super::ids::RunId;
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
    /// An agent's liveness state changed (a supervisor observation).
    AgentRunStateChanged { run: RunId, run_state: RunState },
}

/// The unit discriminant of [`EventKind`], for exhaustiveness checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum EventTag {
    DaemonReady,
    AgentSpawned,
    AgentOutput,
    AgentRunStateChanged,
}

impl EventKind {
    /// Exhaustive match (no catch-all).
    pub const fn tag(&self) -> EventTag {
        match self {
            EventKind::DaemonReady { .. } => EventTag::DaemonReady,
            EventKind::AgentSpawned { .. } => EventTag::AgentSpawned,
            EventKind::AgentOutput { .. } => EventTag::AgentOutput,
            EventKind::AgentRunStateChanged { .. } => EventTag::AgentRunStateChanged,
        }
    }
}

impl EventTag {
    pub const ALL: [EventTag; 4] = [
        EventTag::DaemonReady,
        EventTag::AgentSpawned,
        EventTag::AgentOutput,
        EventTag::AgentRunStateChanged,
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agent_output_round_trips() {
        let e = EventKind::AgentOutput {
            run: RunId::new("r1"),
            chunk: "hello".into(),
        };
        let json = serde_json::to_string(&e).unwrap();
        assert!(json.contains(r#""event":"AgentOutput""#));
        assert_eq!(serde_json::from_str::<EventKind>(&json).unwrap(), e);
        assert_eq!(e.tag(), EventTag::AgentOutput);
    }
}
