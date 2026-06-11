//! §4 — agent-supervision in **real tmux**: interactive launch in the worktree (never `-p`), the
//! per-pane watchdog/heartbeat from real activity, and the orphan/zombie reaper. No sleeps
//! (frame-stability `wait_until`); real collaborators throughout.

use std::collections::HashSet;
use std::io::Write;
use std::time::Duration;

use orc_protocol::domain::{AgentObservation, AgentRole, Harness, RunId};
use orc_supervisor::{
    launch, orphans, pane_is_gone, reconcile_orphans, teardown, AgentLaunch, OrphanDisposition,
    TmuxServer, Watchdog,
};

use orc_harness::{fake_agent_bin, wait_until, GitFixture, TmuxFixture};
use orcd::TmuxAgentHost;

const T: Duration = Duration::from_secs(10);

fn launch_scripted(
    server: &TmuxServer,
    run: &str,
    script: &str,
    cwd: Option<std::path::PathBuf>,
) -> (String, tempfile::NamedTempFile) {
    let mut f = tempfile::NamedTempFile::new().unwrap();
    f.write_all(script.as_bytes()).unwrap();
    let spec = AgentLaunch {
        run_id: RunId::new(run),
        role: AgentRole::Engineer,
        harness: Harness::Fake,
        program: fake_agent_bin().to_string_lossy().into_owned(),
        args: vec!["--script".into(), f.path().to_string_lossy().into_owned()],
        cwd,
    };
    let pane = launch(server, &spec).expect("launch fake-agent");
    (pane, f)
}

#[test]
fn interactive_launch_runs_in_the_worktree_cwd() {
    // The host launches an agent interactively in its git worktree as cwd, via the adapter (never -p).
    let fx = TmuxFixture::new();
    let git = GitFixture::new().unwrap();
    let worktree = git.path().to_path_buf();

    let host = TmuxAgentHost::new(fx.server().clone(), fake_agent_bin())
        .with_workdir(Some(worktree.clone()));
    let run = format!("run-{}", "wt");
    let pane = {
        use orc_api::{AgentHost, LaunchRequest};
        host.launch(&LaunchRequest {
            run_id: run.clone(),
            harness: Harness::Fake,
            role: AgentRole::Engineer,
            label: "build".into(),
            persona: orc_protocol::domain::PersonaRef::Role(AgentRole::Engineer),
            cwd: None,
            project_root: None,
            knobs: orc_api::LaunchKnobs::default(),
        })
        .expect("interactive launch")
    };

    // The pane's cwd is the worktree (canonicalize: macOS /tmp → /private/tmp).
    let want = std::fs::canonicalize(&worktree).unwrap();
    assert!(
        wait_until(
            || fx
                .server()
                .pane_current_path(&pane)
                .ok()
                .and_then(|p| std::fs::canonicalize(p).ok())
                == Some(want.clone()),
            T
        ),
        "interactive agent launched in its worktree cwd"
    );
    assert!(fx.server().find_pane_by_run(&run).unwrap().is_some());
}

#[test]
fn watchdog_heartbeats_when_quiet_and_output_deltas_on_activity() {
    let fx = TmuxFixture::new();
    let server = fx.server();
    // Output once, then go quiet.
    let script = r#"[{"step":"output","text":"PHASE-A working"},{"step":"idle"}]"#;
    let (pane, _f) = launch_scripted(server, "r-wd", script, None);

    let mut wd = Watchdog::new(0);
    // Wait for the output, then the activity epoch has advanced → OutputDelta.
    assert!(wait_until(
        || server
            .capture_pane(&pane)
            .map(|f| f.contains("PHASE-A"))
            .unwrap_or(false),
        T
    ));
    let a1 = server.window_activity(&pane).unwrap();
    assert!(a1 > 0);
    assert_eq!(
        wd.tick(a1),
        orc_protocol::domain::LivenessFact::OutputDelta,
        "new output → OutputDelta"
    );

    // Now quiet: the activity epoch is stable across ticks → Heartbeat (alive but silent). The engine,
    // not the watchdog, decides whether this silence is a stall.
    let a2 = server.window_activity(&pane).unwrap();
    assert_eq!(
        wd.tick(a2),
        orc_protocol::domain::LivenessFact::Heartbeat,
        "silence → Heartbeat, never a supervisor 'Stalled'"
    );
}

#[test]
fn observe_yields_typed_observations_and_death_is_authoritative() {
    let fx = TmuxFixture::new();
    let server = fx.server();
    let host = TmuxAgentHost::new(server.clone(), fake_agent_bin());

    // A pane that raises a permission prompt then idles — observe should see AwaitingInput.
    let dir = tempfile::tempdir().unwrap();
    let cassette_path = dir.path().join("fake.json");
    orc_cassette::builtin(Harness::Fake)
        .unwrap()
        .save(&cassette_path)
        .unwrap();
    let script_path = dir.path().join("s.json");
    std::fs::write(
        &script_path,
        r#"[{"step":"spinner","ticks":4},{"step":"permission","prompt":"x"},{"step":"idle"}]"#,
    )
    .unwrap();
    let spec = AgentLaunch {
        run_id: RunId::new("r-obs"),
        role: AgentRole::Engineer,
        harness: Harness::Fake,
        program: fake_agent_bin().to_string_lossy().into_owned(),
        args: vec![
            "--cassette".into(),
            cassette_path.to_string_lossy().into_owned(),
            "--script".into(),
            script_path.to_string_lossy().into_owned(),
        ],
        cwd: None,
    };
    let pane = launch(server, &spec).unwrap();

    use orc_api::AgentHost;
    assert!(
        wait_until(
            || matches!(
                host.observe(&pane).unwrap(),
                Some(AgentObservation::AwaitingInput { .. })
            ),
            T
        ),
        "observe yields AwaitingInput from the live prompt"
    );

    // A crashed pane is observed as Exited, authoritatively, never live.
    let crash = r#"[{"step":"output","text":"bye"},{"step":"crash","code":3}]"#;
    let (cpane, _cf) = launch_scripted(server, "r-crash", crash, None);
    assert!(
        wait_until(
            || matches!(
                host.observe(&cpane).unwrap(),
                Some(AgentObservation::Exited { status: 3 })
            ),
            T
        ),
        "a crash is observed as Exited{{status}}, never live"
    );
    assert!(!host.is_alive(&cpane).unwrap());
}

#[test]
fn teardown_leaves_no_pane_or_process() {
    let fx = TmuxFixture::new();
    let server = fx.server();
    let (pane, _f) = launch_scripted(server, "r-teardown", r#"[{"step":"idle"}]"#, None);
    let pid = server.pane_info(&pane).unwrap().unwrap().pid;
    assert!(server.has_pane(&pane).unwrap());

    teardown(server, &pane).unwrap();

    assert!(
        wait_until(|| pane_is_gone(server, &pane).unwrap_or(false), T),
        "teardown removes the pane"
    );
    // The child process is gone too (kill -0 fails).
    assert!(
        wait_until(
            || std::process::Command::new("kill")
                .args(["-0", &pid.to_string()])
                .output()
                .map(|o| !o.status.success())
                .unwrap_or(true),
            T
        ),
        "teardown leaves no child process"
    );
}

#[test]
fn prior_run_orphans_are_reconciled_never_ignored() {
    let fx = TmuxFixture::new();
    let server = fx.server();

    // A live orphan from a "prior run" (its run id is not in the known set after a restart).
    let (_live_pane, _lf) = launch_scripted(server, "r-orphan-live", r#"[{"step":"idle"}]"#, None);
    // A dead orphan (crashed, pane lingers via remain-on-exit).
    let (dead_pane, _df) = launch_scripted(
        server,
        "r-orphan-dead",
        r#"[{"step":"crash","code":1}]"#,
        None,
    );
    assert!(wait_until(
        || server.pane_is_dead(&dead_pane).unwrap_or(false),
        T
    ));

    let known: HashSet<String> = HashSet::new();
    // Both are detected as orphans (run id unknown).
    assert!(wait_until(
        || orphans(server, &known).map(|o| o.len()).unwrap_or(0) >= 2,
        T
    ));

    let dispositions = reconcile_orphans(server, &known).unwrap();
    // The live one is adopted (re-tracked), the dead one is reaped — neither silently ignored.
    assert!(dispositions
        .iter()
        .any(|d| *d == OrphanDisposition::Adopted("r-orphan-live".into())));
    assert!(dispositions
        .iter()
        .any(|d| *d == OrphanDisposition::Reaped("r-orphan-dead".into())));
    // The reaped dead orphan leaves no pane behind.
    assert!(
        wait_until(|| pane_is_gone(server, &dead_pane).unwrap_or(false), T),
        "a reaped orphan leaves no leaked pane"
    );
}
