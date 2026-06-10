//! Cassette **generator** (gated by `ORC_RECORD_CASSETTES=1`) — writes the committed cassette
//! fixtures under `harness/cassettes/` from genuine recordings.
//!
//! This is the explicit, on-demand recording step; the committed cassettes are fixtures that CI
//! replays. The gated real-CLI verification lane (`real_cli_verification.rs`) re-records against the
//! actual CLIs and flags drift, telling us when to re-run this generator. Recording the real
//! `claude`/`codex`/`gemini`/`opencode` CLIs additionally requires those CLIs installed and
//! authenticated, and a harness whose CLI is unavailable stays **not yet supported** (never stubbed).

use orc_harness::{cassette_dir, fake_agent_bin, record_fake, TmuxFixture};

fn gated() -> bool {
    std::env::var("ORC_RECORD_CASSETTES").is_ok()
}

#[test]
fn generate_fake_cassette() {
    if !gated() {
        eprintln!("record_cassettes: skipped (set ORC_RECORD_CASSETTES=1 to (re)record)");
        return;
    }
    let fx = TmuxFixture::new();
    let cassette = record_fake(fx.server(), &fake_agent_bin()).expect("record fake cassette");
    let path = cassette_dir().join("fake.json");
    cassette.save(&path).expect("write fake.json");
    eprintln!("record_cassettes: wrote {}", path.display());
}
