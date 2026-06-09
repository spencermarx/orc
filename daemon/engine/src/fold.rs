//! The engine **pure fold** `(state, event) → (state', commands)` with **zero I/O**.
//!
//! Phase 0 ships a minimal but real fold: it tracks the fleet's per-run liveness and turns typed
//! supervisor facts ([`EngineEvent`]) into wire events to publish ([`EngineCommand`]). The full
//! lifecycle/health/review engine lands in Phases 2–3; this establishes the testable shape (no tmux,
//! no SQLite, no socket) and drives the §6 walking skeleton.

use std::collections::BTreeMap;

use orc_protocol::domain::{AgentRole, EventKind, Harness, RunId, RunState};

/// The folded fleet state: each known run's current liveness.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FleetState {
    agents: BTreeMap<RunId, RunState>,
}

impl FleetState {
    pub fn run_state(&self, run: &RunId) -> Option<RunState> {
        self.agents.get(run).copied()
    }

    pub fn agents(&self) -> &BTreeMap<RunId, RunState> {
        &self.agents
    }

    pub fn len(&self) -> usize {
        self.agents.len()
    }

    pub fn is_empty(&self) -> bool {
        self.agents.is_empty()
    }

    /// Rebuild fleet state from a reconcile sweep (e.g. the live tmux fleet on daemon boot). Each
    /// run is reported exactly once, with no in-memory process state assumed.
    pub fn reconciled(runs: impl IntoIterator<Item = (RunId, RunState)>) -> Self {
        FleetState {
            agents: runs.into_iter().collect(),
        }
    }
}

/// A typed input to the fold — a supervisor observation (skeleton-level).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineEvent {
    AgentSpawned {
        run: RunId,
        role: AgentRole,
        harness: Harness,
    },
    RunStateObserved {
        run: RunId,
        run_state: RunState,
    },
    AgentExited {
        run: RunId,
    },
}

/// A typed output of the fold — an effect for the imperative shell (supervisor/api) to perform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineCommand {
    /// Publish a wire event to subscribers.
    Publish(EventKind),
}

/// The pure fold. No I/O: it returns the next state and the effects to perform, nothing more.
pub fn fold(state: &FleetState, event: EngineEvent) -> (FleetState, Vec<EngineCommand>) {
    let mut next = state.clone();
    let commands = match event {
        EngineEvent::AgentSpawned { run, role, harness } => {
            next.agents.insert(run.clone(), RunState::Working);
            vec![EngineCommand::Publish(EventKind::AgentSpawned {
                run,
                role,
                harness,
            })]
        }
        EngineEvent::RunStateObserved { run, run_state } => {
            // Only emit on an actual change — the idle/spinner churn must not produce deltas.
            if next.agents.get(&run) == Some(&run_state) {
                vec![]
            } else {
                next.agents.insert(run.clone(), run_state);
                vec![EngineCommand::Publish(EventKind::AgentRunStateChanged {
                    run,
                    run_state,
                })]
            }
        }
        EngineEvent::AgentExited { run } => {
            next.agents.insert(run.clone(), RunState::Dead);
            vec![EngineCommand::Publish(EventKind::AgentRunStateChanged {
                run,
                run_state: RunState::Dead,
            })]
        }
    };
    (next, commands)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spawn_then_observe_then_exit() {
        let s0 = FleetState::default();
        let run = RunId::new("r1");

        let (s1, c1) = fold(
            &s0,
            EngineEvent::AgentSpawned {
                run: run.clone(),
                role: AgentRole::Engineer,
                harness: Harness::Fake,
            },
        );
        assert_eq!(s1.run_state(&run), Some(RunState::Working));
        assert_eq!(c1.len(), 1);

        // An unchanged observation emits nothing (no churn).
        let (s2, c2) = fold(
            &s1,
            EngineEvent::RunStateObserved {
                run: run.clone(),
                run_state: RunState::Working,
            },
        );
        assert!(c2.is_empty());
        assert_eq!(s2, s1);

        // A change emits a delta.
        let (s3, c3) = fold(
            &s2,
            EngineEvent::RunStateObserved {
                run: run.clone(),
                run_state: RunState::Stalled,
            },
        );
        assert_eq!(s3.run_state(&run), Some(RunState::Stalled));
        assert_eq!(c3.len(), 1);

        let (s4, c4) = fold(&s3, EngineEvent::AgentExited { run: run.clone() });
        assert_eq!(s4.run_state(&run), Some(RunState::Dead));
        assert_eq!(c4.len(), 1);
    }
}
