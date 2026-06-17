//! §3.3 — the **behavioral-contract suite**: one shared checklist every harness adapter passes,
//! exercised against `fake-agent` replaying that harness's real recordings, in real tmux. The suite
//! asserts *observable behavior at the pane boundary*, not implementation, and **degrades honestly**:
//! it checks exactly the signals each harness's cassette recorded (e.g. capture-only harnesses detect
//! *working* via the activity watchdog rather than a cassette signature, so a cassette without a
//! working frame is not faulted for lacking one).
//!
//! A harness with no committed recording is checked for **honest exclusion** (not-yet-supported),
//! never a fabricated pass.

use std::path::Path;
use std::time::Duration;

use orc_cassette::AwaitingKind;
use orc_protocol::domain::{AgentObservation, AgentRole, Harness, RunId};
use orc_supervisor::{adapters, Adapter, AdapterLaunch, HarnessAdapter, TmuxServer};

use orc_harness::{fake_agent_bin, wait_until, TmuxFixture};

const T: Duration = Duration::from_secs(10);
const SESSION: &str = "11111111-1111-1111-1111-111111111111";

fn capture(server: &TmuxServer, pane: &str) -> String {
    server.capture_pane(pane).unwrap_or_default()
}

fn launch_spec() -> AdapterLaunch<'static> {
    AdapterLaunch {
        worktree: Some(Path::new("/tmp/wt")),
        persona: Some("you are an engineer"),
        session_id: Some(SESSION),
        transcript: None,
        label: "contract",
        role: AgentRole::Engineer,
        yolo: false,
        yolo_flags: &[],
        agent_flags: &[],
    }
}

/// The fake-agent script step that raises a prompt of a given kind (so fake renders the cassette's
/// recorded prompt frame for that kind).
fn prompt_step(kind: AwaitingKind) -> Option<&'static str> {
    match kind {
        AwaitingKind::Permission => Some(r#"{"step":"permission","prompt":"x"}"#),
        AwaitingKind::Menu => Some(r#"{"step":"menu","prompt":"x"}"#),
        AwaitingKind::Question => Some(r#"{"step":"question","text":"x"}"#),
        AwaitingKind::Unknown => None,
    }
}

/// Build a replay script from a cassette: a spinner (only if a working frame was recorded), then one
/// step per recorded prompt, then idle.
fn replay_script(adapter: &Adapter) -> String {
    let cassette = adapter.cassette().unwrap();
    let mut steps: Vec<String> = Vec::new();
    if !cassette.working.is_empty() {
        steps.push(r#"{"step":"spinner","ticks":10}"#.to_string());
    }
    for p in &cassette.prompts {
        if let Some(step) = prompt_step(p.kind) {
            steps.push(step.to_string());
        }
    }
    steps.push(r#"{"step":"idle"}"#.to_string());
    format!("[{}]", steps.join(","))
}

fn launch_replaying(
    adapter: &Adapter,
    server: &TmuxServer,
    fake_bin: &Path,
) -> (String, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let cassette_path = dir.path().join("cassette.json");
    adapter.cassette().unwrap().save(&cassette_path).unwrap();
    let script_path = dir.path().join("script.json");
    std::fs::write(&script_path, replay_script(adapter)).unwrap();

    let spec = orc_supervisor::AgentLaunch {
        run_id: RunId::new(format!("contract-{:?}", adapter.harness())),
        role: AgentRole::Engineer,
        harness: Harness::Fake,
        program: fake_bin.to_string_lossy().into_owned(),
        args: vec![
            "--cassette".into(),
            cassette_path.to_string_lossy().into_owned(),
            "--script".into(),
            script_path.to_string_lossy().into_owned(),
        ],
        cwd: None,
    };
    let pane = orc_supervisor::launch(server, &spec).expect("launch fake-agent replaying cassette");
    (pane, dir)
}

/// The shared behavioral contract for one adapter.
fn run_contract(adapter: &Adapter, server: &TmuxServer, fake_bin: &Path) {
    let harness = adapter.harness();

    // ── 1. Interactive launch argv (never -p; session id only where supported). ──
    let cmd = adapter.spawn_command(&launch_spec());
    assert!(cmd.is_interactive(), "{harness:?}: interactive launch only");
    let fidelity = adapter.fidelity();
    assert_eq!(
        cmd.args.iter().any(|a| a == SESSION),
        fidelity.mints_session_id,
        "{harness:?}: session-id presence must match the fidelity matrix"
    );

    // ── 2. No recording ⇒ honest exclusion (not-yet-supported, classifies nothing). ──
    let Some(cassette) = adapter.cassette().cloned() else {
        assert!(
            !fidelity.supported,
            "{harness:?}: no recording ⇒ must be not-yet-supported, never a fabricated pass"
        );
        assert_eq!(adapter.classify_capture("anything"), None);
        return;
    };
    assert!(fidelity.supported, "{harness:?}: recorded ⇒ supported");

    // ── 3. The adapter recognizes its OWN recorded signatures (pure). ──
    assert_eq!(
        adapter.classify_capture(&cassette.ready.render),
        Some(AgentObservation::TurnComplete),
        "{harness:?}: the recorded ready frame classifies as idle/turn-complete"
    );
    for p in &cassette.prompts {
        // The recorded prompt classifies as exactly the option-bearing detail the cassette defines: a
        // menu with recorded options → `Menu{options}`; a menu the recording could not segment → the
        // documented `Unknown` fail-safe (still awaiting, just not blindly answerable).
        assert_eq!(
            adapter.classify_capture(&p.frame.render),
            Some(AgentObservation::AwaitingInput { detail: p.detail() }),
            "{harness:?}: the recorded {:?} prompt classifies as its detail",
            p.kind
        );
        // The recorded grammar covers its own first answer (Approve for a trust menu / permission, a
        // Choice for the enumerated fake menu) — answering keys off the kind + grammar, not the detail.
        let answer = &p
            .grammar
            .first()
            .expect("a recorded prompt carries answer grammar")
            .answer;
        assert!(
            adapter.answer_keys(p.kind, answer).is_some(),
            "{harness:?}: the recorded grammar covers its own answer for {:?}",
            p.kind
        );
    }

    // ── 4. Live replay at the pane boundary (cassette-driven; indistinguishable from the real CLI). ──
    let (pane, _dir) = launch_replaying(adapter, server, fake_bin);

    // A recorded working frame is classified Producing from the live pane (capture-only harnesses
    // without one detect working via the watchdog, so we only assert when it was recorded).
    if !cassette.working.is_empty() {
        assert!(
            wait_until(
                || adapter.classify_capture(&capture(server, &pane))
                    == Some(AgentObservation::Producing),
                T
            ),
            "{harness:?}: live working frame classified Producing"
        );
    }

    // Each recorded prompt is detected live, answered via the recorded grammar, and (where the
    // recording captured a distinct resolved frame) verified.
    for p in &cassette.prompts {
        let kind = p.kind;
        let detail = p.detail();
        assert!(
            wait_until(
                || adapter.classify_capture(&capture(server, &pane))
                    == Some(AgentObservation::AwaitingInput {
                        detail: detail.clone()
                    }),
                T
            ),
            "{harness:?}: live {kind:?} prompt classified as its detail"
        );
        // Answer via the recorded grammar's first rule (Approve for a trust menu / permission; a Choice
        // for the enumerated fake menu) — keyed off the kind + grammar, not the observed detail.
        let answer = p
            .grammar
            .first()
            .expect("a recorded prompt carries answer grammar")
            .answer
            .clone();
        let keys = adapter
            .answer_keys(kind, &answer)
            .expect("recorded grammar covers its own answer");
        for key in &keys {
            if matches!(key.as_str(), "Enter" | "C-m") {
                server.send_enter(&pane).unwrap();
            } else {
                server.send_text(&pane, key).unwrap();
            }
        }
        let resolved = p.rule_for(&answer).unwrap().resolved_signature.clone();
        if !resolved.is_empty() {
            assert!(
                wait_until(|| capture(server, &pane).contains(&resolved), T),
                "{harness:?}: {kind:?} answered via recorded grammar resolves to {resolved:?}"
            );
        }
    }
}

#[test]
fn every_adapter_passes_the_behavioral_contract() {
    let fx = TmuxFixture::new();
    let server = fx.server();
    let bin = fake_agent_bin();
    let bin_str = bin.to_string_lossy().into_owned();

    for adapter in adapters(bin_str) {
        run_contract(&adapter, server, &bin);
    }
}

#[test]
fn the_supported_set_is_all_four_plus_fake() {
    // The adapter registry covers exactly the Phase-1 supported set (one adapter per known harness).
    let bin = fake_agent_bin().to_string_lossy().into_owned();
    let harnesses: Vec<Harness> = adapters(bin).iter().map(|a| a.harness()).collect();
    for h in [
        Harness::Claude,
        Harness::Codex,
        Harness::Gemini,
        Harness::OpenCode,
        Harness::Fake,
    ] {
        assert!(harnesses.contains(&h), "missing adapter for {h:?}");
    }
}
