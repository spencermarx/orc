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

#[cfg(test)]
mod tests {
    use super::*;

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
