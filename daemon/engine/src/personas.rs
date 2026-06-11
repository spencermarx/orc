//! **Persona resolution** — the control-plane policy for which markdown persona layers onto an agent
//! launch. Personas describe role + behavior boundaries; they are markdown, not code.
//!
//! Resolution order: a per-project override at `{project}/.orc/{stem}.md` takes precedence over the
//! default `{personas_dir}/{stem}.md`, where the stem is selected by the typed [`PersonaRef`] — the
//! role's stable label for `Role`, the persona's name for `Named` (3b's per-member disciplines ride
//! the same order). The chosen persona is **additive** — the shell supplies it as a system-prompt
//! addendum that layers on top of the harness's own config (`CLAUDE.md`/`.claude`), never replacing
//! it. This function is **pure**: it returns the ordered candidate paths; the existence check, file
//! read, and system-prompt layering happen at the edge (the launch host, at launch).

use std::path::{Path, PathBuf};

use orc_protocol::domain::PersonaRef;

/// The ordered persona candidates for a selector — the project override first (when a project root
/// is known), the default second. The shell uses the first that exists and layers it additively onto
/// the harness config.
pub fn persona_candidates(
    project_root: Option<&Path>,
    personas_dir: &Path,
    persona: &PersonaRef,
) -> Vec<PathBuf> {
    let file = match persona {
        PersonaRef::Role(role) => format!("{}.md", role.label()),
        PersonaRef::Named(name) => format!("{name}.md"),
    };
    let mut candidates = Vec::with_capacity(2);
    if let Some(root) = project_root {
        candidates.push(root.join(".orc").join(&file));
    }
    candidates.push(personas_dir.join(&file));
    candidates
}

#[cfg(test)]
mod tests {
    use super::*;
    use orc_protocol::domain::AgentRole;

    #[test]
    fn project_override_precedes_the_default() {
        let order = persona_candidates(
            Some(Path::new("/proj")),
            Path::new("/orc/personas"),
            &PersonaRef::Role(AgentRole::Engineer),
        );
        assert_eq!(
            order,
            vec![
                PathBuf::from("/proj/.orc/engineer.md"),
                PathBuf::from("/orc/personas/engineer.md"),
            ]
        );
    }

    #[test]
    fn no_project_root_resolves_the_default_only() {
        let order = persona_candidates(
            None,
            Path::new("/orc/personas"),
            &PersonaRef::Role(AgentRole::Reviewer),
        );
        assert_eq!(order, vec![PathBuf::from("/orc/personas/reviewer.md")]);
    }

    #[test]
    fn each_role_resolves_to_its_label_file() {
        // The filename derives from the role's stable label (the inverse of `AgentRole::from_label`).
        for role in AgentRole::ALL {
            let order = persona_candidates(
                Some(Path::new("/p")),
                Path::new("/d"),
                &PersonaRef::Role(role),
            );
            let expected = format!("{}.md", role.label());
            assert!(order[0].ends_with(&expected));
            assert!(order[1].ends_with(&expected));
        }
    }

    #[test]
    fn a_named_persona_resolves_by_its_stem_through_the_same_order() {
        // The 3b seam: a board member's discipline persona rides the same resolution order.
        let order = persona_candidates(
            Some(Path::new("/p")),
            Path::new("/d"),
            &PersonaRef::Named("security".into()),
        );
        assert_eq!(
            order,
            vec![
                PathBuf::from("/p/.orc/security.md"),
                PathBuf::from("/d/security.md"),
            ]
        );
    }
}
