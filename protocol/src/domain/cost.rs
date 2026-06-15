//! **Cost telemetry** (Phase 3c) — the typed facts and config the cost bounded context consumes.
//!
//! Cost is its own bounded context (design spec §27, ADR-007): it meters real spend from agent-CLI
//! telemetry, rolls it up the entity subtree, and governs it with budgets — **never blocking the pure
//! orchestration fold**. These protocol types are the boundary: the supervisor classifies a
//! [`CostObserved`] fact off the harness's structured substrate (Claude's transcript usage), the cost
//! context ingests it, and budgets are read from the resolved [`BudgetConfig`] slice. Availability is an
//! **honest union** ([`CostFigure`]) — never a fabricated `$0` or a nullable float: a non-telemetry
//! harness yields `Unavailable`, a derived figure `Estimated`, a real one `Known`. Both the dollar
//! figure **and** the token counts are retained, so a downstream `$`/tokens unit selection is a pure read.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::agent::EntityRef;
use super::ids::RunId;

/// A run's cost figure for one observation — an **honest availability union** (never a `$0`/nullable
/// float). The `Unavailable` arm carries **no** number, so fabricating `$0` for a non-telemetry harness
/// is unrepresentable; `Known`/`Estimated` retain both dollars and tokens.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[serde(tag = "availability")]
pub enum CostFigure {
    /// A real telemetry figure (e.g. Claude's transcript usage).
    Known { cost_usd: f64, tokens: u64 },
    /// A derived/estimated figure (flagged as not authoritative).
    Estimated { cost_usd: f64, tokens: u64 },
    /// No machine-readable cost at the pane boundary (a non-telemetry harness) — never `$0`.
    Unavailable,
}

/// The unit discriminant of [`CostFigure`] (the `*Tag` companion for the data-carrying union).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum CostFigureTag {
    Known,
    Estimated,
    Unavailable,
}

impl CostFigure {
    /// Exhaustive match (no catch-all).
    pub const fn tag(&self) -> CostFigureTag {
        match self {
            CostFigure::Known { .. } => CostFigureTag::Known,
            CostFigure::Estimated { .. } => CostFigureTag::Estimated,
            CostFigure::Unavailable => CostFigureTag::Unavailable,
        }
    }

    /// The dollar figure when known/estimated; `None` when unavailable (never fabricated `$0`).
    pub const fn cost_usd(&self) -> Option<f64> {
        match self {
            CostFigure::Known { cost_usd, .. } | CostFigure::Estimated { cost_usd, .. } => {
                Some(*cost_usd)
            }
            CostFigure::Unavailable => None,
        }
    }

    /// The token count when known/estimated; `None` when unavailable.
    pub const fn tokens(&self) -> Option<u64> {
        match self {
            CostFigure::Known { tokens, .. } | CostFigure::Estimated { tokens, .. } => {
                Some(*tokens)
            }
            CostFigure::Unavailable => None,
        }
    }
}

impl CostFigureTag {
    pub const ALL: [CostFigureTag; 3] = [
        CostFigureTag::Known,
        CostFigureTag::Estimated,
        CostFigureTag::Unavailable,
    ];
}

/// A typed **cost observation** classified off the harness's structured substrate by the supervisor —
/// one per agent turn (`turn_index` makes re-ingestion across a restart idempotent under the cost
/// table's per-turn unique key). The cost context subscribes to these facts and never opens a harness
/// file itself (harness-agnosticism holds).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct CostObserved {
    pub run: RunId,
    /// The 0-based turn index within the run's transcript (the per-turn idempotency key).
    pub turn_index: u32,
    pub figure: CostFigure,
}

/// The resolved **budget slice** (3c) — the cost context's config, defined in `protocol` so the cost
/// crate stays `protocol`-only (never an `orc-api` → cost dependency). The tighter applicable cap
/// governs; `None` everywhere = uncapped.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize, TS)]
pub struct BudgetConfig {
    /// The workspace monthly cap in USD (resolved root-tier-only). `None` = uncapped.
    pub workspace_monthly_cap_usd: Option<f64>,
    /// The per-project cap in USD. `None` = uncapped.
    pub project_cap_usd: Option<f64>,
    /// The alert threshold as a fraction of a cap (e.g. `0.8`). `None` = no alert.
    pub alert_threshold: Option<f64>,
}

/// A **cost rollup** for one entity scope (the `Cost{scope}` query result) — the honest spend figure
/// summed over the persisted `cost_turn` leaf for the scope, **plus the applicable cap + alert
/// threshold**, so the meter renders "spend vs cap" in one read. The token totals ride inside `figure`
/// (the [`CostFigure`] union retains both dollars and tokens) — never a separate fabricated `0`. The
/// cap/threshold are read from the resolved [`BudgetConfig`] (config-sourced; reading only — editing is
/// a Settings concern); `None` = uncapped / no alert. The near-static cap/threshold ride **this query
/// result**, not the high-frequency `CostUpdated` stream.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
pub struct CostRollup {
    /// The entity scope this rollup is for (Run → Bead → Goal → Project → Workspace).
    pub scope: EntityRef,
    /// The rolled-up spend — the honest availability union (summed dollars + tokens, or `Unavailable`).
    pub figure: CostFigure,
    /// The applicable cap in USD for this scope (the tighter applicable cap governs). `None` = uncapped.
    pub cap: Option<f64>,
    /// The soft alert threshold as a fraction of the cap (e.g. `0.8`). `None` = no alert.
    pub alert_threshold: Option<f64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cost_figure_is_an_honest_union_that_never_fabricates_zero() {
        // Unavailable carries no number — a $0 for a non-telemetry harness is unrepresentable.
        assert_eq!(CostFigure::Unavailable.cost_usd(), None);
        assert_eq!(CostFigure::Unavailable.tokens(), None);
        let k = CostFigure::Known {
            cost_usd: 1.5,
            tokens: 1000,
        };
        assert_eq!(k.cost_usd(), Some(1.5));
        assert_eq!(k.tokens(), Some(1000));
        assert_eq!(CostFigureTag::ALL.len(), 3);
    }

    #[test]
    fn cost_observed_round_trips_and_figures_never_default() {
        let obs = CostObserved {
            run: RunId::new("r1"),
            turn_index: 3,
            figure: CostFigure::Estimated {
                cost_usd: 0.02,
                tokens: 42,
            },
        };
        let json = serde_json::to_string(&obs).unwrap();
        assert_eq!(serde_json::from_str::<CostObserved>(&json).unwrap(), obs);
        for f in [
            CostFigure::Known {
                cost_usd: 1.0,
                tokens: 10,
            },
            CostFigure::Estimated {
                cost_usd: 2.0,
                tokens: 20,
            },
            CostFigure::Unavailable,
        ] {
            let json = serde_json::to_string(&f).unwrap();
            assert!(json.contains(r#""availability":"#), "tagged: {json}");
            assert_eq!(serde_json::from_str::<CostFigure>(&json).unwrap(), f);
        }
        assert!(serde_json::from_str::<CostFigure>(r#"{"availability":"Free"}"#).is_err());
    }
}
