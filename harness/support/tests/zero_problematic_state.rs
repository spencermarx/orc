//! §7.3 / §7.4 — the **zero-problematic-state** proof. Each of the five failure modes (hung, zombie,
//! stalled, orphaned, unanswered) is **induced in real tmux** by `fake-agent` and driven to a
//! **defined exit** (resolve / respawn / reap / escalate) by the engine's `HealthPolicy` under
//! **virtualized time**. The supervisor emits **only** raw `LivenessFact`s — never a domain-health
//! state (§7.3); the engine names health.
//!
//! No session is ever left in an unknown state.

use std::collections::HashSet;
use std::io::Write;
use std::time::Duration;

use orc_engine::{fold, EngineCommand, EngineEvent, EngineState, HealthPolicy};
use orc_protocol::domain::{
    AgentRole, AwaitingDetail, AwaitingKind, EventKind, Harness, LivenessFact, PromptAnswer, RunId,
    RunState,
};
use orc_supervisor::{
    answer_prompt, launch, reconcile_orphans, AgentLaunch, AnswerOutcome, OrphanDisposition,
    TmuxServer,
};

use orc_harness::{fake_agent_bin, wait_until, TmuxFixture};
use orcd::TmuxAgentHost;

const T: Duration = Duration::from_secs(10);

/// A fast health policy so the stall/restart/dead progression is exercised under virtualized time.
fn fast_policy() -> HealthPolicy {
    HealthPolicy {
        stall_ms: 100,
        restart_ms: 200,
        max_respawns: 1,
    }
}

fn launch_scripted(
    server: &TmuxServer,
    run: &str,
    script: &str,
    extra: &[&str],
) -> (String, tempfile::NamedTempFile) {
    let mut f = tempfile::NamedTempFile::new().unwrap();
    f.write_all(script.as_bytes()).unwrap();
    let mut args: Vec<String> = vec!["--script".into(), f.path().to_string_lossy().into_owned()];
    args.extend(extra.iter().map(|s| s.to_string()));
    let spec = AgentLaunch {
        run_id: RunId::new(run),
        role: AgentRole::Engineer,
        harness: Harness::Fake,
        program: fake_agent_bin().to_string_lossy().into_owned(),
        args,
        cwd: None,
    };
    (launch(server, &spec).expect("launch fake-agent"), f)
}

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

/// §7.3 — every observable signal the supervisor produces is a `LivenessFact`, never a `RunState`.
/// (The type system guarantees `liveness()`'s return; this exercises the real values for live,
/// awaiting, and dead agents.)
#[test]
fn supervisor_emits_only_liveness_facts_never_health() {
    let fx = TmuxFixture::new();
    let server = fx.server();
    let host = TmuxAgentHost::new(server.clone(), fake_agent_bin());
    use orc_api::AgentHost;

    // A crashed agent → PaneDead fact (not "Dead" the health state).
    let (dead, _df) = launch_scripted(server, "r-fact-dead", r#"[{"step":"crash","code":2}]"#, &[]);
    assert!(wait_until(
        || server.pane_is_dead(&dead).unwrap_or(false),
        T
    ));
    assert!(matches!(
        host.liveness(&dead).unwrap(),
        LivenessFact::PaneDead { status: 2 }
    ));

    // An awaiting agent → AwaitingInput fact (not "Awaiting" the health state).
    let dir = tempfile::tempdir().unwrap();
    let cassette = dir.path().join("fake.json");
    orc_cassette::builtin(Harness::Fake)
        .unwrap()
        .save(&cassette)
        .unwrap();
    let (await_pane, _af) = launch_scripted(
        server,
        "r-fact-await",
        r#"[{"step":"permission","prompt":"x"},{"step":"idle"}]"#,
        &["--cassette", &cassette.to_string_lossy()],
    );
    assert!(wait_until(
        || matches!(
            host.liveness(&await_pane).ok(),
            Some(LivenessFact::AwaitingInput { .. })
        ),
        T
    ));
}

#[test]
fn hung_agent_is_detected_and_escalated_dead() {
    let fx = TmuxFixture::new();
    let server = fx.server();
    let host = TmuxAgentHost::new(server.clone(), fake_agent_bin());
    use orc_api::AgentHost;

    // Induce: emit, then hang (alive, frozen, not at a prompt).
    let (pane, _f) = launch_scripted(
        server,
        "r-hung",
        r#"[{"step":"output","text":"PHASE-A"},{"step":"hang"}]"#,
        &[],
    );
    assert!(wait_until(
        || server
            .capture_pane(&pane)
            .map(|f| f.contains("PHASE-A"))
            .unwrap_or(false),
        T
    ));
    // Real detection: once frozen, the supervisor reports Heartbeat (alive but silent) — never a
    // self-decided "Stalled".
    assert!(
        wait_until(
            || matches!(host.liveness(&pane).ok(), Some(LivenessFact::Heartbeat)),
            T
        ),
        "a hung agent reads as Heartbeat (silence), not a health verdict"
    );

    // Defined exit: the engine escalates the silence under virtualized time — Stalled → respawn →
    // Dead — never leaving it hung-but-unnoticed.
    let events = vec![
        spawn("r-hung"),
        live("r-hung", LivenessFact::OutputDelta, 0),
        live("r-hung", LivenessFact::Heartbeat, 1_000), // > stall → Stalled
        live("r-hung", LivenessFact::Heartbeat, 2_000), // > restart → respawn #1
        live("r-hung", LivenessFact::Heartbeat, 3_000), // stall again
        live("r-hung", LivenessFact::Heartbeat, 4_000), // exhausted → Dead
    ];
    let (state, cmds) =
        orc_harness::apply_all(fold, EngineState::with_policy(fast_policy()), events);
    assert_eq!(state.run_state(&RunId::new("r-hung")), Some(RunState::Dead));
    assert!(cmds
        .iter()
        .any(|c| matches!(c, EngineCommand::Respawn { .. })));
}

#[test]
fn zombie_crash_is_detected_and_escalated() {
    let fx = TmuxFixture::new();
    let server = fx.server();
    let host = TmuxAgentHost::new(server.clone(), fake_agent_bin());
    use orc_api::AgentHost;

    let (pane, _f) = launch_scripted(
        server,
        "r-zombie",
        r#"[{"step":"output","text":"bye"},{"step":"crash","code":1}]"#,
        &[],
    );
    assert!(wait_until(
        || server.pane_is_dead(&pane).unwrap_or(false),
        T
    ));
    // Real detection: a `remain-on-exit` zombie reads as PaneDead (never mistaken for live).
    let fact = host.liveness(&pane).unwrap();
    assert!(matches!(fact, LivenessFact::PaneDead { status: 1 }));

    // Defined exit: the engine respawns (bounded), then escalates Dead when exhausted.
    let events = vec![
        spawn("r-zombie"),
        live("r-zombie", fact.clone(), 10), // crash → respawn #1
        live("r-zombie", LivenessFact::PaneDead { status: 1 }, 20), // exhausted → Dead
    ];
    let (state, cmds) =
        orc_harness::apply_all(fold, EngineState::with_policy(fast_policy()), events);
    assert_eq!(
        state.run_state(&RunId::new("r-zombie")),
        Some(RunState::Dead)
    );
    assert!(cmds
        .iter()
        .any(|c| matches!(c, EngineCommand::Respawn { .. })));
}

#[test]
fn transient_stall_recovers_without_a_false_kill() {
    let fx = TmuxFixture::new();
    let server = fx.server();
    // Induce: emit, go quiet, then recover — distinct from a permanent hang.
    let (pane, _f) = launch_scripted(
        server,
        "r-stall",
        r#"[{"step":"output","text":"PHASE-A"},{"step":"idle","ms":400},{"step":"output","text":"PHASE-B"},{"step":"idle"}]"#,
        &[],
    );
    assert!(wait_until(
        || server
            .capture_pane(&pane)
            .map(|f| f.contains("PHASE-A"))
            .unwrap_or(false),
        T
    ));
    // Real: it genuinely recovers (PHASE-B appears) — a transient stall, not a hang.
    assert!(wait_until(
        || server
            .capture_pane(&pane)
            .map(|f| f.contains("PHASE-B"))
            .unwrap_or(false),
        T
    ));

    // Defined exit: a transient stall is marked Stalled, then a fresh output delta returns it to
    // Working — never falsely killed.
    let events = vec![
        spawn("r-stall"),
        live("r-stall", LivenessFact::OutputDelta, 0),
        live("r-stall", LivenessFact::Heartbeat, 1_000), // > stall → Stalled
        live("r-stall", LivenessFact::OutputDelta, 1_100), // recovered → Working
    ];
    let (state, _cmds) =
        orc_harness::apply_all(fold, EngineState::with_policy(fast_policy()), events);
    assert_eq!(
        state.run_state(&RunId::new("r-stall")),
        Some(RunState::Working)
    );
}

#[test]
fn orphaned_pane_is_reconciled_never_ignored() {
    let fx = TmuxFixture::new();
    let server = fx.server();
    // A prior-run orphan (its run id is unknown to the current daemon).
    let (_pane, _f) = launch_scripted(server, "r-orphan", r#"[{"step":"idle"}]"#, &[]);
    assert!(wait_until(
        || server
            .find_pane_by_run("r-orphan")
            .map(|p| p.is_some())
            .unwrap_or(false),
        T
    ));
    let known: HashSet<String> = HashSet::new();
    let dispositions = reconcile_orphans(server, &known).unwrap();
    // Defined exit: a live orphan is adopted (re-tracked), never silently ignored.
    assert!(dispositions
        .iter()
        .any(|d| *d == OrphanDisposition::Adopted("r-orphan".into())));
}

#[test]
fn unanswered_prompt_is_surfaced_and_answerable() {
    let fx = TmuxFixture::new();
    let server = fx.server();
    let host = TmuxAgentHost::new(server.clone(), fake_agent_bin());
    use orc_api::AgentHost;

    let dir = tempfile::tempdir().unwrap();
    let cassette = dir.path().join("fake.json");
    orc_cassette::builtin(Harness::Fake)
        .unwrap()
        .save(&cassette)
        .unwrap();
    let (pane, _f) = launch_scripted(
        server,
        "r-unanswered",
        r#"[{"step":"permission","prompt":"x"},{"step":"idle"}]"#,
        &["--cassette", &cassette.to_string_lossy()],
    );
    assert!(wait_until(
        || server
            .capture_pane(&pane)
            .map(|f| f.contains("[y/N]"))
            .unwrap_or(false),
        T
    ));

    // Real detection: the supervisor reports AwaitingInput (not silently stuck).
    let fact = host.liveness(&pane).unwrap();
    assert!(matches!(
        fact,
        LivenessFact::AwaitingInput {
            detail: AwaitingDetail::Permission
        }
    ));

    // Defined exit (1): the engine surfaces it for a human (AgentAwaitingInput) — never an unnoticed
    // unanswered leak.
    let events = vec![spawn("r-unanswered"), live("r-unanswered", fact, 10)];
    let (state, cmds) =
        orc_harness::apply_all(fold, EngineState::with_policy(fast_policy()), events);
    assert_eq!(
        state.run_state(&RunId::new("r-unanswered")),
        Some(RunState::Awaiting)
    );
    assert!(cmds.iter().any(|c| matches!(
        c,
        EngineCommand::Publish(EventKind::AgentAwaitingInput { .. })
    )));

    // Defined exit (2): it is answerable — answering via the recorded grammar resolves it.
    let adapter = orc_supervisor::Adapter::fake(fake_agent_bin().to_string_lossy().into_owned());
    let outcome = answer_prompt(
        server,
        &adapter,
        &pane,
        AwaitingKind::Permission,
        &PromptAnswer::Approve,
        T,
    )
    .unwrap();
    assert_eq!(outcome, AnswerOutcome::Verified);
}
