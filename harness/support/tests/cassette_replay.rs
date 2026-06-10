//! §2.2 — `fake-agent` replays a cassette recorded from the real binary, indistinguishable at the
//! pane boundary. Real tmux throughout; no sleeps (frame-stability `wait_until`).
//!
//! The `record → replay → verify` loop *is* the classicist substitution: we record the only
//! nondeterministic collaborator (the agent's output) from reality, then replay it deterministically.

use std::io::Write;
use std::time::Duration;

use orc_cassette::Cassette;
use orc_harness::{fake_agent_bin, record_fake, wait_until, TmuxFixture};
use orc_protocol::domain::{AgentRole, Harness, RunId};
use orc_supervisor::{launch, AgentLaunch, TmuxServer};

const T: Duration = Duration::from_secs(10);

fn contains(server: &TmuxServer, pane: &str, needle: &str) -> bool {
    server
        .capture_pane(pane)
        .map(|f| f.contains(needle))
        .unwrap_or(false)
}

/// Launch a fake-agent replaying `cassette` while driven by a sequence `script`.
fn launch_replay(
    server: &TmuxServer,
    run: &str,
    cassette_path: &str,
    script: &str,
) -> (String, tempfile::NamedTempFile) {
    let mut f = tempfile::NamedTempFile::new().unwrap();
    f.write_all(script.as_bytes()).unwrap();
    let spec = AgentLaunch {
        run_id: RunId::new(run),
        role: AgentRole::Engineer,
        harness: Harness::Fake,
        program: fake_agent_bin().to_string_lossy().into_owned(),
        args: vec![
            "--cassette".into(),
            cassette_path.to_owned(),
            "--script".into(),
            f.path().to_string_lossy().into_owned(),
        ],
        cwd: None,
    };
    let pane = launch(server, &spec).expect("launch fake-agent --cassette");
    (pane, f)
}

#[test]
fn fake_cassette_records_then_replays_at_the_pane_boundary() {
    let fx = TmuxFixture::new();
    let server = fx.server();
    let bin = fake_agent_bin();

    // ── Record a genuine cassette from the fake-agent binary (its behavior is its own truth). ──
    let cassette = record_fake(server, &bin).expect("record fake cassette");
    assert!(
        cassette.provenance.recorded_from_real_cli,
        "a genuine recording, not a hand-authored stub"
    );
    assert_eq!(cassette.harness, Harness::Fake);
    let perm = cassette
        .prompt(orc_cassette::AwaitingKind::Permission)
        .expect("recorded a permission prompt");
    let ready_sig = cassette.ready.signature.clone();
    let working_sig = cassette.working[0].signature.clone();
    let perm_sig = perm.frame.signature.clone();
    let approve_resolved = perm.grammar[0].resolved_signature.clone();

    // ── Save it and replay through a NEW fake-agent --cassette run. ──
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("fake.json");
    cassette.save(&path).unwrap();
    let path_str = path.to_string_lossy().into_owned();

    // Round-trip the saved file too (it is the committed-fixture form).
    assert_eq!(Cassette::load(&path).unwrap(), cassette);

    let script = r#"[
        {"step":"output","text":"begin"},
        {"step":"spinner","ticks":8},
        {"step":"permission","prompt":"placeholder — cassette supplies the real frame"},
        {"step":"idle"}
    ]"#;
    let (pane, _f) = launch_replay(server, "replay-fake", &path_str, script);

    // The replayed pane shows the recorded ready + working + permission signatures.
    assert!(
        wait_until(|| contains(server, &pane, &ready_sig), T),
        "ready signature {ready_sig:?} replayed"
    );
    assert!(
        wait_until(|| contains(server, &pane, &working_sig), T),
        "working signature {working_sig:?} replayed"
    );
    assert!(
        wait_until(|| contains(server, &pane, &perm_sig), T),
        "permission signature {perm_sig:?} replayed"
    );

    // Answering via the recorded grammar keys closes the loop: the resolved signature appears.
    server.send_text(&pane, "y").unwrap();
    server.send_enter(&pane).unwrap();
    assert!(
        wait_until(|| contains(server, &pane, &approve_resolved), T),
        "grammar-driven answer resolves to {approve_resolved:?}"
    );
}

#[test]
fn unrecognized_answer_does_not_resolve() {
    // A grammar-driven answer is recognized; an answer outside the grammar must NOT print a resolved
    // signature (the write path's post-answer verification would then fail safe to a human).
    let fx = TmuxFixture::new();
    let server = fx.server();
    let bin = fake_agent_bin();
    let cassette = record_fake(server, &bin).expect("record fake cassette");

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("fake.json");
    cassette.save(&path).unwrap();

    let script = r#"[{"step":"permission","prompt":"x"},{"step":"idle"}]"#;
    let (pane, _f) = launch_replay(
        server,
        "replay-unrecognized",
        &path.to_string_lossy(),
        script,
    );
    assert!(wait_until(|| contains(server, &pane, "[y/N]"), T));
    // An answer the grammar does not cover.
    server.send_text(&pane, "maybe").unwrap();
    server.send_enter(&pane).unwrap();
    assert!(
        wait_until(|| contains(server, &pane, "unrecognized"), T),
        "out-of-grammar answer is not silently accepted"
    );
    assert!(!contains(server, &pane, "approved"));
}
