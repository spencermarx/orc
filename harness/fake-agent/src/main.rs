//! `fake-agent` — a deterministic TTY binary held to the real-CLI fidelity bar.
//!
//! Driven by a script, it renders an alternate-screen TUI, supports bracketed paste (and a mode
//! with it disabled), shows ticking counters/spinners, raises permission/question prompts, and can
//! go idle, hang, crash, or ring the bell on cue — so the supervisor cannot distinguish it from a
//! real CLI at the transport boundary. The Claude profile additionally emits hooks + transcript
//! JSONL.
//!
//! Implemented in Phase 0 §5.

fn main() -> anyhow::Result<()> {
    eprintln!("fake-agent: not yet implemented (Phase 0 §5)");
    Ok(())
}
