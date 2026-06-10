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
    TmuxFixture,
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
