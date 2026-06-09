//! The eight lifecycle phases, as a **configurable data structure** (ADR-005).
//!
//! The default rail is the canonical eight in order, but [`LifecycleRail`] is data — adjusting the
//! rail is a data change, not edits scattered across the codebase.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A lifecycle phase. Serializes as a TS string union.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum LifecyclePhase {
    Investigate,
    Plan,
    Decompose,
    Dispatch,
    Setup,
    Build,
    Review,
    Deliver,
}

/// The canonical eight phases, in order.
pub const LIFECYCLE_PHASES: [LifecyclePhase; 8] = [
    LifecyclePhase::Investigate,
    LifecyclePhase::Plan,
    LifecyclePhase::Decompose,
    LifecyclePhase::Dispatch,
    LifecyclePhase::Setup,
    LifecyclePhase::Build,
    LifecyclePhase::Review,
    LifecyclePhase::Deliver,
];

impl LifecyclePhase {
    /// The descriptor for this phase. Exhaustive match (no catch-all).
    pub const fn descriptor(self) -> PhaseDescriptor {
        let (order, label) = match self {
            LifecyclePhase::Investigate => (0, "Investigate"),
            LifecyclePhase::Plan => (1, "Plan"),
            LifecyclePhase::Decompose => (2, "Decompose"),
            LifecyclePhase::Dispatch => (3, "Dispatch"),
            LifecyclePhase::Setup => (4, "Setup"),
            LifecyclePhase::Build => (5, "Build"),
            LifecyclePhase::Review => (6, "Review"),
            LifecyclePhase::Deliver => (7, "Deliver"),
        };
        PhaseDescriptor {
            phase: self,
            order,
            label,
        }
    }
}

/// The data-driven metadata for one phase. A Rust-internal derived helper, not a wire type.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhaseDescriptor {
    pub phase: LifecyclePhase,
    pub order: u8,
    pub label: &'static str,
}

/// A configurable lifecycle rail — an ordered list of phases.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct LifecycleRail {
    phases: Vec<LifecyclePhase>,
}

impl LifecycleRail {
    /// Build a custom rail.
    pub fn new(phases: Vec<LifecyclePhase>) -> Self {
        Self { phases }
    }

    pub fn phases(&self) -> &[LifecyclePhase] {
        &self.phases
    }
}

impl Default for LifecycleRail {
    /// The canonical eight phases, in order.
    fn default() -> Self {
        Self {
            phases: LIFECYCLE_PHASES.to_vec(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_rail_is_the_canonical_eight_in_order() {
        let rail = LifecycleRail::default();
        assert_eq!(rail.phases(), &LIFECYCLE_PHASES);
        let orders: Vec<u8> = rail.phases().iter().map(|p| p.descriptor().order).collect();
        assert_eq!(orders, (0..8).collect::<Vec<u8>>());
    }

    #[test]
    fn rail_is_configurable() {
        let custom = LifecycleRail::new(vec![LifecyclePhase::Build, LifecyclePhase::Review]);
        assert_eq!(custom.phases().len(), 2);
        let json = serde_json::to_string(&custom).unwrap();
        let back: LifecycleRail = serde_json::from_str(&json).unwrap();
        assert_eq!(custom, back);
    }

    #[test]
    fn phase_labels_are_distinct() {
        let mut labels: Vec<&str> = LIFECYCLE_PHASES
            .iter()
            .map(|p| p.descriptor().label)
            .collect();
        let count = labels.len();
        labels.sort_unstable();
        labels.dedup();
        assert_eq!(labels.len(), count);
    }
}
