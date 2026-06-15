//! `orc-cost` — **cost as its own bounded context** (design spec §27, ADR-007).
//!
//! Orc meters real spend from agent-CLI telemetry ([`orc_protocol::domain::CostObserved`] facts the
//! supervisor classifies off the transcript), rolls it up the entity subtree (Run → Bead → Goal →
//! Project → Workspace), and governs it with budgets ([`orc_protocol::domain::BudgetConfig`]) — **never
//! blocking the pure orchestration fold**. This crate is the **pure logic** of that context (it depends
//! only on `protocol`): it **aggregates** per-run [`CostFigure`]s into a scope total with an honest
//! availability, and **evaluates** that spend against a cap. The persistence (the `cost_turn` leaf +
//! the rollup `SUM` up the FK chain) is the store's; the wiring (feed `CostObserved`, persist, and feed
//! a budget verdict back to the engine as `BudgetExceeded`/`BudgetCleared`) is the shell's — so cost is
//! a separate context that never imports the engine and never blocks the fold.

use orc_protocol::domain::{CostFigure, CostFigureTag};

/// A **rolled-up** cost figure for a scope — the sum of its runs' figures with an honest availability:
/// `Known` only when **every** contributing figure is known (and at least one exists); `Estimated` when
/// any is estimated (but none unknown-missing beyond that); `Unavailable` when nothing usable
/// contributed. Both dollars and tokens are retained (a downstream `$`/tokens selection is a pure read).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RolledFigure {
    pub cost_usd: f64,
    pub tokens: u64,
    pub availability: CostFigureTag,
}

impl RolledFigure {
    /// The all-`Unavailable` zero — never a fabricated `$0` *figure*: the availability says so.
    pub const UNAVAILABLE: RolledFigure = RolledFigure {
        cost_usd: 0.0,
        tokens: 0,
        availability: CostFigureTag::Unavailable,
    };
}

/// Aggregate per-run/per-turn [`CostFigure`]s into a scope's [`RolledFigure`]. Honest availability:
/// `Unavailable` arms contribute nothing; if **any** usable figure is `Estimated` the roll-up is
/// `Estimated`; only when **all** usable figures are `Known` (and ≥1 exists) is the roll-up `Known`;
/// an empty/all-unavailable input is `Unavailable` (never a fabricated `$0`).
pub fn aggregate(figures: impl IntoIterator<Item = CostFigure>) -> RolledFigure {
    let mut cost_usd = 0.0;
    let mut tokens = 0u64;
    let mut any_usable = false;
    let mut any_estimated = false;
    for f in figures {
        match f {
            CostFigure::Known {
                cost_usd: c,
                tokens: t,
            } => {
                cost_usd += c;
                tokens += t;
                any_usable = true;
            }
            CostFigure::Estimated {
                cost_usd: c,
                tokens: t,
            } => {
                cost_usd += c;
                tokens += t;
                any_usable = true;
                any_estimated = true;
            }
            CostFigure::Unavailable => {}
        }
    }
    let availability = if !any_usable {
        CostFigureTag::Unavailable
    } else if any_estimated {
        CostFigureTag::Estimated
    } else {
        CostFigureTag::Known
    };
    RolledFigure {
        cost_usd,
        tokens,
        availability,
    }
}

/// A scope's budget status against its cap — the verdict the shell turns into an engine event
/// (`Exceeded` → `BudgetExceeded`; a transition back to `Within` → `BudgetCleared`) or an Inbox notice
/// (`Alerting`). Exhaustively matched (no catch-all).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BudgetStatus {
    /// Under the cap and the alert threshold (or uncapped).
    Within,
    /// At/over the soft alert threshold (a fraction of the cap) but under the hard cap — an Inbox
    /// notice **without pausing** (`fraction` is the spend ÷ cap at the time of evaluation).
    Alerting { fraction: f64 },
    /// At/over the hard cap (100%) — the circuit-breaker pauses new dispatch for the scope.
    Exceeded,
}

/// Evaluate a scope's `spend_usd` against its `cap_usd` (the tighter applicable cap; `None` = uncapped)
/// and its soft `alert_threshold` (a fraction of the cap; `None` = no alert). Uncapped is always
/// `Within`. The hard cap (≥ 100%) is `Exceeded`; the soft threshold (≥ `alert_threshold` of the cap)
/// is `Alerting`; otherwise `Within`.
pub fn evaluate(
    spend_usd: f64,
    cap_usd: Option<f64>,
    alert_threshold: Option<f64>,
) -> BudgetStatus {
    let Some(cap) = cap_usd else {
        return BudgetStatus::Within;
    };
    if cap <= 0.0 {
        // A zero/negative cap means any spend is over (a degenerate but honest cap).
        return if spend_usd > 0.0 {
            BudgetStatus::Exceeded
        } else {
            BudgetStatus::Within
        };
    }
    let fraction = spend_usd / cap;
    if fraction >= 1.0 {
        BudgetStatus::Exceeded
    } else if alert_threshold.is_some_and(|t| fraction >= t) {
        BudgetStatus::Alerting { fraction }
    } else {
        BudgetStatus::Within
    }
}

/// The epoch-millisecond instant of the **start of the UTC calendar month** containing `now_ms` —
/// the `since_ms` lower bound for the workspace monthly cap (spend since this instant is what the
/// monthly cap governs; prior-month spend does not count). Pure civil-calendar math (no `chrono`, no
/// ambient time): `now_ms` is the store's injected `Clock` value, passed in as data. A pre-epoch
/// `now_ms` floors to 0.
pub fn utc_month_floor_ms(now_ms: i64) -> i64 {
    if now_ms <= 0 {
        return 0;
    }
    let secs = now_ms / 1000;
    let days = secs / 86_400; // whole days since 1970-01-01 (UTC)
    let (year, month, _day) = civil_from_days(days);
    // Days since the epoch at the first of this UTC month, back to milliseconds.
    let month_start_days = days_from_civil(year, month, 1);
    month_start_days * 86_400 * 1000
}

/// (year, month, day) for a count of days since 1970-01-01 — Howard Hinnant's civil-from-days
/// (proleptic Gregorian; `month` in 1..=12). Valid for the daemon's operating range (post-epoch).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365; // [0, 399]
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32; // [1, 12]
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Days since 1970-01-01 for a civil (year, month, day) — the inverse of [`civil_from_days`].
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400; // [0, 399]
    let m = m as i64;
    let d = d as i64;
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1; // [0, 365]
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy; // [0, 146096]
    era * 146_097 + doe - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_month_floor_is_the_calendar_month_start() {
        // 2026-06-15T12:00:00Z — built via the inverse so the test stays self-consistent.
        let mid_june = (days_from_civil(2026, 6, 15) * 86_400 + 12 * 3600) * 1000;
        let june_first = days_from_civil(2026, 6, 1) * 86_400 * 1000;
        assert_eq!(utc_month_floor_ms(mid_june), june_first);
        // The first instant of a month floors to itself.
        assert_eq!(utc_month_floor_ms(june_first), june_first);
        // A month roll: 1ms before July is still June's window; July's first is July.
        let july_first = days_from_civil(2026, 7, 1) * 86_400 * 1000;
        assert_eq!(utc_month_floor_ms(july_first - 1), june_first);
        assert_eq!(utc_month_floor_ms(july_first), july_first);
        // Pre-epoch floors to 0.
        assert_eq!(utc_month_floor_ms(0), 0);
        assert_eq!(utc_month_floor_ms(-5), 0);
    }

    #[test]
    fn aggregate_is_an_honest_availability_union() {
        // Empty / all-unavailable → Unavailable (never a fabricated $0 figure).
        assert_eq!(aggregate([]).availability, CostFigureTag::Unavailable);
        assert_eq!(
            aggregate([CostFigure::Unavailable, CostFigure::Unavailable]).availability,
            CostFigureTag::Unavailable
        );
        // All known → Known, summing dollars + tokens (Unavailable arms contribute nothing).
        let k = aggregate([
            CostFigure::Known {
                cost_usd: 1.0,
                tokens: 10,
            },
            CostFigure::Unavailable,
            CostFigure::Known {
                cost_usd: 0.5,
                tokens: 5,
            },
        ]);
        assert_eq!(k.availability, CostFigureTag::Known);
        assert_eq!(k.cost_usd, 1.5);
        assert_eq!(k.tokens, 15);
        // Any estimate taints the roll-up to Estimated.
        let e = aggregate([
            CostFigure::Known {
                cost_usd: 1.0,
                tokens: 10,
            },
            CostFigure::Estimated {
                cost_usd: 2.0,
                tokens: 20,
            },
        ]);
        assert_eq!(e.availability, CostFigureTag::Estimated);
        assert_eq!(e.cost_usd, 3.0);
    }

    #[test]
    fn evaluate_distinguishes_within_alerting_and_exceeded() {
        // Uncapped is always within.
        assert_eq!(evaluate(1000.0, None, Some(0.8)), BudgetStatus::Within);
        // Under the alert threshold.
        assert_eq!(evaluate(50.0, Some(100.0), Some(0.8)), BudgetStatus::Within);
        // At/over the soft threshold but under the cap → Alerting.
        assert!(matches!(
            evaluate(80.0, Some(100.0), Some(0.8)),
            BudgetStatus::Alerting { .. }
        ));
        // At/over the hard cap → Exceeded.
        assert_eq!(
            evaluate(100.0, Some(100.0), Some(0.8)),
            BudgetStatus::Exceeded
        );
        assert_eq!(evaluate(150.0, Some(100.0), None), BudgetStatus::Exceeded);
        // No alert threshold → never Alerting (only Within / Exceeded).
        assert_eq!(evaluate(90.0, Some(100.0), None), BudgetStatus::Within);
    }
}
