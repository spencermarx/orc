//! Encoding domain enums ↔ SQLite text columns.
//!
//! Strongly-typed columns: every enum is stored as its serde representation (the same string the wire
//! uses, e.g. `"Build"`, `"AnswerProvided"`) and decoded back through serde, so an unknown string
//! round-trips to a typed error rather than a silent default. `EntityRef` is split into a `(kind, id)`
//! pair so the condition **resolution key** is an indexable equality (`on_kind = ? AND on_id = ?`).

use orc_protocol::domain::EntityRef;
use orc_protocol::domain::{BeadId, GoalId, ProjectId, WorkspaceId};
use serde::de::DeserializeOwned;
use serde::Serialize;

use crate::{Result, StoreError};

/// Encode a serde enum to its column string (no surrounding quotes — the bare variant name for unit
/// variants; serde_json for any payload-bearing enum).
pub fn enc<T: Serialize>(value: &T) -> Result<String> {
    let json = serde_json::to_string(value)?;
    // Unit string-union variants serialize as `"Build"`; strip the quotes for a clean column value.
    Ok(json.trim_matches('"').to_owned())
}

/// Decode a column string back to its serde enum, re-quoting a bare variant name for serde_json.
pub fn dec<T: DeserializeOwned>(s: &str) -> Result<T> {
    // A bare variant name needs re-quoting; an object (`{...}`) is parsed as-is.
    let json = if s.starts_with('{') || s.starts_with('"') {
        s.to_owned()
    } else {
        format!("\"{s}\"")
    };
    Ok(serde_json::from_str(&json)?)
}

/// Split an [`EntityRef`] into its `(kind, id)` column pair (the resolution-key shape).
pub fn entity_parts(e: &EntityRef) -> (&'static str, String) {
    match e {
        EntityRef::Workspace(id) => ("Workspace", id.to_string()),
        EntityRef::Project(id) => ("Project", id.to_string()),
        EntityRef::Goal(id) => ("Goal", id.to_string()),
        EntityRef::Bead(id) => ("Bead", id.to_string()),
    }
}

/// Rebuild an [`EntityRef`] from its `(kind, id)` column pair (exhaustive — an unknown kind errors).
pub fn entity_from_parts(kind: &str, id: &str) -> Result<EntityRef> {
    Ok(match kind {
        "Workspace" => EntityRef::Workspace(WorkspaceId::new(id)),
        "Project" => EntityRef::Project(ProjectId::new(id)),
        "Goal" => EntityRef::Goal(GoalId::new(id)),
        "Bead" => EntityRef::Bead(BeadId::new(id)),
        other => {
            return Err(StoreError::Rejected(format!(
                "unknown entity kind in store: {other}"
            )))
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use orc_protocol::domain::{AutoResolveTrigger, DomainStatusKind, LifecyclePhase};

    #[test]
    fn enum_columns_round_trip() {
        let s = enc(&LifecyclePhase::Build).unwrap();
        assert_eq!(s, "Build");
        assert_eq!(dec::<LifecyclePhase>(&s).unwrap(), LifecyclePhase::Build);

        let t = enc(&AutoResolveTrigger::AnswerProvided).unwrap();
        assert_eq!(
            dec::<AutoResolveTrigger>(&t).unwrap(),
            AutoResolveTrigger::AnswerProvided
        );

        let d = enc(&DomainStatusKind::Done).unwrap();
        assert_eq!(dec::<DomainStatusKind>(&d).unwrap(), DomainStatusKind::Done);
    }

    #[test]
    fn unknown_column_value_is_a_typed_error_not_a_default() {
        assert!(dec::<LifecyclePhase>("Yesterday").is_err());
    }

    #[test]
    fn entity_ref_splits_and_rejoins() {
        let e = EntityRef::Bead(BeadId::new("b1"));
        let (k, id) = entity_parts(&e);
        assert_eq!(k, "Bead");
        assert_eq!(entity_from_parts(k, &id).unwrap(), e);
        assert!(entity_from_parts("Galaxy", "x").is_err());
    }
}
