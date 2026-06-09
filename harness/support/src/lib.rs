//! `orc-harness` — the test harness support crate (Khorikov classical/Detroit school).
//!
//! Provides real-collaborator fixtures (real tmux on a private socket, real git in throwaway temp
//! repos, real SQLite in temp DBs), virtualized time + `wait_until` helpers (no sleeps), the engine
//! pure-fold test scaffold, and the problematic-state failure-mode catalogue.
//!
//! Built out in Phase 0 §5, before any feature work.
