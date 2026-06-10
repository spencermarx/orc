//! `orc-harness` — the test harness support crate (Khorikov classical/Detroit school).
//!
//! Provides real-collaborator [`fixtures`] (real tmux on a private socket, real git in throwaway
//! temp repos, real SQLite in temp DBs), deterministic timing in [`wait`] (`wait_until` + a
//! virtualized [`wait::TestClock`], no sleeps), the engine pure-fold [`engine_scaffold`], and the
//! problematic-state [`detect`]ion catalogue. Built out in Phase 0 §5, before any feature work.

pub mod detect;
pub mod engine_scaffold;
pub mod fixtures;
pub mod record;
pub mod wait;

pub use detect::{fake_agent_bin, ProblematicState};
pub use engine_scaffold::apply_all;
pub use fixtures::{GitFixture, SqliteFixture, TmuxFixture};
pub use record::{line_containing, record_fake};
pub use wait::{wait_until, TestClock};

use std::path::PathBuf;

/// The committed-cassette directory (`harness/cassettes/`), resolved from the crate manifest so it is
/// independent of the working directory.
pub fn cassette_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("harness/")
        .join("cassettes")
}
