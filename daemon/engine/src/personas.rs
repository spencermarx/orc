//! **Persona resolution** — the control-plane policy for which markdown persona layers onto an agent
//! launch. Personas describe role + behavior boundaries; they are markdown, not code.
//!
//! Resolution order: a per-project override at `{project}/.orc/{role}.md` takes precedence over the
//! default `{personas_dir}/{role}.md`. The chosen persona is **additive** — the shell supplies it as a
//! system-prompt addendum that layers on top of the harness's own config (`CLAUDE.md`/`.claude`),
//! never replacing it. This function is **pure**: it returns the ordered candidate paths; the existence
//! check, file read, and system-prompt layering happen at the edge (the supervisor, at launch).

use std::path::{Path, PathBuf};

use orc_protocol::domain::AgentRole;

/// The ordered persona candidates for a role — project override first, default second. The shell uses
/// the first that exists and layers it additively onto the harness config.
pub fn persona_resolution_order(
    project_root: &Path,
    personas_dir: &Path,
    role: AgentRole,
) -> [PathBuf; 2] {
    let file = format!("{}.md", role.label());
    [
        project_root.join(".orc").join(&file),
        personas_dir.join(&file),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_override_precedes_the_default() {
        let order = persona_resolution_order(
            Path::new("/proj"),
            Path::new("/orc/personas"),
            AgentRole::Engineer,
        );
        assert_eq!(order[0], PathBuf::from("/proj/.orc/engineer.md"));
        assert_eq!(order[1], PathBuf::from("/orc/personas/engineer.md"));
    }

    #[test]
    fn each_role_resolves_to_its_label_file() {
        // The filename derives from the role's stable label (the inverse of `AgentRole::from_label`).
        for role in AgentRole::ALL {
            let order = persona_resolution_order(Path::new("/p"), Path::new("/d"), role);
            let expected = format!("{}.md", role.label());
            assert!(order[0].ends_with(&expected));
            assert!(order[1].ends_with(&expected));
        }
    }
}
