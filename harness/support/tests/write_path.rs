//! §6 — the correctness-first write path in **real tmux**: readiness-gated named-buffer bracketed
//! paste with a separate submit, the per-pane single-writer queue with distinct buffers, and
//! permission answering via the recorded grammar (verified; fail-safe to a human). No sleeps.

use std::io::Write;
use std::sync::Arc;
use std::time::Duration;

use orc_protocol::domain::{AgentRole, AwaitingKind, Harness, PromptAnswer, RunId};
use orc_supervisor::{
    answer_prompt, deliver_prompt, launch, AgentLaunch, AnswerOutcome, TmuxServer, WriteQueue,
};

use orc_harness::{fake_agent_bin, wait_until, TmuxFixture};

const T: Duration = Duration::from_secs(10);

fn shows(server: &TmuxServer, pane: &str, needle: &str) -> bool {
    server
        .capture_pane(pane)
        .map(|f| f.contains(needle))
        .unwrap_or(false)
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

#[test]
fn multiline_prompt_submits_only_on_the_explicit_key() {
    let fx = TmuxFixture::new();
    let server = fx.server();
    let (pane, _f) = launch_scripted(
        server,
        "r-submit",
        r#"[{"step":"await_keys","pattern":"ENDLINE"},{"step":"idle"}]"#,
        &[],
    );
    assert!(wait_until(|| shows(server, &pane, "ready for input"), T));

    // Load + bracketed-paste a multi-line prompt — but DO NOT submit yet.
    let buffer = orc_supervisor::buffer_name(&pane);
    server.load_buffer(&buffer, "alpha\nbeta\nENDLINE").unwrap();
    server.paste_buffer_bracketed(&pane, &buffer).unwrap();

    // Without the explicit submit keystroke, the agent must NOT have received a submission — the
    // interior newlines of the paste do not submit line-by-line.
    assert!(
        !wait_until(
            || shows(server, &pane, "received submission"),
            Duration::from_millis(500)
        ),
        "a multi-line paste must not submit before the explicit submit key"
    );

    // The separate submit keystroke completes the submission.
    server.send_key(&pane, "Enter").unwrap();
    assert!(
        wait_until(|| shows(server, &pane, "received submission"), T),
        "the whole block is submitted by the separate submit keystroke"
    );
}

#[test]
fn large_prompt_avoids_argv_limits() {
    let fx = TmuxFixture::new();
    let server = fx.server();
    let (pane, _f) = launch_scripted(
        server,
        "r-large",
        r#"[{"step":"await_keys","pattern":"TAILSENTINEL"},{"step":"idle"}]"#,
        &[],
    );
    assert!(wait_until(|| shows(server, &pane, "ready for input"), T));

    // A prompt far larger than a single-arg limit (MAX_ARG_STRLEN ~128 KiB), as many lines so it
    // exceeds the limit without exceeding the terminal's per-line canonical buffer — delivered from
    // stdin via load-buffer, never argv.
    let big: String = (0..8000)
        .map(|i| format!("line-{i:05} filler payload"))
        .chain(std::iter::once("TAILSENTINEL".to_string()))
        .collect::<Vec<_>>()
        .join("\n");
    assert!(big.len() > 130_000, "prompt exceeds the single-arg limit");
    deliver_prompt(server, &pane, &big, "Enter", || true, T).expect("deliver large prompt");
    assert!(
        wait_until(|| shows(server, &pane, "received submission"), T),
        "a >argv-limit prompt is delivered via stdin with no truncation/escaping error"
    );
}

#[test]
fn bracketed_paste_disabled_delivers_safely() {
    let fx = TmuxFixture::new();
    let server = fx.server();
    // The harness has NOT requested bracketed-paste mode (2004).
    let (pane, _f) = launch_scripted(
        server,
        "r-nobp",
        r#"[{"step":"await_keys","pattern":"ENDLINE"},{"step":"idle"}]"#,
        &["--no-bracketed-paste"],
    );
    assert!(wait_until(|| shows(server, &pane, "ready for input"), T));

    deliver_prompt(server, &pane, "alpha\nbeta\nENDLINE", "Enter", || true, T)
        .expect("deliver to a bracketed-paste-disabled harness");
    assert!(
        wait_until(|| shows(server, &pane, "received submission"), T),
        "delivery still arrives intact for a bracketed-paste-disabled harness"
    );
}

#[test]
fn delivery_waits_for_readiness_not_a_sleep() {
    let fx = TmuxFixture::new();
    let server = fx.server();
    // The pane is busy (spinner) before it reaches its ready prompt.
    let (pane, _f) = launch_scripted(
        server,
        "r-ready",
        r#"[{"step":"spinner","ticks":10},{"step":"await_keys","pattern":"GO"},{"step":"idle"}]"#,
        &[],
    );
    // Delivery waits on a readiness *condition* (the ready prompt), not a timer.
    deliver_prompt(
        server,
        &pane,
        "GO",
        "Enter",
        || shows(server, &pane, "ready for input"),
        T,
    )
    .expect("deliver after readiness");
    assert!(wait_until(
        || shows(server, &pane, "received submission"),
        T
    ));
}

#[test]
fn concurrent_deliveries_to_different_panes_do_not_collide() {
    let fx = TmuxFixture::new();
    let server = Arc::new(fx.server().clone());
    let queue = Arc::new(WriteQueue::new());

    let (pane_a, _fa) = launch_scripted(
        &server,
        "r-pa",
        r#"[{"step":"await_keys","pattern":"DONE-A"},{"step":"output","text":"CONFIRM-A"},{"step":"idle"}]"#,
        &[],
    );
    let (pane_b, _fb) = launch_scripted(
        &server,
        "r-pb",
        r#"[{"step":"await_keys","pattern":"DONE-B"},{"step":"output","text":"CONFIRM-B"},{"step":"idle"}]"#,
        &[],
    );
    assert!(wait_until(|| shows(&server, &pane_a, "ready for input"), T));
    assert!(wait_until(|| shows(&server, &pane_b, "ready for input"), T));

    // Deliver to both panes concurrently — distinct per-pane named buffers must not collide.
    let (sa, qa, pa) = (server.clone(), queue.clone(), pane_a.clone());
    let (sb, qb, pb) = (server.clone(), queue.clone(), pane_b.clone());
    let ta = std::thread::spawn(move || {
        qa.deliver(&sa, &pa, "filler-A\nDONE-A", "Enter", || true, T)
            .unwrap()
    });
    let tb = std::thread::spawn(move || {
        qb.deliver(&sb, &pb, "filler-B\nDONE-B", "Enter", || true, T)
            .unwrap()
    });
    ta.join().unwrap();
    tb.join().unwrap();

    // Each pane received its OWN prompt (no cross-contamination from a shared buffer).
    assert!(wait_until(|| shows(&server, &pane_a, "CONFIRM-A"), T));
    assert!(wait_until(|| shows(&server, &pane_b, "CONFIRM-B"), T));
}

#[test]
fn single_writer_queue_serializes_same_pane() {
    let fx = TmuxFixture::new();
    let server = Arc::new(fx.server().clone());
    let queue = Arc::new(WriteQueue::new());
    // The agent reads two submissions in order, then confirms.
    let (pane, _f) = launch_scripted(
        &server,
        "r-serial",
        r#"[{"step":"await_keys","pattern":"P1"},{"step":"await_keys","pattern":"P2"},{"step":"output","text":"BOTH-RECEIVED"},{"step":"idle"}]"#,
        &[],
    );
    assert!(wait_until(|| shows(&server, &pane, "ready for input"), T));

    // Two writers race on the same pane; the single-writer queue serializes their load→paste→submit
    // so neither corrupts the other's buffer.
    let (s1, q1, p1) = (server.clone(), queue.clone(), pane.clone());
    let (s2, q2, p2) = (server.clone(), queue.clone(), pane.clone());
    let t1 = std::thread::spawn(move || q1.deliver(&s1, &p1, "P1", "Enter", || true, T).unwrap());
    let t2 = std::thread::spawn(move || q2.deliver(&s2, &p2, "P2", "Enter", || true, T).unwrap());
    t1.join().unwrap();
    t2.join().unwrap();

    assert!(
        wait_until(|| shows(&server, &pane, "BOTH-RECEIVED"), T),
        "both prompts delivered intact under serialized concurrent writers"
    );
}

#[test]
fn permission_answered_via_grammar_and_verified() {
    let fx = TmuxFixture::new();
    let server = fx.server();
    let dir = tempfile::tempdir().unwrap();
    let cassette = dir.path().join("fake.json");
    orc_cassette::builtin(Harness::Fake)
        .unwrap()
        .save(&cassette)
        .unwrap();
    let (pane, _f) = launch_scripted(
        server,
        "r-perm",
        r#"[{"step":"permission","prompt":"x"},{"step":"idle"}]"#,
        &["--cassette", &cassette.to_string_lossy()],
    );
    assert!(wait_until(|| shows(server, &pane, "[y/N]"), T));

    let adapter = orc_supervisor::Adapter::fake(fake_agent_bin().to_string_lossy().into_owned());
    // Approve via the recorded grammar → verified against the resulting pane state ("approved").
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
    assert!(shows(server, &pane, "approved"));
}

#[test]
fn unrecognized_prompt_fails_safe_pressing_nothing() {
    let fx = TmuxFixture::new();
    let server = fx.server();
    let dir = tempfile::tempdir().unwrap();
    let cassette = dir.path().join("fake.json");
    orc_cassette::builtin(Harness::Fake)
        .unwrap()
        .save(&cassette)
        .unwrap();
    let (pane, _f) = launch_scripted(
        server,
        "r-failsafe",
        r#"[{"step":"permission","prompt":"x"},{"step":"idle"}]"#,
        &["--cassette", &cassette.to_string_lossy()],
    );
    assert!(wait_until(|| shows(server, &pane, "[y/N]"), T));

    let adapter = orc_supervisor::Adapter::fake(fake_agent_bin().to_string_lossy().into_owned());
    // The fake's recorded grammar covers Permission, not Menu — answering a Menu fails safe, pressing
    // nothing (never a blind Enter that could select a destructive default).
    let outcome = answer_prompt(
        server,
        &adapter,
        &pane,
        AwaitingKind::Menu,
        &PromptAnswer::Approve,
        Duration::from_millis(300),
    )
    .unwrap();
    assert_eq!(outcome, AnswerOutcome::FailSafe);
    // The prompt is still unanswered (no key was pressed): the agent has not resolved it.
    assert!(shows(server, &pane, "[y/N]"));
    assert!(!shows(server, &pane, "approved"));
}
