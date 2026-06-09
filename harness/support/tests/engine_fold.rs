//! §5.4 — the engine pure-fold scaffold driving the real fleet fold, table-driven, with zero I/O.

use orc_engine::{fold, EngineCommand, EngineEvent, FleetState};
use orc_harness::apply_all;
use orc_protocol::domain::{AgentRole, EventKind, Harness, RunId, RunState};

fn spawned(run: &str) -> EngineEvent {
    EngineEvent::AgentSpawned {
        run: RunId::new(run),
        role: AgentRole::Engineer,
        harness: Harness::Fake,
    }
}

fn observed(run: &str, run_state: RunState) -> EngineEvent {
    EngineEvent::RunStateObserved {
        run: RunId::new(run),
        run_state,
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
            name: "spawn + redundant observe emits no churn",
            events: vec![spawned("a"), observed("a", RunState::Working)],
            expect_agents: 1,
            expect_commands: 1, // only the spawn published; the no-op observe is silent
        },
        Case {
            name: "spawn + real transition emits a delta",
            events: vec![spawned("a"), observed("a", RunState::Stalled)],
            expect_agents: 1,
            expect_commands: 2,
        },
        Case {
            name: "two agents, one exits",
            events: vec![
                spawned("a"),
                spawned("b"),
                EngineEvent::AgentExited {
                    run: RunId::new("b"),
                },
            ],
            expect_agents: 2,
            expect_commands: 3,
        },
    ];

    for case in cases {
        let (state, cmds): (FleetState, Vec<EngineCommand>) =
            apply_all(fold, FleetState::default(), case.events);
        assert_eq!(state.len(), case.expect_agents, "{}: agents", case.name);
        assert_eq!(cmds.len(), case.expect_commands, "{}: commands", case.name);
        // Every emitted command is a wire-event publication (the only effect the fold produces).
        for c in &cmds {
            let EngineCommand::Publish(_) = c;
        }
    }
}

#[test]
fn exit_marks_dead_and_publishes() {
    let (state, cmds) = apply_all(
        fold,
        FleetState::default(),
        vec![
            spawned("a"),
            EngineEvent::AgentExited {
                run: RunId::new("a"),
            },
        ],
    );
    assert_eq!(state.run_state(&RunId::new("a")), Some(RunState::Dead));
    let last = cmds.last().unwrap();
    let EngineCommand::Publish(event) = last;
    assert!(matches!(
        event,
        EventKind::AgentRunStateChanged {
            run_state: RunState::Dead,
            ..
        }
    ));
}
