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
    parse_menu_options, AwaitingKind, Cassette, Frame, GrammarRule, PromptAnswer, PromptCassette,
    Provenance, SCHEMA,
};
use orc_protocol::domain::{AgentRole, Harness, RunId};
use orc_supervisor::{harness_token, launch, AgentLaunch, TmuxServer};
use tempfile::NamedTempFile;

use crate::wait::wait_until;

/// How long a recorder capture step waits for a signature to appear before failing loudly. Generous,
/// because a real CLI's startup can be network-backed + slow (e.g. gemini fetches plan info ~8s).
const REC_TIMEOUT: Duration = Duration::from_secs(25);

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

    // Pass 3 — record a **menu with enumerated options** (BF-1): the fake renders the menu prompt, the
    // recorder captures the real frame and segments its options via the same parser the adapter uses
    // (recorded-from-real, never invented), then answers via the choice grammar.
    let menu_script = r#"[
        {"step":"output","text":"fake-agent ready for input"},
        {"step":"menu","prompt":"How should I proceed?\n  1. Apply the change\n  2. Skip this file\n  3. Abort the task"},
        {"step":"idle"}
    ]"#;
    let (pane_m, _f_m) = launch_fake(server, fake_bin, "rec-fake-menu", menu_script)?;
    await_line(server, &pane_m, "How should I proceed?")?;
    // Capture the full menu frame (the option lines span multiple rows) and segment its options.
    let menu_frame = server.capture_pane(&pane_m)?;
    let menu_options = parse_menu_options(&menu_frame);
    if menu_options.is_empty() {
        bail!("recorder: the fake menu frame segmented to zero options:\n{menu_frame}");
    }
    let menu_render = menu_frame
        .lines()
        .skip_while(|l| !l.contains("How should I proceed?"))
        .take_while(|l| !l.trim().is_empty())
        .collect::<Vec<_>>()
        .join("\n");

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
        prompts: vec![
            PromptCassette {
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
                // A permission prompt records no menu options.
                options: vec![],
            },
            PromptCassette {
                kind: AwaitingKind::Menu,
                frame: Frame {
                    render: menu_render,
                    signature: "How should I proceed?".into(),
                },
                // The choice grammar: a `Choice{index}` answer; the write path substitutes the chosen
                // 1-based index for the recorded exemplar's `1`.
                grammar: vec![GrammarRule {
                    answer: PromptAnswer::Choice { index: 0 },
                    keys: vec!["1".into(), "Enter".into()],
                    resolved_signature: String::new(),
                }],
                // The enumerated options segmented from the real menu frame (recorded, not invented).
                options: menu_options,
            },
        ],
        structured: None,
    })
}

/// The minimal stable substring used as a captured frame's signature.
fn signature_of(_line: &str, needle: &str) -> String {
    needle.to_string()
}

// ── Real-CLI recording (§2.1/§2.3) ──────────────────────────────────────────────────────────────
//
// The recipe encodes how to reach each harness's observable states — the startup trust/permission
// menu (if any) and its dismissal, and the idle ready signature — all derived from observing the real
// CLI. The recorder drives the live CLI in real tmux, captures the genuine frames, and records the
// menu answer grammar. No live LLM turn is required: the *working* signal is detected at runtime by
// the activity watchdog (`window_activity`), so a cassette needs only the ready frame + the menu
// grammar, both observable at startup. The gated lane re-runs this to guard against drift.

/// How to record one harness from its real CLI.
pub struct RealRecipe {
    pub harness: Harness,
    /// The program to launch (resolved path or PATH name).
    pub program: String,
    pub args: Vec<String>,
    /// A stable substring of the startup trust/permission menu, if the CLI shows one.
    pub trust_menu_sig: Option<&'static str>,
    /// The kind of the startup menu.
    pub trust_kind: AwaitingKind,
    /// Keys that approve/dismiss the trust menu (option 1 is typically pre-selected → `Enter`).
    pub approve_keys: Vec<&'static str>,
    /// Keys that select the deny option (arrow-navigate then confirm) — recorded structurally, not
    /// executed (executing would quit the session).
    pub deny_keys: Vec<&'static str>,
    /// A stable substring of the idle ready prompt the CLI settles at.
    pub ready_sig: &'static str,
    pub observation_source: orc_protocol::domain::ObservationSource,
}

/// Resolve a harness's real-CLI program: its PATH name, with the known `opencode` fallback location
/// (`~/.opencode/bin/opencode`) since opencode installs off-PATH.
pub fn real_cli_program(harness: Harness) -> Option<String> {
    let name = match harness {
        Harness::Claude => "claude",
        Harness::Codex => "codex",
        Harness::Gemini => "gemini",
        Harness::OpenCode => "opencode",
        Harness::Fake => return None,
    };
    if on_path(name) {
        return Some(name.to_string());
    }
    // opencode commonly installs to ~/.opencode/bin.
    if harness == Harness::OpenCode {
        if let Some(home) = std::env::var_os("HOME") {
            let p = Path::new(&home).join(".opencode/bin/opencode");
            if p.exists() {
                return Some(p.to_string_lossy().into_owned());
            }
        }
    }
    None
}

fn on_path(name: &str) -> bool {
    std::process::Command::new("sh")
        .arg("-c")
        .arg(format!("command -v {name}"))
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
}

/// The Phase-1 recipes for recording the real CLIs (derived from observing each at the pane boundary).
pub fn real_recipes() -> Vec<RealRecipe> {
    use orc_protocol::domain::ObservationSource;
    let mut recipes = Vec::new();
    if let Some(program) = real_cli_program(Harness::Claude) {
        recipes.push(RealRecipe {
            harness: Harness::Claude,
            program,
            args: vec![],
            trust_menu_sig: Some("trust this folder"),
            trust_kind: AwaitingKind::Menu,
            approve_keys: vec!["Enter"],
            deny_keys: vec!["Down", "Enter"],
            ready_sig: "shift+tab to cycle",
            // Claude emits hooks + a transcript JSONL — the structured substrate.
            observation_source: ObservationSource::Structured,
        });
    }
    if let Some(program) = real_cli_program(Harness::Codex) {
        recipes.push(RealRecipe {
            harness: Harness::Codex,
            program,
            args: vec![],
            trust_menu_sig: Some("Do you trust the contents"),
            trust_kind: AwaitingKind::Menu,
            approve_keys: vec!["Enter"],
            deny_keys: vec!["Down", "Enter"],
            ready_sig: "OpenAI Codex",
            observation_source: ObservationSource::Capture,
        });
    }
    if let Some(program) = real_cli_program(Harness::Gemini) {
        recipes.push(RealRecipe {
            harness: Harness::Gemini,
            program,
            args: vec![],
            trust_menu_sig: Some("Do you trust the files"),
            trust_kind: AwaitingKind::Menu,
            // Option 1 ("Trust folder") is pre-selected (●) → Enter.
            approve_keys: vec!["Enter"],
            deny_keys: vec!["Down", "Down", "Enter"],
            ready_sig: "Type your message",
            observation_source: ObservationSource::Capture,
        });
    }
    if let Some(program) = real_cli_program(Harness::OpenCode) {
        recipes.push(RealRecipe {
            harness: Harness::OpenCode,
            program,
            args: vec![],
            // opencode's TUI shows no startup trust gate; its idle prompt is the "Ask anything" box.
            trust_menu_sig: None,
            trust_kind: AwaitingKind::Menu,
            approve_keys: vec![],
            deny_keys: vec![],
            ready_sig: "Ask anything",
            observation_source: ObservationSource::Capture,
        });
    }
    recipes
}

/// Record a genuine cassette from a real CLI per `recipe`: launch it in a throwaway worktree, capture
/// the startup menu (recording its answer grammar) and dismiss it, then capture the idle ready frame.
pub fn record_real(server: &TmuxServer, recipe: &RealRecipe) -> Result<Cassette> {
    let workdir = tempfile::tempdir().context("temp worktree")?;
    let args: Vec<String> = recipe.args.clone();
    let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let pane = server.spawn_pane(
        &format!("rec-{:?}", recipe.harness),
        "engineer",
        harness_token(recipe.harness),
        Some(&workdir.path().to_string_lossy()),
        &recipe.program,
        &arg_refs,
    )?;

    let mut prompts = Vec::new();
    if let Some(menu_sig) = recipe.trust_menu_sig {
        let menu_line = await_line(server, &pane, menu_sig)?;
        // Segment the menu's enumerated options from the **full** captured frame (recorded-from-real,
        // never invented). A trust frame the parser cannot segment yields an empty list — the adapter
        // then fails safe to `Unknown` for that prompt (the documented BF-1 fail-safe), never a guess.
        let menu_frame = server.capture_pane(&pane)?;
        let options = parse_menu_options(&menu_frame);
        // Approve resolves to the idle ready frame; record that as the resolved signature.
        prompts.push(PromptCassette {
            kind: recipe.trust_kind,
            frame: Frame {
                render: menu_line,
                signature: menu_sig.to_string(),
            },
            grammar: vec![
                GrammarRule {
                    answer: PromptAnswer::Approve,
                    keys: recipe.approve_keys.iter().map(|s| s.to_string()).collect(),
                    resolved_signature: recipe.ready_sig.to_string(),
                },
                GrammarRule {
                    answer: PromptAnswer::Deny,
                    keys: recipe.deny_keys.iter().map(|s| s.to_string()).collect(),
                    resolved_signature: String::new(),
                },
            ],
            options,
        });
        // Dismiss the trust gate (execute the Approve grammar) to reach the ready prompt.
        for key in &recipe.approve_keys {
            send_key_or_text(server, &pane, key)?;
        }
    }

    let ready_line = await_line(server, &pane, recipe.ready_sig)?;
    let cassette = Cassette {
        harness: recipe.harness,
        schema: SCHEMA,
        provenance: Provenance {
            recorded_from_real_cli: true,
            note: format!(
                "recorded from the real {:?} CLI in tmux (startup → ready); working is detected at \
                 runtime via the activity watchdog",
                recipe.harness
            ),
        },
        ready: Frame {
            render: ready_line,
            signature: recipe.ready_sig.to_string(),
        },
        working: vec![],
        prompts,
        structured: None,
    };
    // Tear the recording pane down so no real-CLI process leaks.
    let _ = server.kill_pane(&pane);
    Ok(cassette)
}

fn send_key_or_text(server: &TmuxServer, pane: &str, key: &str) -> Result<()> {
    let is_key = matches!(
        key,
        "Enter" | "Tab" | "Escape" | "Space" | "BSpace" | "Up" | "Down" | "Left" | "Right"
    ) || key.contains('-');
    if is_key {
        server.send_key(pane, key)
    } else {
        server.send_text(pane, key)
    }
}
