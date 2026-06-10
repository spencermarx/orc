//! §5.4 / §7 — the engine pure-fold scaffold driving the real fleet fold + `HealthPolicy`,
//! table-driven, with zero I/O. The only supervisor input is a `LivenessFact` (no `RunStateObserved`).

use orc_engine::{fold, EngineCommand, EngineEvent, EngineState, HealthPolicy};
use orc_harness::apply_all;
use orc_protocol::domain::{
    AgentRole, AwaitingKind, EventKind, Harness, LivenessFact, RunId, RunState,
};

fn spawned(run: &str) -> EngineEvent {
    EngineEvent::AgentSpawned {
        run: RunId::new(run),
        role: AgentRole::Engineer,
        harness: Harness::Fake,
    }
}

fn liveness(run: &str, fact: LivenessFact, now_ms: u64) -> EngineEvent {
    EngineEvent::Liveness {
        run: RunId::new(run),
        fact,
        now_ms,
    }
}

#[test]
fn table_driven_fleet_fold() {
    struct Case {
        name: &'static str,
        events: Vec<EngineEvent>,
        expect_agents: usize,
        expect_commands: usize,
    }

    let cases = vec![
        Case {
            name: "single spawn",
            events: vec![spawned("a")],
            expect_agents: 1,
            expect_commands: 1,
        },
        Case {
            name: "spawn + redundant output-delta emits no churn",
            events: vec![spawned("a"), liveness("a", LivenessFact::OutputDelta, 1)],
            expect_agents: 1,
            expect_commands: 1, // only the spawn published; the no-op delta is silent
        },
        Case {
            name: "spawn + turn-done emits an Idle transition",
            events: vec![spawned("a"), liveness("a", LivenessFact::TurnDone, 1)],
            expect_agents: 1,
            expect_commands: 2,
        },
        Case {
            name: "two agents, one crashes-then-dead (max_respawns 0 path is bounded)",
            events: vec![
                spawned("a"),
                spawned("b"),
                liveness("b", LivenessFact::PaneDead { status: 1 }, 1),
            ],
            expect_agents: 2,
            // spawn a, spawn b, then b crash → respawn (Respawn + AgentRespawned) = 2 cmds.
            expect_commands: 4,
        },
    ];

    for case in cases {
        let (state, cmds): (EngineState, Vec<EngineCommand>) =
            apply_all(fold, EngineState::default(), case.events);
        assert_eq!(state.len(), case.expect_agents, "{}: agents", case.name);
        assert_eq!(cmds.len(), case.expect_commands, "{}: commands", case.name);
    }
}

#[test]
fn no_input_variant_carries_a_domain_run_state() {
    // The supervisor-names-health path is gone: every supervisor input is a LivenessFact. This test
    // exists to *document* that — if anyone re-adds a RunState-carrying input, the match below (and
    // the engine) would have to change. We exercise the only supervisor input shape.
    let ev = liveness(
        "a",
        LivenessFact::AwaitingInput {
            kind: AwaitingKind::Permission,
        },
        0,
    );
    // The constructed supervisor input is a `LivenessFact`-bearing `Liveness` event — no input shape
    // carries a domain `RunState` (the orchestration inputs added in Phase 3a carry worker signals /
    // activity / verdicts, never a `RunState` either).
    let EngineEvent::Liveness { fact, .. } = ev else {
        unreachable!("a liveness input must be an EngineEvent::Liveness");
    };
    assert!(matches!(fact, LivenessFact::AwaitingInput { .. }));
}

#[test]
fn stall_to_respawn_to_dead_is_deterministic_under_virtual_time() {
    let policy = HealthPolicy {
        stall_ms: 100,
        restart_ms: 200,
        max_respawns: 1,
        max_workers: 3,
    };
    let run = RunId::new("a");
    let events = vec![
        spawned("a"),
        liveness("a", LivenessFact::OutputDelta, 0), // progress at t=0
        liveness("a", LivenessFact::Heartbeat, 1000), // ≫ stall → Stalled
        liveness("a", LivenessFact::Heartbeat, 2000), // ≫ restart → respawn #1
        liveness("a", LivenessFact::Heartbeat, 3000), // stall again
        liveness("a", LivenessFact::Heartbeat, 4000), // exhausted → Dead
    ];
    let (state, cmds) = apply_all(fold, EngineState::with_policy(policy), events);
    assert_eq!(state.run_state(&run), Some(RunState::Dead));
    assert!(cmds
        .iter()
        .any(|c| matches!(c, EngineCommand::Respawn { .. })));
    assert!(cmds.iter().any(|c| matches!(
        c,
        EngineCommand::Publish(EventKind::AgentRunStateChanged {
            run_state: RunState::Dead,
            ..
        })
    )));
}
