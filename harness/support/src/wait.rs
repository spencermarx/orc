//! Deterministic timing (§5.5) — `wait_until` against real signals (never a blind `sleep N`) and a
//! virtualized [`TestClock`] for logical-time tests. For async timeout logic, tests use
//! `tokio::time::pause()` + `advance()` so timers fire instantly (see the harness tests).

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// The poll interval for `wait_until` — a frame-stability granularity, not a synchronization sleep.
pub const POLL: Duration = Duration::from_millis(10);

/// Poll `predicate` until it is true or `timeout` elapses. Returns whether it became true.
///
/// This is the only sanctioned wait: it observes a real signal (a DB row, a pane frame, a git ref)
/// with a hard deadline, so a deadlock fails loud instead of hanging.
pub fn wait_until(mut predicate: impl FnMut() -> bool, timeout: Duration) -> bool {
    let deadline = Instant::now() + timeout;
    loop {
        if predicate() {
            return true;
        }
        if Instant::now() >= deadline {
            return false;
        }
        std::thread::sleep(POLL);
    }
}

/// A manually-advanced logical clock for unit-testing time-dependent pure logic without real waits.
#[derive(Debug, Clone, Default)]
pub struct TestClock {
    ms: Arc<AtomicU64>,
}

impl TestClock {
    pub fn new() -> Self {
        Self::default()
    }

    /// The current logical time, in milliseconds since the clock's start.
    pub fn now_ms(&self) -> u64 {
        self.ms.load(Ordering::SeqCst)
    }

    /// Advance logical time, triggering any time-threshold transition deterministically.
    pub fn advance(&self, ms: u64) {
        self.ms.fetch_add(ms, Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wait_until_returns_true_when_signal_arrives() {
        let mut n = 0;
        let ok = wait_until(
            || {
                n += 1;
                n >= 3
            },
            Duration::from_secs(1),
        );
        assert!(ok);
    }

    #[test]
    fn wait_until_times_out_loudly() {
        assert!(!wait_until(|| false, Duration::from_millis(30)));
    }

    #[test]
    fn test_clock_advances_logically() {
        let clock = TestClock::new();
        assert_eq!(clock.now_ms(), 0);
        clock.advance(5_000);
        assert_eq!(clock.now_ms(), 5_000);
    }
}
