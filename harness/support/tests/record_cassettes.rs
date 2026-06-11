//! Cassette **generator** (gated by `ORC_RECORD_CASSETTES=1`) — writes the committed cassette
//! fixtures under `harness/cassettes/` from genuine recordings.
//!
//! This is the explicit, on-demand recording step; the committed cassettes are fixtures that CI
//! replays. The gated real-CLI verification lane (`real_cli_verification.rs`) re-records against the
//! actual CLIs and flags drift, telling us when to re-run this generator. Recording the real
//! `claude`/`codex`/`gemini`/`opencode` CLIs additionally requires those CLIs installed and
//! authenticated, and a harness whose CLI is unavailable stays **not yet supported** (never stubbed).

use orc_harness::{
    cassette_dir, fake_agent_bin, real_recipes, record_fake, record_real, TmuxFixture,
};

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

/// Record the real CLIs that are installed + launchable in this environment, one cassette per harness.
/// Each recipe is recorded independently so one failing harness does not block the others.
#[test]
fn generate_real_cassettes() {
    if !gated() {
        eprintln!("record_cassettes: skipped (set ORC_RECORD_CASSETTES=1 to (re)record real CLIs)");
        return;
    }
    for recipe in real_recipes() {
        let fx = TmuxFixture::new();
        let harness = recipe.harness;
        match record_real(fx.server(), &recipe) {
            Ok(mut cassette) => {
                let name = format!("{}.json", orc_harness::cassette_basename(harness));
                let path = cassette_dir().join(&name);
                // Preserve the committed structured profile (the domain-signal markers recorded by
                // the dedicated `ORC_REAL_DOMAIN_SIGNALS` lane) — the startup recorder cannot
                // produce it (it never runs an LLM turn) and must not silently erase it.
                if let Ok(committed) = orc_cassette::Cassette::load(&path) {
                    if cassette.structured.is_none() {
                        cassette.structured = committed.structured;
                        if let Some(s) = &cassette.structured {
                            cassette.provenance.note = committed.provenance.note.clone();
                            eprintln!(
                                "record_cassettes: preserved {} committed domain-signal marker(s)",
                                s.domain_signals.len()
                            );
                        }
                    }
                }
                cassette.save(&path).expect("write real cassette");
                eprintln!(
                    "record_cassettes: wrote {} (real {harness:?})",
                    path.display()
                );
            }
            Err(e) => eprintln!("record_cassettes: SKIP {harness:?} — {e}"),
        }
    }
}
