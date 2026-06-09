//! §5.5 — time-based behavior tested with **virtualized time**, never real waiting.

use std::time::Duration;

use orc_harness::TestClock;

/// A pure stall classifier: working if seen within the threshold, stalled past it. The kind of
/// timeout-driven transition that, in tests, is advanced rather than waited on.
fn is_stalled(last_output_ms: u64, now_ms: u64, threshold_ms: u64) -> bool {
    now_ms.saturating_sub(last_output_ms) > threshold_ms
}

#[test]
fn stall_threshold_fires_on_logical_advance() {
    let clock = TestClock::new();
    let last_output = clock.now_ms();
    let threshold = 30_000; // 30s

    // Just under the threshold: not stalled.
    clock.advance(29_999);
    assert!(!is_stalled(last_output, clock.now_ms(), threshold));

    // Cross the threshold by advancing logical time — no real-clock delay.
    clock.advance(2);
    assert!(is_stalled(last_output, clock.now_ms(), threshold));
}

#[tokio::test(start_paused = true)]
async fn tokio_timer_fires_instantly_under_paused_time() {
    let start = tokio::time::Instant::now();
    let stall = Duration::from_secs(30);

    // With paused time, a 30s sleep completes immediately; nothing waits on the wall clock.
    tokio::time::sleep(stall).await;

    assert!(
        start.elapsed() >= stall,
        "virtual time advanced past the threshold"
    );
}
