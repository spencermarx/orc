//! The typed **pane lifecycle** and per-pane **watchdog** (§4.3).
//!
//! [`PaneLifecycle`] is the supervisor's *observable* per-pane state. It deliberately does **not**
//! include "Stalled" or "Respawn" — those are the engine's `HealthPolicy` words (ADR-006). The
//! supervisor reports what it observes; the engine names health. The [`Watchdog`] turns the tmux
//! activity epoch into the heartbeat pulse — proving a silent pane is still watched — without ever
//! deciding the silence *means* a stall.

use orc_protocol::domain::{AgentObservation, AwaitingKind, LivenessFact};

/// The supervisor's observable per-pane lifecycle. A pane is always in exactly one of these — never
/// in an unknown/untracked state — and the only terminal states are `Dead` and `Reaped`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaneLifecycle {
    /// The pane is being created.
    Spawning,
    /// Running and producing output.
    Live,
    /// Alive but quiet — finished a turn.
    Idle,
    /// Alive and blocked awaiting human input it cannot proceed without.
    Awaiting { kind: AwaitingKind },
    /// The process exited (a `remain-on-exit` death; the pane lingers, discoverable).
    Dead { status: i32 },
    /// Torn down by the supervisor (a reap).
    Reaped,
}

impl PaneLifecycle {
    /// Advance the lifecycle from a fresh observation. Death is terminal — a later observation cannot
    /// resurrect a dead/reaped pane (a crash is never mistaken for live).
    pub fn observe(self, obs: &AgentObservation) -> PaneLifecycle {
        if self.is_terminal() {
            return self;
        }
        match obs {
            AgentObservation::Producing => PaneLifecycle::Live,
            AgentObservation::TurnComplete => PaneLifecycle::Idle,
            AgentObservation::AwaitingInput { detail } => PaneLifecycle::Awaiting {
                kind: detail.kind(),
            },
            AgentObservation::Exited { status } => PaneLifecycle::Dead { status: *status },
        }
    }

    /// Mark the pane reaped (the terminal effect of a teardown).
    pub fn reaped(self) -> PaneLifecycle {
        PaneLifecycle::Reaped
    }

    /// Whether the pane has reached a terminal state.
    pub fn is_terminal(self) -> bool {
        matches!(self, PaneLifecycle::Dead { .. } | PaneLifecycle::Reaped)
    }
}

/// Map one observation to the raw [`LivenessFact`] the supervisor emits. This is the supervisor's
/// *entire* health vocabulary — it never produces a domain `RunState` (the engine's `HealthPolicy`
/// folds these facts into health).
pub fn fact_for(obs: &AgentObservation) -> LivenessFact {
    match obs {
        AgentObservation::Producing => LivenessFact::OutputDelta,
        AgentObservation::TurnComplete => LivenessFact::TurnDone,
        AgentObservation::AwaitingInput { detail } => LivenessFact::AwaitingInput {
            detail: detail.clone(),
        },
        AgentObservation::Exited { status } => LivenessFact::PaneDead { status: *status },
    }
}

/// The per-pane watchdog: it tracks the tmux activity epoch (`#{window_activity}`) and, on each tick,
/// emits an `OutputDelta` when the pane produced new output or a `Heartbeat` when it is silent. The
/// heartbeat is the watched-but-quiet pulse; whether quiet means *stalled* is the engine's call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Watchdog {
    last_activity: u64,
}

impl Watchdog {
    /// Start the watchdog at the pane's current activity epoch.
    pub fn new(activity: u64) -> Self {
        Self {
            last_activity: activity,
        }
    }

    /// Fold the current activity epoch into the watchdog, returning the liveness fact to emit.
    pub fn tick(&mut self, activity: u64) -> LivenessFact {
        if activity > self.last_activity {
            self.last_activity = activity;
            LivenessFact::OutputDelta
        } else {
            LivenessFact::Heartbeat
        }
    }

    pub fn last_activity(&self) -> u64 {
        self.last_activity
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orc_protocol::domain::{AwaitingDetail, MenuOption};

    #[test]
    fn lifecycle_advances_from_observations() {
        let l = PaneLifecycle::Spawning;
        assert_eq!(l.observe(&AgentObservation::Producing), PaneLifecycle::Live);
        assert_eq!(
            PaneLifecycle::Live.observe(&AgentObservation::TurnComplete),
            PaneLifecycle::Idle
        );
        assert_eq!(
            PaneLifecycle::Live.observe(&AgentObservation::AwaitingInput {
                detail: AwaitingDetail::Permission
            }),
            PaneLifecycle::Awaiting {
                kind: AwaitingKind::Permission
            }
        );
        // A menu await carries its options on the observation, but the lifecycle keeps the narrow kind.
        assert_eq!(
            PaneLifecycle::Live.observe(&AgentObservation::AwaitingInput {
                detail: AwaitingDetail::Menu {
                    options: vec![MenuOption {
                        index: 0,
                        label: "Yes".into()
                    }]
                }
            }),
            PaneLifecycle::Awaiting {
                kind: AwaitingKind::Menu
            }
        );
        assert_eq!(
            PaneLifecycle::Live.observe(&AgentObservation::Exited { status: 1 }),
            PaneLifecycle::Dead { status: 1 }
        );
    }

    #[test]
    fn death_is_terminal_and_never_resurrects() {
        let dead = PaneLifecycle::Dead { status: 0 };
        assert!(dead.is_terminal());
        // A stale "producing" frame after death must not flip it back to Live.
        assert_eq!(dead.observe(&AgentObservation::Producing), dead);
        assert!(PaneLifecycle::Reaped
            .observe(&AgentObservation::Producing)
            .is_terminal());
    }

    #[test]
    fn fact_for_never_names_health() {
        // Every mapping is a raw fact, not a RunState.
        assert_eq!(
            fact_for(&AgentObservation::Producing),
            LivenessFact::OutputDelta
        );
        assert_eq!(
            fact_for(&AgentObservation::TurnComplete),
            LivenessFact::TurnDone
        );
        assert_eq!(
            fact_for(&AgentObservation::AwaitingInput {
                detail: AwaitingDetail::Question
            }),
            LivenessFact::AwaitingInput {
                detail: AwaitingDetail::Question
            }
        );
        assert_eq!(
            fact_for(&AgentObservation::Exited { status: 7 }),
            LivenessFact::PaneDead { status: 7 }
        );
    }

    #[test]
    fn watchdog_emits_output_delta_then_heartbeat() {
        let mut w = Watchdog::new(100);
        // New activity → OutputDelta.
        assert_eq!(w.tick(105), LivenessFact::OutputDelta);
        assert_eq!(w.last_activity(), 105);
        // No new activity → Heartbeat (alive but quiet); the engine decides if this is a stall.
        assert_eq!(w.tick(105), LivenessFact::Heartbeat);
        assert_eq!(w.tick(105), LivenessFact::Heartbeat);
        // Activity resumes → OutputDelta again.
        assert_eq!(w.tick(110), LivenessFact::OutputDelta);
    }
}
