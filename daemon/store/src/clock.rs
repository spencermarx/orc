//! The store's injected [`Clock`] (the data spine).
//!
//! The pure engine fold receives time as `now_ms` **data** (it gains no clock); only the **effectful
//! store** uses an injected `Clock` for its own row timestamps, so persistence is testable under a
//! fixed/virtualized clock with no real waits (Khorikov classical, no sleeps).

use std::sync::atomic::{AtomicI64, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

/// A source of wall-clock milliseconds for the store's timestamps. Injected so tests pin time.
pub trait Clock: Send + Sync + std::fmt::Debug {
    /// Milliseconds since the Unix epoch.
    fn now_ms(&self) -> i64;
}

/// The production clock — the host's wall clock.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_ms(&self) -> i64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as i64)
            .unwrap_or(0)
    }
}

/// A manually-set clock for deterministic store tests (no real time, no sleeps).
#[derive(Debug, Clone, Default)]
pub struct FixedClock {
    ms: Arc<AtomicI64>,
}

impl FixedClock {
    /// A clock pinned at `ms` since the epoch.
    pub fn at(ms: i64) -> Self {
        Self {
            ms: Arc::new(AtomicI64::new(ms)),
        }
    }

    /// Advance logical time by `ms` (returns the new value).
    pub fn advance(&self, ms: i64) -> i64 {
        self.ms.fetch_add(ms, Ordering::SeqCst) + ms
    }
}

impl Clock for FixedClock {
    fn now_ms(&self) -> i64 {
        self.ms.load(Ordering::SeqCst)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_clock_is_monotonic_enough_to_be_positive() {
        assert!(SystemClock.now_ms() > 0);
    }

    #[test]
    fn fixed_clock_pins_and_advances() {
        let c = FixedClock::at(1_000);
        assert_eq!(c.now_ms(), 1_000);
        assert_eq!(c.advance(500), 1_500);
        assert_eq!(c.now_ms(), 1_500);
    }
}
