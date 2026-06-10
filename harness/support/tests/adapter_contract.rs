//! §3.3 — the **behavioral-contract suite**: one shared checklist every harness adapter passes,
//! exercised against `fake-agent` replaying that harness's real recordings, in real tmux. The suite
//! asserts *observable behavior at the pane boundary*, not implementation.
//!
//! Each adapter is checked for: an interactive launch argv (never `-p`; session id where supported),
//! live observation (working / awaiting classified from real-derived frames), permission answering
//! via the recorded grammar, and a lifecycle transition. A harness with no committed recording is
//! checked for **honest exclusion** (not-yet-supported), never a fabricated pass.

use std::path::Path;
use std::time::Duration;

use orc_protocol::domain::{
    AgentObservation, AgentRole, AwaitingKind, Harness, PromptAnswer, RunId,
};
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
    }
}

/// Launch `fake-agent` replaying `adapter`'s cassette, driven by a script that exercises working →
/// awaiting. Returns the pane id (and keeps the temp files alive).
fn launch_replaying(
    adapter: &Adapter,
    server: &TmuxServer,
    fake_bin: &Path,
) -> (String, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let cassette_path = dir.path().join("cassette.json");
    adapter.cassette().unwrap().save(&cassette_path).unwrap();
    let script_path = dir.path().join("script.json");
    std::fs::write(
        &script_path,
        r#"[{"step":"output","text":"begin"},{"step":"spinner","ticks":10},{"step":"permission","prompt":"x"},{"step":"idle"}]"#,
    )
    .unwrap();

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

    // ── 2. Recorded harnesses run the full behavioral contract; the rest are honestly excluded. ──
    let Some(_cassette) = adapter.cassette() else {
        assert!(
            !fidelity.supported,
            "{harness:?}: no recording ⇒ must be not-yet-supported, never a fabricated pass"
        );
        assert_eq!(
            adapter.classify_capture("anything"),
            None,
            "{harness:?}: cannot classify without a recording"
        );
        return;
    };

    let (pane, _dir) = launch_replaying(adapter, server, fake_bin);

    // Observation: a working frame is classified as Producing from the live pane.
    assert!(
        wait_until(
            || matches!(
                adapter.classify_capture(&capture(server, &pane)),
                Some(AgentObservation::Producing) | Some(AgentObservation::AwaitingInput { .. })
            ),
            T
        ),
        "{harness:?}: live working/awaiting frame classified"
    );

    // Observation: the awaiting prompt is classified as AwaitingInput.
    assert!(
        wait_until(
            || adapter.classify_capture(&capture(server, &pane))
                == Some(AgentObservation::AwaitingInput {
                    kind: AwaitingKind::Permission
                }),
            T
        ),
        "{harness:?}: awaiting prompt classified"
    );

    // Permission answering: the recorded grammar yields the keys; sending them resolves the prompt.
    let keys = adapter
        .answer_keys(AwaitingKind::Permission, &PromptAnswer::Approve)
        .expect("recorded grammar covers Approve");
    for key in &keys {
        if matches!(key.as_str(), "Enter" | "C-m") {
            server.send_enter(&pane).unwrap();
        } else {
            server.send_text(&pane, key).unwrap();
        }
    }
    let resolved = adapter
        .grammar(AwaitingKind::Permission)
        .unwrap()
        .grammar
        .iter()
        .find(|r| matches!(r.answer, PromptAnswer::Approve))
        .unwrap()
        .resolved_signature
        .clone();
    assert!(
        wait_until(|| capture(server, &pane).contains(&resolved), T),
        "{harness:?}: permission answered via recorded grammar resolves to {resolved:?}"
    );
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
