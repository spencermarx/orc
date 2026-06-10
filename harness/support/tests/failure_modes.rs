//! §5.6 — the problematic-state failure catalogue: each of hung / zombie / stalled / orphaned /
//! unanswered is **induced** via a `fake-agent` script in real tmux and **detected** via real
//! observation. No session is left in an unknown state.

use std::collections::HashSet;
use std::io::Write;
use std::time::Duration;

use orc_harness::detect::{
    capture_contains, fake_agent_bin, frame_stable, is_alive, is_orphaned, is_zombie,
};
use orc_harness::{wait_until, TmuxFixture};
use orc_protocol::domain::{AgentRole, Harness, RunId};
use orc_supervisor::{launch, AgentLaunch};

/// Write a script to a temp file and launch a `fake-agent` running it; returns (pane_id, tempfile).
fn launch_scripted(
    fx: &TmuxFixture,
    run: &str,
    label: &str,
    script: &str,
) -> (String, tempfile::NamedTempFile) {
    let mut f = tempfile::NamedTempFile::new().unwrap();
    f.write_all(script.as_bytes()).unwrap();
    let path = f.path().to_string_lossy().into_owned();
    let spec = AgentLaunch {
        run_id: RunId::new(run),
        role: AgentRole::Engineer,
        harness: Harness::Fake,
        program: fake_agent_bin().to_string_lossy().into_owned(),
        args: vec!["--label".into(), label.into(), "--script".into(), path],
        cwd: None,
    };
    let pane = launch(fx.server(), &spec).expect("launch fake-agent");
    (pane, f)
}

#[test]
fn unanswered_question_is_detected_and_resolvable() {
    let fx = TmuxFixture::new();
    let s = fx.server();
    let script = r#"[{"step":"output","text":"need input"},{"step":"permission","prompt":"Allow edit to src/x.rs? [y/N]"},{"step":"idle"}]"#;
    let (pane, _f) = launch_scripted(&fx, "r-q", "q", script);

    // The prompt is raised and the agent is alive and quiescent on it — unanswered.
    assert!(wait_until(
        || capture_contains(s, &pane, "[y/N]").unwrap_or(false),
        Duration::from_secs(5)
    ));
    assert!(is_alive(s, &pane).unwrap());
    assert!(
        frame_stable(s, &pane, Duration::from_millis(200)).unwrap(),
        "awaiting, not emitting"
    );

    // It is *unanswered*, not hung: answering resolves it (the agent responds).
    s.send_text(&pane, "y").unwrap();
    s.send_enter(&pane).unwrap();
    assert!(wait_until(
        || capture_contains(s, &pane, "approved").unwrap_or(false),
        Duration::from_secs(5)
    ));
}

#[test]
fn hung_agent_is_detected_alive_but_frozen() {
    let fx = TmuxFixture::new();
    let s = fx.server();
    let script = r#"[{"step":"output","text":"PHASE-A working"},{"step":"hang"}]"#;
    let (pane, _f) = launch_scripted(&fx, "r-hung", "hung", script);

    assert!(wait_until(
        || capture_contains(s, &pane, "PHASE-A").unwrap_or(false),
        Duration::from_secs(5)
    ));
    // Hung = alive, frozen (frame stable), not at a prompt, and never a zombie.
    assert!(is_alive(s, &pane).unwrap());
    assert!(
        frame_stable(s, &pane, Duration::from_millis(300)).unwrap(),
        "hung: frozen frame"
    );
    assert!(
        !capture_contains(s, &pane, "[y/N]").unwrap(),
        "not an awaiting prompt"
    );
    assert!(!is_zombie(s, &pane).unwrap(), "alive, not dead");
}

#[test]
fn stalled_agent_is_quiescent_then_recovers() {
    let fx = TmuxFixture::new();
    let s = fx.server();
    // A transient stall: emits, goes quiet, then recovers — distinct from a permanent hang.
    let script = r#"[{"step":"output","text":"PHASE-A"},{"step":"idle","ms":800},{"step":"output","text":"PHASE-B recovered"},{"step":"idle"}]"#;
    let (pane, _f) = launch_scripted(&fx, "r-stall", "stall", script);

    assert!(wait_until(
        || capture_contains(s, &pane, "PHASE-A").unwrap_or(false),
        Duration::from_secs(5)
    ));
    // The stall signal: quiescent while alive.
    assert!(is_alive(s, &pane).unwrap());
    assert!(
        frame_stable(s, &pane, Duration::from_millis(200)).unwrap(),
        "stalled: stopped emitting"
    );
    // Unlike a hang, it recovers — observably distinct.
    assert!(wait_until(
        || capture_contains(s, &pane, "PHASE-B").unwrap_or(false),
        Duration::from_secs(5)
    ));
}

#[test]
fn zombie_pane_lingers_after_crash() {
    let fx = TmuxFixture::new();
    let s = fx.server();
    let script = r#"[{"step":"output","text":"about to crash"},{"step":"crash","code":1}]"#;
    let (pane, _f) = launch_scripted(&fx, "r-zombie", "zombie", script);

    // The process exits, but the pane lingers (remain-on-exit) and is discoverable — never silently
    // gone, never mistaken for alive.
    assert!(wait_until(
        || is_zombie(s, &pane).unwrap_or(false),
        Duration::from_secs(5)
    ));
    assert!(!is_alive(s, &pane).unwrap());
    assert!(
        s.find_pane_by_run("r-zombie").unwrap().is_some(),
        "zombie still reconcilable"
    );
}

#[test]
fn orphaned_pane_is_detected_against_the_known_set() {
    let fx = TmuxFixture::new();
    let s = fx.server();
    let script = r#"[{"step":"output","text":"orphan alive"},{"step":"idle"}]"#;
    let (pane, _f) = launch_scripted(&fx, "r-orphan", "orphan", script);

    assert!(wait_until(
        || capture_contains(s, &pane, "orphan alive").unwrap_or(false),
        Duration::from_secs(5)
    ));

    // An empty known-set (as after a daemon restart that lost in-memory state) → orphaned.
    let none: HashSet<String> = HashSet::new();
    assert!(
        is_orphaned(s, &pane, &none).unwrap(),
        "unknown run id → orphaned"
    );

    // Once reconciled into the known set, it is no longer an orphan.
    let known: HashSet<String> = HashSet::from(["r-orphan".to_string()]);
    assert!(!is_orphaned(s, &pane, &known).unwrap());
}
