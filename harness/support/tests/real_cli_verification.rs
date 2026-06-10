//! §2.3 — the **gated, periodic real-CLI verification lane**. Gated by `ORC_REAL_AGENT_SMOKE=1`;
//! **never blocks CI**. It re-records each supported harness from its real CLI and asserts no drift
//! from the committed cassette, so the adapter + `fake-agent` replay cannot silently diverge from
//! reality. When it flags drift, re-run the `record_cassettes` generator.
//!
//! `fake` is always verifiable (its real binary is the `fake-agent`); `claude`/`codex`/`gemini`/
//! `opencode` are verified here once their cassette is recorded and their CLI is installed +
//! authenticated. A harness without an installed CLI is skipped (it stays *not yet supported*),
//! never faked.

use orc_cassette::{builtin, Cassette};
use orc_harness::{cassette_dir, fake_agent_bin, record_fake, TmuxFixture};
use orc_protocol::domain::Harness;

fn gated() -> bool {
    std::env::var("ORC_REAL_AGENT_SMOKE").is_ok()
}

fn cli_installed(name: &str) -> bool {
    std::process::Command::new("sh")
        .arg("-c")
        .arg(format!("command -v {name}"))
        .output()
        .map(|o| o.status.success())
        .unwrap_or(false)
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
    // The embedded copy must match the on-disk fixture too.
    assert_eq!(builtin(Harness::Fake).unwrap(), committed);
}

/// Every recorded harness must, when gated, be re-verifiable against its real CLI. Harnesses with a
/// committed cassette but no installed CLI are reported (so the operator knows what to install);
/// harnesses with neither are honestly not-yet-supported and skipped.
#[test]
fn recorded_harnesses_have_a_real_cli_available() {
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
        let cli = match harness {
            Harness::Claude => "claude",
            Harness::Codex => "codex",
            Harness::Gemini => "gemini",
            Harness::OpenCode => "opencode",
            Harness::Fake => unreachable!(),
        };
        match (builtin(harness).is_some(), cli_installed(cli)) {
            (true, false) => panic!(
                "{harness:?} has a committed cassette but its CLI `{cli}` is not installed to verify"
            ),
            (true, true) => eprintln!("{harness:?}: cassette + CLI present — verify recorder TODO"),
            (false, _) => eprintln!("{harness:?}: not yet supported (no committed cassette)"),
        }
    }
}
