//! The **co-planning plan value** (Phase 3b) — `plan.json` modeled as a typed, versioned domain value.
//!
//! The Architecture Board's members deliberate in their panes and the Captain (an agent) synthesizes
//! their output into a [`Plan`]: a **versioned** value whose `plan.md` rendering is a pure function of
//! it (no twin sync). The plan crosses from the agent layer into the engine fold **only** as the typed
//! payload of the engine-internal `PlanSynthesized`/`PlanEdited` events and the `PlanArtifact` command —
//! it never rides `EventKind`/the WS wire itself (only its folded consequences — `GateWithheld`,
//! `ConditionEmitted`, `BeadCreated` — do). The fold **owns** the version counter (mirroring the
//! goal-review round), so a stale-version `Approve` is a pure-fold property; on approval the fold
//! decomposes from **exactly** the approved version — one [`PlannedBead`] → one `CreateBead` carrying
//! its real `description`/`acceptance_criteria` (never the empty-acceptance fold helper).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// How the board approached this plan — auto-detected at the edge from the goal's planning input and
/// delivered to the members as their seed (design spec §14). A unit enum (its own exhaustiveness
/// witness via [`PLAN_MODES`], like `GateKind`/`ConditionKind`); serializes as a TS string union.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum PlanMode {
    /// No input → compose from scratch.
    Draft,
    /// A direction → build on it.
    Extend,
    /// A full pasted plan → critique rather than author (renamed from "Review" so it does not collide
    /// with the lifecycle Review phase).
    Critique,
}

/// Every plan mode, in declaration order (the exhaustiveness witness).
pub const PLAN_MODES: [PlanMode; 3] = [PlanMode::Draft, PlanMode::Extend, PlanMode::Critique];

impl PlanMode {
    pub const ALL: [PlanMode; 3] = PLAN_MODES;
}

/// One proposed bead in a plan — the unit of decomposition. `key` is **plan-local** (stable across
/// re-spins; the decomposition resolves each `depends_on` key to the minted `BeadId`), so re-ordering
/// a re-spun plan never scrambles the dependency edges (the reason keys beat positional indices).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct PlannedBead {
    /// A plan-local identifier, unique within the plan (the dependency-edge target).
    pub key: String,
    pub title: String,
    pub description: String,
    pub acceptance_criteria: String,
    /// Plan-local `key`s this bead depends on (resolved to `BeadId`s at decomposition).
    pub depends_on: Vec<String>,
}

/// A flagged decision the user is asked to weigh in on while reviewing the plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct DecisionPoint {
    pub question: String,
    pub detail: String,
}

/// THE plan — a **versioned** value. `plan.md` is a deterministic rendering of this; feedback re-spins
/// to a new `version`. The fold holds this on the goal and owns the `version` counter (a present/edit
/// overwrites it to the fold-authoritative value); `Approve` carries the version it approves so a
/// stale approval is rejected without I/O.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct Plan {
    /// The fold-authoritative version (monotonic per goal; mirrors the goal-review round counter).
    pub version: u32,
    pub mode: PlanMode,
    pub beads: Vec<PlannedBead>,
    pub decision_points: Vec<DecisionPoint>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn there_are_exactly_three_plan_modes() {
        assert_eq!(PLAN_MODES.len(), 3);
        assert_eq!(PlanMode::ALL.len(), 3);
    }

    #[test]
    fn plan_mode_round_trips_and_never_defaults() {
        for m in PLAN_MODES {
            let json = serde_json::to_string(&m).unwrap();
            assert_eq!(serde_json::from_str::<PlanMode>(&json).unwrap(), m);
        }
        // An unknown mode is rejected, never folded into a default arm (e.g. the old "Review" name).
        assert!(serde_json::from_str::<PlanMode>("\"Review\"").is_err());
        assert!(serde_json::from_str::<PlanMode>("\"Vibes\"").is_err());
    }

    #[test]
    fn a_plan_round_trips_with_its_beads_and_decision_points() {
        let plan = Plan {
            version: 2,
            mode: PlanMode::Extend,
            beads: vec![
                PlannedBead {
                    key: "scaffold".into(),
                    title: "Scaffold the module".into(),
                    description: "Create the crate skeleton".into(),
                    acceptance_criteria: "cargo build passes".into(),
                    depends_on: vec![],
                },
                PlannedBead {
                    key: "wire".into(),
                    title: "Wire the seam".into(),
                    description: "Connect the module to the fold".into(),
                    acceptance_criteria: "the integration test is green".into(),
                    depends_on: vec!["scaffold".into()],
                },
            ],
            decision_points: vec![DecisionPoint {
                question: "Which store?".into(),
                detail: "SQLite vs Postgres".into(),
            }],
        };
        let json = serde_json::to_string(&plan).unwrap();
        assert_eq!(serde_json::from_str::<Plan>(&json).unwrap(), plan);
    }
}
