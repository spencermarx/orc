//! §5 — agent-observation in **real tmux**: the durable `pipe-pane` log (gap recovery beyond the
//! viewport), the structured substrate (observed from transcript, not screen-scraping), churn that
//! does not flap liveness, and the control-mode lossless channel with backpressure. No sleeps.

use std::io::Write;
use std::time::Duration;

use orc_protocol::domain::{AgentObservation, RunId};
use orc_supervisor::{
    content_hash, launch, normalize, Adapter, AgentLaunch, ControlClient, ControlEvent,
    HarnessAdapter, Hysteresis, TmuxServer,
};

use orc_harness::{fake_agent_bin, wait_until, TmuxFixture};
use orc_protocol::domain::{AgentRole, Harness};

const T: Duration = Duration::from_secs(15);

fn launch_scripted(
    server: &TmuxServer,
    run: &str,
    script: &str,
    extra_args: &[&str],
) -> (String, tempfile::NamedTempFile) {
    let mut f = tempfile::NamedTempFile::new().unwrap();
    f.write_all(script.as_bytes()).unwrap();
    let mut args: Vec<String> = vec!["--script".into(), f.path().to_string_lossy().into_owned()];
    args.extend(extra_args.iter().map(|s| s.to_string()));
    let spec = AgentLaunch {
        run_id: RunId::new(run),
        role: AgentRole::Engineer,
        harness: Harness::Fake,
        program: fake_agent_bin().to_string_lossy().into_owned(),
        args,
        cwd: None,
    };
    let pane = launch(server, &spec).expect("launch fake-agent");
    (pane, f)
}

/// A script that buffers (spinner) then emits `n` uniquely-numbered lines.
fn chatty_script(n: usize) -> String {
    let mut steps = vec![r#"{"step":"spinner","ticks":8}"#.to_string()];
    for i in 1..=n {
        steps.push(format!(r#"{{"step":"output","text":"LINE-{i:03}"}}"#));
    }
    steps.push(r#"{"step":"idle"}"#.to_string());
    format!("[{}]", steps.join(","))
}

#[test]
fn pipe_pane_log_recovers_output_beyond_the_viewport() {
    // The durable log captures everything — including lines scrolled out of the 40-row viewport —
    // so output produced while the daemon is down is recoverable on reconnect.
    let fx = TmuxFixture::new();
    let server = fx.server();
    let dir = tempfile::tempdir().unwrap();
    let log = dir.path().join("r-pipe.log");

    // Launch with a spinner head so pipe-pane attaches before the 50 lines flow.
    let (pane, _f) = launch_scripted(server, "r-pipe", &chatty_script(50), &[]);
    server
        .pipe_pane_to(&pane, &log.to_string_lossy())
        .expect("open durable pipe-pane log at birth");

    // Wait until the last line has been mirrored to the durable log.
    assert!(wait_until(
        || std::fs::read_to_string(&log)
            .map(|s| s.contains("LINE-050"))
            .unwrap_or(false),
        T
    ));

    let logged = std::fs::read_to_string(&log).unwrap();
    for i in 1..=50 {
        assert!(
            logged.contains(&format!("LINE-{i:03}")),
            "durable log missing LINE-{i:03}"
        );
    }
    // The live viewport (capture) has scrolled past the early lines — proving the log recovers what a
    // momentary capture cannot.
    let frame = server.capture_pane(&pane).unwrap();
    assert!(
        !frame.contains("LINE-001"),
        "early output is off the viewport but present in the durable log"
    );
}

#[test]
fn claude_observed_from_transcript_not_screen_scraping() {
    // A structured harness is observed from its transcript JSONL — even when the capture frame carries
    // no recognizable signature, the transcript yields the observation.
    let fx = TmuxFixture::new();
    let server = fx.server();
    let dir = tempfile::tempdir().unwrap();
    let transcript = dir.path().join("r-struct.jsonl");

    // A claude-profile fake that writes an assistant turn to the transcript, with on-screen text
    // that matches no cassette signature. It then hangs MID-TURN (no turn-stop marker — `idle`
    // would honestly write one, as a real CLI's transcript does at its prompt).
    let (_pane, _f) = launch_scripted(
        server,
        "r-struct",
        r#"[{"step":"output","text":"plain prose, no signature"},{"step":"hang"}]"#,
        &[
            "--profile",
            "claude",
            "--transcript",
            &transcript.to_string_lossy(),
        ],
    );

    // The transcript-derived observation is Producing (assistant turn), though the capture classifies
    // nothing (no signature on screen) — i.e. structured substrate, not screen scraping.
    assert!(wait_until(
        || orc_supervisor::observe_transcript_file(&transcript)
            == Some(AgentObservation::Producing),
        T
    ));
    let adapter = Adapter::fake(fake_agent_bin().to_string_lossy().into_owned());
    // The capture path alone would yield None here (the on-screen text matches no recorded signature).
    let frame = server.capture_pane(&_pane).unwrap();
    assert_eq!(adapter.classify_capture(&normalize(&frame)), None);
}

#[test]
fn domain_signals_sourced_from_the_real_fake_agent_transcript() {
    // End-to-end (real tmux + the real fake-agent binary): `signal` steps write the structured
    // marker lines — BOTH union arms — and the supervisor's ONE classifier parses them back into
    // the typed DomainSignal (the up-channel that feeds the orchestration fold; no screen-scraping
    // a domain signal or verdict).
    use orc_protocol::domain::{DomainSignal, ReviewVerdict, WorkerSignal};
    let fx = TmuxFixture::new();
    let server = fx.server();
    let dir = tempfile::tempdir().unwrap();
    let transcript = dir.path().join("r-signal.jsonl");

    let (_pane, _f) = launch_scripted(
        server,
        "r-signal",
        r#"[{"step":"output","text":"working on it"},
            {"step":"signal","signal":{"type":"worker_signal","signal":"NeedsReview"}},
            {"step":"await_keys","pattern":"verdict please"},
            {"step":"signal","signal":{"type":"reviewer_verdict","verdict":"ChangesRequested","feedback":"add tests"}},
            {"step":"idle"}]"#,
        &[
            "--profile",
            "claude",
            "--transcript",
            &transcript.to_string_lossy(),
        ],
    );

    // The worker arm lands first…
    assert!(
        wait_until(
            || orc_supervisor::observe_domain_signal_file(&transcript)
                == Some(DomainSignal::Worker(WorkerSignal::NeedsReview)),
            T
        ),
        "the worker signal must be sourced from the structured transcript"
    );
    // …then the reviewer-verdict arm (the last marker line decides), through the SAME observer.
    server.send_text(&_pane, "verdict please").unwrap();
    server.send_enter(&_pane).unwrap();
    assert!(
        wait_until(
            || orc_supervisor::observe_domain_signal_file(&transcript)
                == Some(DomainSignal::ReviewerVerdict(
                    ReviewVerdict::ChangesRequested {
                        feedback: "add tests".into()
                    }
                )),
            T
        ),
        "the reviewer verdict must be sourced from the same structured channel"
    );
    // The two channels stay distinct: the liveness classifier never reads a marker line as a
    // health observation (its last decisive liveness event is the idle turn-stop → TurnComplete,
    // never the verdict marker).
    assert_eq!(
        orc_supervisor::observe_transcript_file(&transcript),
        Some(AgentObservation::TurnComplete)
    );
}

#[test]
fn a_capture_only_harness_yields_no_domain_signal_even_with_markers_on_disk() {
    // The capture-only fallback never fabricates: a harness with no structured channel yields NO
    // domain signal — even when a marker-shaped file exists at the supervisor's path — so the agent
    // stays on the liveness fail-safe-to-human path. The host keys off the pane's `@orc_harness`
    // identity (the adapter's observation source), never off file presence.
    use orc_api::AgentHost;
    let fx = TmuxFixture::new();
    let server = fx.server();
    let dir = tempfile::tempdir().unwrap();
    let transcripts = dir.path().join("transcripts");
    std::fs::create_dir_all(&transcripts).unwrap();
    let host = orcd::TmuxAgentHost::new(server.clone(), fake_agent_bin())
        .with_transcripts_dir(Some(transcripts.clone()));

    // The same marker stream on disk for two runs; only the harness identity differs.
    for run in ["r-capture", "r-structured"] {
        std::fs::write(
            transcripts.join(format!("{run}.jsonl")),
            "{\"type\":\"worker_signal\",\"signal\":\"NeedsReview\"}\n\
             {\"type\":\"reviewer_verdict\",\"verdict\":\"Approved\"}\n",
        )
        .unwrap();
    }
    // A pane stamped with a capture-only harness identity (gemini) running the fake binary — the
    // transport cannot tell; the OBSERVATION POLICY is what is under test.
    let script = r#"[{"step":"idle"}]"#;
    let mut f = std::fs::File::create(dir.path().join("idle.json")).unwrap();
    f.write_all(script.as_bytes()).unwrap();
    let spawn = |run: &str, token: &str| {
        server
            .spawn_pane(
                run,
                "engineer",
                token,
                None,
                &fake_agent_bin().to_string_lossy(),
                &["--script", &dir.path().join("idle.json").to_string_lossy()],
            )
            .unwrap()
    };
    let capture_pane = spawn("r-capture", "gemini");
    let structured_pane = spawn("r-structured", "fake");

    // Capture-only → NO domain signal (nothing to fabricate from), despite the on-disk markers…
    assert_eq!(host.domain_signals(&capture_pane).unwrap(), Vec::new());
    // …while the structured harness reads the same stream through the one observer.
    let signals = host.domain_signals(&structured_pane).unwrap();
    assert_eq!(
        signals.len(),
        2,
        "the structured stream is observed: {signals:?}"
    );
}

#[test]
fn ticking_counter_does_not_flap_liveness() {
    // A spinning agent stays Working without churn: across spinner ticks the normalized frame's hash is
    // stable and the classification stays Producing; a genuinely idle frame is still distinguished.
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
        "r-churn",
        r#"[{"step":"spinner","ticks":40},{"step":"output","text":"fake-agent ready for input"},{"step":"idle"}]"#,
        &["--cassette", &cassette.to_string_lossy()],
    );
    let adapter = Adapter::fake(fake_agent_bin().to_string_lossy().into_owned());

    // While spinning: stays Producing, and the normalized hash does not change across ticks.
    assert!(wait_until(
        || adapter.classify_capture(&normalize(&server.capture_pane(&pane).unwrap()))
            == Some(AgentObservation::Producing),
        T
    ));
    let h1 = content_hash(&server.capture_pane(&pane).unwrap());
    let mut churned = false;
    for _ in 0..6 {
        if content_hash(&server.capture_pane(&pane).unwrap()) != h1 {
            churned = true;
            break;
        }
        std::thread::yield_now();
    }
    // The spinner is ticking, yet the normalized hash is stable (no spurious deltas).
    assert!(
        !churned,
        "spinner churn must not change the normalized frame"
    );
    // Still classified Producing during the spin.
    assert_eq!(
        adapter.classify_capture(&normalize(&server.capture_pane(&pane).unwrap())),
        Some(AgentObservation::Producing)
    );

    // Once the spinner stops and the ready frame settles, a genuinely idle agent is detected.
    assert!(wait_until(
        || adapter.classify_capture(&normalize(&server.capture_pane(&pane).unwrap()))
            == Some(AgentObservation::TurnComplete),
        T
    ));
}

#[test]
fn hysteresis_over_real_frames_does_not_flap_on_a_transient() {
    // Feeding live observations through the dwell filter: a transient frame between stable ones does
    // not flip the accepted state.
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
        "r-hyst",
        r#"[{"step":"spinner","ticks":40},{"step":"idle"}]"#,
        &["--cassette", &cassette.to_string_lossy()],
    );
    let adapter = Adapter::fake(fake_agent_bin().to_string_lossy().into_owned());
    let mut hyst = Hysteresis::new(3);

    // Drive the filter with real classifications until Producing is the accepted stable state.
    let mut accepted = None;
    assert!(wait_until(
        || {
            if let Some(obs) =
                adapter.classify_capture(&normalize(&server.capture_pane(&pane).unwrap()))
            {
                if let Some(state) = hyst.observe(obs) {
                    accepted = Some(state);
                }
            }
            accepted == Some(AgentObservation::Producing)
        },
        T
    ));
    // A single injected transient TurnComplete does not flip the accepted Producing state.
    assert_eq!(hyst.observe(AgentObservation::TurnComplete), None);
    assert_eq!(hyst.current(), Some(&AgentObservation::Producing));
}

#[tokio::test]
async fn control_mode_streams_output_losslessly_with_backpressure() {
    let fx = TmuxFixture::new();
    let server = fx.server().clone();
    server.ensure_started().unwrap();

    // Attach a control-mode client to the holder and enable flow control (backpressure).
    let mut client = ControlClient::attach(server.socket(), TmuxServer::holder_session())
        .await
        .expect("attach control client");
    client.pause_after(2).await.expect("enable flow control");

    // Launch a chatty agent that emits 50 uniquely-numbered lines.
    let (_pane, _f) = launch_scripted(&server, "r-ctrl", &chatty_script(50), &[]);

    // Consume %output losslessly until every line has streamed (or the deadline).
    let mut buf: Vec<u8> = Vec::new();
    let deadline = tokio::time::Instant::now() + T;
    loop {
        if String::from_utf8_lossy(&buf).contains("LINE-050") {
            break;
        }
        if tokio::time::Instant::now() >= deadline {
            break;
        }
        match tokio::time::timeout(Duration::from_millis(500), client.recv()).await {
            Ok(Some(ControlEvent::Output { data, .. })) => buf.extend(data),
            Ok(Some(ControlEvent::Paused { pane })) => {
                // Backpressure engaged — resume once we have caught up (we drain immediately here).
                client.resume(&pane).await.ok();
            }
            Ok(Some(_)) => {}
            Ok(None) => break,
            Err(_) => {}
        }
    }

    let text = String::from_utf8_lossy(&buf);
    for i in 1..=50 {
        assert!(
            text.contains(&format!("LINE-{i:03}")),
            "control-mode stream lost LINE-{i:03} (not lossless)"
        );
    }
    client.detach().await;
}
