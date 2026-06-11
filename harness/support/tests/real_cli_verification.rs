//! §2.3 — the **gated, periodic real-CLI verification lane**. Gated by `ORC_REAL_AGENT_SMOKE=1`;
//! **never blocks CI**. It re-records each supported harness from its real CLI and asserts the
//! committed cassette's signatures still appear at the pane boundary — so the adapter + `fake-agent`
//! replay cannot silently diverge from reality. When it flags drift, re-run the `record_cassettes`
//! generator.
//!
//! Verification is by **signature presence**, not exact-frame equality: a CLI's banner carries
//! version-specific noise, but the stable signatures (the trust-menu text, the idle prompt marker)
//! must persist. `fake` is verified exactly (its binary is fully deterministic). A harness without a
//! committed recording is honestly not-yet-supported and skipped, never faked.

use orc_cassette::{builtin, Cassette};
use orc_harness::{
    cassette_dir, fake_agent_bin, real_cli_program, real_recipes, record_fake, record_real,
    wait_until, TmuxFixture,
};
use orc_protocol::domain::Harness;

fn gated() -> bool {
    std::env::var("ORC_REAL_AGENT_SMOKE").is_ok()
}

#[test]
fn fake_cassette_matches_the_real_binary() {
    if !gated() {
        eprintln!("real-cli-verification: skipped (set ORC_REAL_AGENT_SMOKE=1)");
        return;
    }
    let fx = TmuxFixture::new();
    let fresh = record_fake(fx.server(), &fake_agent_bin()).expect("re-record fake");
    let committed =
        Cassette::load(&cassette_dir().join("fake.json")).expect("committed fake cassette");
    assert_eq!(
        fresh, committed,
        "fake-agent drifted from its committed cassette — re-run the record_cassettes generator"
    );
    assert_eq!(builtin(Harness::Fake).unwrap(), committed);
}

#[test]
fn recorded_real_clis_still_match_reality_by_signature() {
    if !gated() {
        eprintln!("real-cli-verification: skipped (set ORC_REAL_AGENT_SMOKE=1)");
        return;
    }
    for recipe in real_recipes() {
        let harness = recipe.harness;
        let Some(committed) = builtin(harness) else {
            eprintln!("{harness:?}: no committed cassette — not yet supported");
            continue;
        };
        let fx = TmuxFixture::new();
        let fresh = record_real(fx.server(), &recipe)
            .unwrap_or_else(|e| panic!("{harness:?}: re-record failed — {e}"));
        // The stable signatures must persist (renders may carry version noise; the gated lane guards
        // the signatures the adapter actually matches on).
        assert_eq!(
            fresh.ready.signature, committed.ready.signature,
            "{harness:?}: ready signature drifted from reality — re-record"
        );
        assert_eq!(
            fresh.prompts.len(),
            committed.prompts.len(),
            "{harness:?}: recorded prompt set drifted"
        );
        for (a, b) in fresh.prompts.iter().zip(&committed.prompts) {
            assert_eq!(
                a.frame.signature, b.frame.signature,
                "{harness:?}: prompt signature drift"
            );
            assert_eq!(a.kind, b.kind, "{harness:?}: prompt kind drift");
        }
        eprintln!("{harness:?}: verified against the real CLI ✓");
    }
}

/// The committed domain-signal markers (recorded from a real Claude reviewer run — the
/// wire-agent-domain-signals spike) must parse as the one `DomainSignal` union, and `fake-agent`'s
/// emitter must produce byte-identical lines for the same values — the replay bar IS the recording.
/// Ungated: it verifies committed fixtures against the typed schema, no CLI needed.
#[test]
fn committed_domain_signal_markers_parse_and_pin_the_replay_shape() {
    use orc_protocol::domain::{DomainSignal, ReviewVerdict};
    let claude = builtin(Harness::Claude).expect("claude cassette committed");
    let structured = claude
        .structured
        .as_ref()
        .expect("claude cassette carries the recorded domain-signal profile");
    assert!(
        !structured.domain_signals.is_empty(),
        "the spike recording is committed"
    );
    let mut tags = Vec::new();
    for line in &structured.domain_signals {
        let parsed: DomainSignal = serde_json::from_str(line)
            .unwrap_or_else(|e| panic!("recorded marker must parse as the union: {e}\n{line}"));
        // fake-agent replays via serde of the SAME union — for compact recorded lines the replay is
        // byte-identical, so the emitter can never drift from the recording.
        assert_eq!(&serde_json::to_string(&parsed).unwrap(), line);
        tags.push(parsed.tag());
    }
    // Both recorded verdict arms are present (Approved + ChangesRequested).
    let verdicts: Vec<ReviewVerdict> = structured
        .domain_signals
        .iter()
        .filter_map(|l| match serde_json::from_str(l) {
            Ok(DomainSignal::ReviewerVerdict(v)) => Some(v),
            _ => None,
        })
        .collect();
    assert!(verdicts.contains(&ReviewVerdict::Approved));
    assert!(verdicts
        .iter()
        .any(|v| matches!(v, ReviewVerdict::ChangesRequested { .. })));
}

/// The **gated real-CLI domain-signal lane** (`ORC_REAL_DOMAIN_SIGNALS=1` — it runs a real LLM
/// turn, so it is gated separately from the no-turn smoke): re-runs the spike end to end. A real
/// Claude reviewer is launched interactively with the reviewer persona + the signals-file addendum
/// (the spike-recorded mechanism: a persona-instructed append), reviews a trivial commit, and the
/// typed marker must land in the supervisor-owned signals file and parse as the committed shape.
#[test]
fn real_claude_reviewer_emits_the_typed_verdict_marker() {
    if std::env::var("ORC_REAL_DOMAIN_SIGNALS").is_err() {
        eprintln!(
            "real-domain-signals: skipped (set ORC_REAL_DOMAIN_SIGNALS=1 — runs a real LLM turn)"
        );
        return;
    }
    use orc_protocol::domain::{DomainSignal, ReviewVerdict};
    use std::time::Duration;

    let Some(program) = real_cli_program(Harness::Claude) else {
        panic!("claude CLI not resolvable");
    };
    let fx = TmuxFixture::new();
    let dir = tempfile::tempdir().unwrap();
    let signals = dir.path().join("run-verify.jsonl");

    // A trivial repo with one reviewable commit.
    let repo = dir.path().join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    let git = |args: &[&str]| {
        assert!(std::process::Command::new("git")
            .current_dir(&repo)
            .args(args)
            .status()
            .unwrap()
            .success());
    };
    git(&["init", "-q", "-b", "main"]);
    std::fs::write(repo.join("add.py"), "def add(a, b):\n    return a + b\n").unwrap();
    git(&["add", "."]);
    git(&[
        "-c",
        "user.email=verify@orc",
        "-c",
        "user.name=verify",
        "commit",
        "-q",
        "-m",
        "feat: add()",
    ]);

    // The reviewer persona + emission clause + the signals-file addendum, exactly as the launch
    // host composes them.
    let persona = std::fs::read_to_string(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .unwrap()
            .parent()
            .unwrap()
            .join("personas/reviewer.md"),
    )
    .expect("reviewer persona");
    let prompt = format!(
        "{persona}\n\n## Signals file\nEmit each structured domain-signal marker your persona \
         instructs (one JSON object per line, nothing else on the line) by appending to this \
         exact file:\n{}\n",
        signals.display()
    );

    // Launch interactively in tmux (never -p), yolo so the Bash append needs no permission.
    let launcher = dir.path().join("launch.sh");
    std::fs::write(
        &launcher,
        format!(
            "#!/bin/bash\ncd {}\nexec {} --dangerously-skip-permissions --append-system-prompt \"$(cat {})\"\n",
            repo.display(),
            program,
            { let p = dir.path().join("persona.txt"); std::fs::write(&p, &prompt).unwrap(); p.display().to_string() }
        ),
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&launcher, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    let pane = fx
        .server()
        .spawn_pane(
            "verify-domain-signals",
            "reviewer",
            "claude",
            Some(&repo.to_string_lossy()),
            &launcher.to_string_lossy(),
            &[],
        )
        .unwrap();

    // Dismiss the trust gate if it appears, then wait for the ready prompt.
    let t = Duration::from_secs(60);
    let ready = wait_until(
        || {
            let frame = fx.server().capture_pane(&pane).unwrap_or_default();
            if frame.contains("trust this folder") {
                let _ = fx.server().send_key(&pane, "Enter");
            }
            frame.contains("shift+tab to cycle")
        },
        t,
    );
    assert!(
        ready,
        "claude never reached its ready prompt; pane:\n{}",
        fx.server().capture_pane(&pane).unwrap_or_default()
    );
    let brief = "Review the most recent commit (git show HEAD), then emit your structured verdict exactly as your persona instructs.";
    fx.server().send_text(&pane, brief).unwrap();
    // Submit only once the composer has rendered the typed text (a too-early Enter is swallowed
    // by the TUI mid-paste), and re-submit while the composer still holds it.
    assert!(
        wait_until(
            || fx
                .server()
                .capture_pane(&pane)
                .unwrap_or_default()
                .contains("persona instructs"),
            Duration::from_secs(20),
        ),
        "the brief never rendered in the composer"
    );
    fx.server().send_enter(&pane).unwrap();

    // The typed marker lands on the supervisor-owned signals file and parses as the union.
    assert!(
        wait_until(
            || {
                // The TUI occasionally needs the submit re-asserted; only while the composer still
                // shows the un-submitted brief.
                let frame = fx.server().capture_pane(&pane).unwrap_or_default();
                if frame
                    .lines()
                    .any(|l| l.trim_start().starts_with('❯') && l.contains("persona instructs"))
                {
                    let _ = fx.server().send_enter(&pane);
                }
                matches!(
                    orc_supervisor::observe_domain_signal_file(&signals),
                    Some(DomainSignal::ReviewerVerdict(
                        ReviewVerdict::Approved | ReviewVerdict::ChangesRequested { .. }
                    ))
                )
            },
            Duration::from_secs(180),
        ),
        "the real Claude reviewer must emit the typed verdict marker to the signals file; got: {:?}; pane:\n{}",
        std::fs::read_to_string(&signals).ok(),
        fx.server().capture_pane(&pane).unwrap_or_default()
    );
    let _ = fx.server().kill_pane(&pane);
    eprintln!("real-domain-signals: verified against the real Claude CLI ✓");
}

/// Every harness with a committed recording must have its real CLI resolvable (installed) so the
/// gated lane can verify it; report any that are not, and note the not-yet-supported ones.
#[test]
fn recorded_harnesses_have_a_resolvable_cli() {
    if !gated() {
        eprintln!("real-cli-verification: skipped (set ORC_REAL_AGENT_SMOKE=1)");
        return;
    }
    for harness in [
        Harness::Claude,
        Harness::Codex,
        Harness::Gemini,
        Harness::OpenCode,
    ] {
        match (builtin(harness).is_some(), real_cli_program(harness)) {
            (true, None) => panic!(
                "{harness:?} has a committed cassette but its CLI is not resolvable to verify"
            ),
            (true, Some(p)) => eprintln!("{harness:?}: cassette + CLI at {p} ✓"),
            (false, _) => eprintln!("{harness:?}: not yet supported (no committed cassette)"),
        }
    }
}
