//! The cassette **recorder** (§2.1/§2.3) — captures a [`Cassette`] from a program driven in **real
//! tmux**, so a harness's ready/working/awaiting frames and its permission grammar are *recorded from
//! reality*, never hand-authored.
//!
//! [`record_fake`] records the `fake-agent` binary (whose behavior is its own source of truth). The
//! same primitives drive the gated real-CLI lane: launch the real CLI, capture its observable frames,
//! and verify the recorded grammar by executing each answer. Recording is an explicit, on-demand step
//! (the committed cassettes are fixtures); the gated lane re-records to guard against drift.

use std::io::Write;
use std::path::Path;
use std::time::Duration;

use anyhow::{bail, Context, Result};
use orc_cassette::{
    AwaitingKind, Cassette, Frame, GrammarRule, PromptAnswer, PromptCassette, Provenance, SCHEMA,
};
use orc_protocol::domain::{AgentRole, Harness, RunId};
use orc_supervisor::{launch, AgentLaunch, TmuxServer};
use tempfile::NamedTempFile;

use crate::wait::wait_until;

/// How long a recorder capture step waits for a signature to appear before failing loudly.
const REC_TIMEOUT: Duration = Duration::from_secs(10);

/// Capture the pane and return the first line containing `needle` (trailing spaces trimmed).
pub fn line_containing(server: &TmuxServer, pane: &str, needle: &str) -> Result<Option<String>> {
    let frame = server.capture_pane(pane)?;
    Ok(frame
        .lines()
        .find(|l| l.contains(needle))
        .map(|l| l.trim_end().to_string()))
}

/// Wait until the pane shows `needle`, then return the line containing it.
fn await_line(server: &TmuxServer, pane: &str, needle: &str) -> Result<String> {
    let ok = wait_until(
        || {
            line_containing(server, pane, needle)
                .ok()
                .flatten()
                .is_some()
        },
        REC_TIMEOUT,
    );
    if !ok {
        bail!("recorder: signature {needle:?} never appeared in pane {pane}");
    }
    line_containing(server, pane, needle)?.with_context(|| format!("capture {needle:?}"))
}

/// Launch `fake-agent` running `script` in a fresh pane; the returned tempfile must outlive the pane.
fn launch_fake(
    server: &TmuxServer,
    fake_bin: &Path,
    run: &str,
    script: &str,
) -> Result<(String, NamedTempFile)> {
    let mut f = NamedTempFile::new()?;
    f.write_all(script.as_bytes())?;
    let spec = AgentLaunch {
        run_id: RunId::new(run),
        role: AgentRole::Engineer,
        harness: Harness::Fake,
        program: fake_bin.to_string_lossy().into_owned(),
        args: vec!["--script".into(), f.path().to_string_lossy().into_owned()],
        cwd: None,
    };
    let pane = launch(server, &spec)?;
    Ok((pane, f))
}

/// Record a genuine `fake` cassette by driving the `fake-agent` binary through its observable states
/// in real tmux and capturing each frame + the permission grammar (verified by execution).
pub fn record_fake(server: &TmuxServer, fake_bin: &Path) -> Result<Cassette> {
    let script = r#"[
        {"step":"output","text":"fake-agent ready for input"},
        {"step":"spinner","ticks":6},
        {"step":"permission","prompt":"Allow edit to src/x.rs? [y/N]"},
        {"step":"idle"}
    ]"#;

    // Pass 1 — capture ready/working/permission frames, then verify the Approve answer.
    let (pane_a, _f_a) = launch_fake(server, fake_bin, "rec-fake-approve", script)?;
    let ready_line = await_line(server, &pane_a, "ready for input")?;
    let working_line = await_line(server, &pane_a, "thinking")?;
    let permission_line = await_line(server, &pane_a, "[y/N]")?;
    server.send_text(&pane_a, "y")?;
    server.send_enter(&pane_a)?;
    let approved_line = await_line(server, &pane_a, "approved")?;

    // Pass 2 — verify the Deny answer against a fresh pane.
    let (pane_d, _f_d) = launch_fake(server, fake_bin, "rec-fake-deny", script)?;
    await_line(server, &pane_d, "[y/N]")?;
    server.send_text(&pane_d, "n")?;
    server.send_enter(&pane_d)?;
    let denied_line = await_line(server, &pane_d, "denied")?;

    Ok(Cassette {
        harness: Harness::Fake,
        schema: SCHEMA,
        provenance: Provenance {
            recorded_from_real_cli: true,
            note: "recorded from the fake-agent binary in real tmux (its behavior is its own \
                   source of truth)"
                .into(),
        },
        ready: Frame {
            render: ready_line,
            signature: "ready for input".into(),
        },
        working: vec![Frame {
            render: working_line,
            signature: "thinking".into(),
        }],
        prompts: vec![PromptCassette {
            kind: AwaitingKind::Permission,
            frame: Frame {
                render: permission_line,
                signature: "[y/N]".into(),
            },
            grammar: vec![
                GrammarRule {
                    answer: PromptAnswer::Approve,
                    keys: vec!["y".into(), "Enter".into()],
                    resolved_signature: signature_of(&approved_line, "approved"),
                },
                GrammarRule {
                    answer: PromptAnswer::Deny,
                    keys: vec!["n".into(), "Enter".into()],
                    resolved_signature: signature_of(&denied_line, "denied"),
                },
            ],
        }],
        structured: None,
    })
}

/// The minimal stable substring used as a captured frame's signature.
fn signature_of(_line: &str, needle: &str) -> String {
    needle.to_string()
}
