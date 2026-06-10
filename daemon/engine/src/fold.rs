//! The engine **pure fold** `(state, event) → (state', commands)` with **zero I/O**, now carrying the
//! **`HealthPolicy`** (ADR-006).
//!
//! The supervisor feeds in raw [`LivenessFact`]s (it never names a domain-health state). The engine
//! folds those facts + per-project timeouts + an injected clock (passed as `now_ms` data, so the fold
//! stays pure) into [`RunState`] transitions and the self-healing effects: a silent agent goes
//! Working/Idle → **Stalled** (stall timeout) → **respawn-in-worktree** (restart timeout) → **Dead**
//! (bounded respawns exhausted; escalated, never auto-torn-down). Dispatching beyond the worker cap
//! yields a **Capacity** throttle, not a failure. The Phase-0 `RunStateObserved` input is **gone** —
//! the supervisor cannot pass a domain `RunState`; `RunState` is the engine's *output* only.

use std::collections::BTreeMap;

use orc_protocol::domain::{AgentRole, EventKind, Harness, LivenessFact, RunId, RunState};

/// Per-project health timeouts + caps. Defaults from the design spec (§28/§21): stall 15m, restart
/// 30m, worker cap 3; bounded respawns before escalation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HealthPolicy {
    /// No progress for this long ⇒ **Stalled**.
    pub stall_ms: u64,
    /// Stalled (no progress) for this long ⇒ **respawn** in the existing worktree.
    pub restart_ms: u64,
    /// How many respawns are attempted before the agent is escalated **Dead**.
    pub max_respawns: u32,
    /// The per-project concurrent-worker cap; dispatching beyond it is a Capacity throttle.
    pub max_workers: u32,
}

impl Default for HealthPolicy {
    fn default() -> Self {
        Self {
            stall_ms: 15 * 60_000,
            restart_ms: 30 * 60_000,
            max_respawns: 3,
            max_workers: 3,
        }
    }
}

/// One agent's folded health: its current liveness, the last time it made progress, and how many
/// respawns it has consumed.
#[derive(Debug, Clone, PartialEq, Eq)]
struct AgentHealth {
    run_state: RunState,
    last_progress_ms: u64,
    respawns: u32,
}

/// The folded fleet state: each known run's health, plus the active [`HealthPolicy`].
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct FleetState {
    agents: BTreeMap<RunId, AgentHealth>,
    policy: HealthPolicy,
}

impl FleetState {
    /// A fleet with a specific health policy (for tests under virtualized time).
    pub fn with_policy(policy: HealthPolicy) -> Self {
        Self {
            agents: BTreeMap::new(),
            policy,
        }
    }

    pub fn policy(&self) -> HealthPolicy {
        self.policy
    }

    /// A run's current liveness, if known.
    pub fn run_state(&self, run: &RunId) -> Option<RunState> {
        self.agents.get(run).map(|h| h.run_state)
    }

    /// How many respawns a run has consumed (for assertions/inspection).
    pub fn respawns(&self, run: &RunId) -> Option<u32> {
        self.agents.get(run).map(|h| h.respawns)
    }

    pub fn len(&self) -> usize {
        self.agents.len()
    }

    pub fn is_empty(&self) -> bool {
        self.agents.is_empty()
    }

    /// The number of agents that are not terminal (alive workers), for the capacity check.
    fn live_count(&self) -> usize {
        self.agents
            .values()
            .filter(|h| h.run_state != RunState::Dead)
            .count()
    }

    /// Rebuild fleet state from a reconcile sweep (e.g. the live tmux fleet on daemon boot). Each run
    /// is reported exactly once; an alive run starts at `last_progress = 0` (the boot instant).
    pub fn reconciled(runs: impl IntoIterator<Item = (RunId, RunState)>) -> Self {
        let mut fleet = FleetState::default();
        for (run, run_state) in runs {
            fleet.agents.insert(
                run,
                AgentHealth {
                    run_state,
                    last_progress_ms: 0,
                    respawns: 0,
                },
            );
        }
        fleet
    }
}

/// A typed input to the fold. The only supervisor input is a [`LivenessFact`] (with the run it
/// concerns and the observation time) — there is **no** input carrying a domain `RunState`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineEvent {
    /// An agent run was launched.
    AgentSpawned {
        run: RunId,
        role: AgentRole,
        harness: Harness,
    },
    /// A raw liveness fact from the supervisor, stamped with the observation time (the injected clock
    /// passed as data so the fold stays pure).
    Liveness {
        run: RunId,
        fact: LivenessFact,
        now_ms: u64,
    },
    /// A user `Halt` request (the user verb in the `Halt → Reap → AgentReaped` triple).
    HaltRequested { run: RunId },
}

/// A typed output of the fold — an effect for the imperative shell (supervisor/api) to perform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineCommand {
    /// Publish a wire event to subscribers.
    Publish(EventKind),
    /// Auto-respawn a stalled/crashed agent in its existing worktree (engine effect, never a user
    /// command).
    Respawn { run: RunId },
    /// Reap an agent — the terminal effect of a user `Halt`.
    Reap { run: RunId },
    /// A Capacity throttle: a dispatch exceeded the worker cap (informational; not a failure).
    Capacity { run: RunId },
}

/// The pure fold. No I/O: it returns the next state and the effects to perform, nothing more.
pub fn fold(state: &FleetState, event: EngineEvent) -> (FleetState, Vec<EngineCommand>) {
    let mut next = state.clone();
    let commands = match event {
        EngineEvent::AgentSpawned { run, role, harness } => {
            let over_cap = next.live_count() >= next.policy.max_workers as usize;
            next.agents.insert(
                run.clone(),
                AgentHealth {
                    run_state: RunState::Working,
                    last_progress_ms: 0,
                    respawns: 0,
                },
            );
            let mut cmds = vec![EngineCommand::Publish(EventKind::AgentSpawned {
                run: run.clone(),
                role,
                harness,
            })];
            if over_cap {
                // A throttle, not a failure: the run is still tracked.
                cmds.push(EngineCommand::Capacity { run });
            }
            cmds
        }
        EngineEvent::Liveness { run, fact, now_ms } => health_fold(&mut next, &run, fact, now_ms),
        EngineEvent::HaltRequested { run } => {
            if let Some(h) = next.agents.get_mut(&run) {
                h.run_state = RunState::Dead;
            }
            vec![
                EngineCommand::Reap { run: run.clone() },
                EngineCommand::Publish(EventKind::AgentReaped { run }),
            ]
        }
    };
    (next, commands)
}

/// Fold one liveness fact through the health policy for a single run.
fn health_fold(
    next: &mut FleetState,
    run: &RunId,
    fact: LivenessFact,
    now_ms: u64,
) -> Vec<EngineCommand> {
    let policy = next.policy;
    let Some(h) = next.agents.get_mut(run) else {
        return vec![]; // a fact for an unknown run — nothing to fold
    };
    if h.run_state == RunState::Dead {
        return vec![]; // terminal: a Dead agent is never resurrected by a stray fact
    }
    match fact {
        LivenessFact::OutputDelta => {
            h.last_progress_ms = now_ms;
            transition(h, RunState::Working, run)
        }
        LivenessFact::TurnDone => {
            h.last_progress_ms = now_ms;
            transition(h, RunState::Idle, run)
        }
        LivenessFact::AwaitingInput { kind } => {
            // Awaiting is alive (waiting on *us*), not a stall — it resets the stall clock and is
            // surfaced separately so a human can answer (the antidote to the v1 "unanswered" leak).
            h.last_progress_ms = now_ms;
            let mut cmds = transition(h, RunState::Awaiting, run);
            cmds.push(EngineCommand::Publish(EventKind::AgentAwaitingInput {
                run: run.clone(),
                kind,
            }));
            cmds
        }
        LivenessFact::PaneDead { status: _ } => fail(h, run, now_ms, policy),
        LivenessFact::Heartbeat => {
            let elapsed = now_ms.saturating_sub(h.last_progress_ms);
            match h.run_state {
                RunState::Working | RunState::Idle if elapsed > policy.stall_ms => {
                    transition(h, RunState::Stalled, run)
                }
                RunState::Stalled if elapsed > policy.restart_ms => fail(h, run, now_ms, policy),
                _ => vec![],
            }
        }
    }
}

/// Move an agent to a new liveness state, publishing the change only on an actual transition.
fn transition(h: &mut AgentHealth, new: RunState, run: &RunId) -> Vec<EngineCommand> {
    if h.run_state == new {
        return vec![];
    }
    h.run_state = new;
    vec![EngineCommand::Publish(EventKind::AgentRunStateChanged {
        run: run.clone(),
        run_state: new,
    })]
}

/// A failure (stall past the restart timeout, or a crash): respawn in the worktree while attempts
/// remain, else escalate **Dead** (never auto-torn-down — the worktree may hold uncommitted work).
fn fail(h: &mut AgentHealth, run: &RunId, now_ms: u64, policy: HealthPolicy) -> Vec<EngineCommand> {
    if h.respawns < policy.max_respawns {
        h.respawns += 1;
        h.run_state = RunState::Working;
        h.last_progress_ms = now_ms;
        vec![
            EngineCommand::Respawn { run: run.clone() },
            EngineCommand::Publish(EventKind::AgentRespawned { run: run.clone() }),
        ]
    } else {
        h.run_state = RunState::Dead;
        vec![EngineCommand::Publish(EventKind::AgentRunStateChanged {
            run: run.clone(),
            run_state: RunState::Dead,
        })]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orc_protocol::domain::AwaitingKind;

    fn spawn(run: &str) -> EngineEvent {
        EngineEvent::AgentSpawned {
            run: RunId::new(run),
            role: AgentRole::Engineer,
            harness: Harness::Fake,
        }
    }

    fn live(run: &str, fact: LivenessFact, now_ms: u64) -> EngineEvent {
        EngineEvent::Liveness {
            run: RunId::new(run),
            fact,
            now_ms,
        }
    }

    fn fast_policy() -> HealthPolicy {
        HealthPolicy {
            stall_ms: 100,
            restart_ms: 200,
            max_respawns: 2,
            max_workers: 3,
        }
    }

    #[test]
    fn output_delta_keeps_working_and_emits_only_on_change() {
        let s0 = FleetState::default();
        let (s1, c1) = fold(&s0, spawn("a"));
        assert_eq!(s1.run_state(&RunId::new("a")), Some(RunState::Working));
        assert_eq!(c1.len(), 1); // AgentSpawned

        // An output delta while already Working emits no change (no churn).
        let (s2, c2) = fold(&s1, live("a", LivenessFact::OutputDelta, 10));
        assert!(c2.is_empty());
        assert_eq!(s2.run_state(&RunId::new("a")), Some(RunState::Working));

        // A turn-done transitions to Idle and publishes.
        let (s3, c3) = fold(&s2, live("a", LivenessFact::TurnDone, 20));
        assert_eq!(s3.run_state(&RunId::new("a")), Some(RunState::Idle));
        assert_eq!(c3.len(), 1);
    }

    #[test]
    fn awaiting_input_is_surfaced_and_not_a_stall() {
        let (s1, _) = fold(&FleetState::with_policy(fast_policy()), spawn("a"));
        let (s2, cmds) = fold(
            &s1,
            live(
                "a",
                LivenessFact::AwaitingInput {
                    kind: AwaitingKind::Question,
                },
                10,
            ),
        );
        assert_eq!(s2.run_state(&RunId::new("a")), Some(RunState::Awaiting));
        // Both a run-state change and the AgentAwaitingInput surfacing event.
        assert!(cmds.iter().any(|c| matches!(
            c,
            EngineCommand::Publish(EventKind::AgentAwaitingInput { .. })
        )));
        // A heartbeat long after does NOT stall an awaiting agent (it is alive, waiting on us).
        let (s3, c3) = fold(&s2, live("a", LivenessFact::Heartbeat, 100_000));
        assert_eq!(s3.run_state(&RunId::new("a")), Some(RunState::Awaiting));
        assert!(c3.is_empty());
    }

    #[test]
    fn stall_then_respawn_then_dead_under_virtual_time() {
        let policy = fast_policy(); // stall 100, restart 200, max_respawns 2
        let s = FleetState::with_policy(policy);
        let (mut s, _) = fold(&s, spawn("a"));
        let run = RunId::new("a");
        // progress at t=0
        let (next, _) = fold(&s, live("a", LivenessFact::OutputDelta, 0));
        s = next;

        // t=1000 (≫ stall): Stalled.
        let (next, c) = fold(&s, live("a", LivenessFact::Heartbeat, 1000));
        s = next;
        assert_eq!(s.run_state(&run), Some(RunState::Stalled));
        assert!(matches!(
            c.as_slice(),
            [EngineCommand::Publish(EventKind::AgentRunStateChanged {
                run_state: RunState::Stalled,
                ..
            })]
        ));

        // t=2000 (≫ restart): respawn #1 (Respawn effect + AgentRespawned), back to Working.
        let (next, c) = fold(&s, live("a", LivenessFact::Heartbeat, 2000));
        s = next;
        assert_eq!(s.run_state(&run), Some(RunState::Working));
        assert_eq!(s.respawns(&run), Some(1));
        assert!(c.iter().any(|x| matches!(x, EngineCommand::Respawn { .. })));

        // It stalls again (t=3000) then hits the restart timeout (t=4000): respawn #2.
        let (next, _) = fold(&s, live("a", LivenessFact::Heartbeat, 3000));
        s = next;
        let (next, _) = fold(&s, live("a", LivenessFact::Heartbeat, 4000));
        s = next;
        assert_eq!(s.respawns(&run), Some(2));
        assert_eq!(s.run_state(&run), Some(RunState::Working));

        // Once respawns are exhausted, the next stall→restart escalates Dead (never auto-torn-down).
        let (next, _) = fold(&s, live("a", LivenessFact::Heartbeat, 5000));
        s = next; // Stalled
        let (next, c) = fold(&s, live("a", LivenessFact::Heartbeat, 6000));
        s = next;
        assert_eq!(s.run_state(&run), Some(RunState::Dead));
        assert!(c.iter().any(|x| matches!(
            x,
            EngineCommand::Publish(EventKind::AgentRunStateChanged {
                run_state: RunState::Dead,
                ..
            })
        )));
    }

    #[test]
    fn a_crash_respawns_then_dies_when_exhausted() {
        let policy = HealthPolicy {
            max_respawns: 1,
            ..fast_policy()
        };
        let (s, _) = fold(&FleetState::with_policy(policy), spawn("a"));
        let run = RunId::new("a");
        // First crash → respawn.
        let (s, c) = fold(&s, live("a", LivenessFact::PaneDead { status: 1 }, 10));
        assert_eq!(s.run_state(&run), Some(RunState::Working));
        assert!(c.iter().any(|x| matches!(x, EngineCommand::Respawn { .. })));
        // Second crash (respawns exhausted) → Dead + escalate.
        let (s, _) = fold(&s, live("a", LivenessFact::PaneDead { status: 1 }, 20));
        assert_eq!(s.run_state(&run), Some(RunState::Dead));
    }

    #[test]
    fn halt_reaps_via_the_vocabulary_triple() {
        let (s, _) = fold(&FleetState::default(), spawn("a"));
        let (s, c) = fold(
            &s,
            EngineEvent::HaltRequested {
                run: RunId::new("a"),
            },
        );
        assert_eq!(s.run_state(&RunId::new("a")), Some(RunState::Dead));
        assert!(c.iter().any(|x| matches!(x, EngineCommand::Reap { .. })));
        assert!(c
            .iter()
            .any(|x| matches!(x, EngineCommand::Publish(EventKind::AgentReaped { .. }))));
    }

    #[test]
    fn over_cap_dispatch_throttles_without_failing() {
        let policy = HealthPolicy {
            max_workers: 2,
            ..fast_policy()
        };
        let mut s = FleetState::with_policy(policy);
        for run in ["a", "b"] {
            let (next, c) = fold(&s, spawn(run));
            s = next;
            assert!(!c
                .iter()
                .any(|x| matches!(x, EngineCommand::Capacity { .. })));
        }
        // The 3rd dispatch exceeds the cap → a Capacity throttle, but the run is still tracked.
        let (s, c) = fold(&s, spawn("c"));
        assert!(c
            .iter()
            .any(|x| matches!(x, EngineCommand::Capacity { .. })));
        assert_eq!(s.run_state(&RunId::new("c")), Some(RunState::Working));
    }
}
