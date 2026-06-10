//! Id minting — the store/supervisor mint ids, never the pure engine (the data spine).
//!
//! Ids are **ULID** (time-ordered, like UUIDv7), so a `(project_id, id)` index is roughly insert-
//! ordered and ids sort by creation. The branded newtypes live in `orc-protocol`; here we only mint.

use orc_protocol::domain::{BeadId, ConditionId, GoalId, ProjectId, WorkspaceId};

/// A fresh time-ordered id string (ULID).
pub fn mint() -> String {
    ulid::Ulid::new().to_string()
}

/// A fresh id with a stable kind prefix, so a raw id is self-describing in the log.
fn mint_prefixed(prefix: &str) -> String {
    format!("{prefix}-{}", mint())
}

pub fn mint_workspace_id() -> WorkspaceId {
    WorkspaceId::new(mint_prefixed("ws"))
}
pub fn mint_project_id() -> ProjectId {
    ProjectId::new(mint_prefixed("proj"))
}
pub fn mint_goal_id() -> GoalId {
    GoalId::new(mint_prefixed("goal"))
}
pub fn mint_bead_id() -> BeadId {
    BeadId::new(mint_prefixed("bead"))
}
pub fn mint_condition_id() -> ConditionId {
    ConditionId::new(mint_prefixed("cond"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn minted_ids_are_unique_and_prefixed() {
        let a = mint_goal_id();
        let b = mint_goal_id();
        assert_ne!(a, b);
        assert!(a.as_str().starts_with("goal-"));
    }

    #[test]
    fn minted_ids_are_unique_well_formed_ulids() {
        // ULIDs are time-ordered at millisecond granularity (random tiebreak within a ms), so we
        // assert the durable property we rely on: uniqueness + a parseable 26-char Crockford ULID.
        let a = mint();
        let b = mint();
        assert_ne!(a, b);
        assert_eq!(a.len(), 26);
        assert!(a.parse::<ulid::Ulid>().is_ok());
    }
}
