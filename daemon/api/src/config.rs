//! **Config resolution** — the edge loader for the on-disk **`.orc/config`** (TOML content,
//! extensionless), resolved across **three tiers, nearer wins**:
//!
//! ```text
//!   {project}/.orc/config  >  {project}/.orc/config.local  >  {root}/config
//!        (project tier)          (machine-local tier)         (root/global tier)
//! ```
//!
//! The merge is **field-by-field over `Option`s**: an *absent* field falls through to the outer
//! tier; a *present* field — **including an explicit off/skip value** (an empty hook string, an
//! explicit `"never"`) — wins and blocks the fallthrough. A missing file at any tier contributes
//! nothing (not an error); an **invalid typed field fails loudly, naming the field and the tier**.
//! Workspace-scope fields (the workspace monthly budget cap) are valid **only at the root tier** —
//! a project-tier value fails loud.
//!
//! One resolution produces **one [`ResolvedConfig`] document, sliced per consumer**: the fold's
//! [`OrchestrationConfig`] (only what the fold reads), the cost context's [`BudgetConfig`] (3c),
//! the launch seam's [`LaunchConfig`], and the board [`roster`](ResolvedConfig::roster) (3b) — the
//! engine's config type never carries fields the fold doesn't read. NL hooks pass through
//! **verbatim, never parsed** (the v1 control-plane invariant); only the deterministic knobs are
//! typed here, at the edge — the fold never parses a string. **Meaningful emptiness is banned in
//! the resolved slices**: a blank hook resolves to `None` (typed skip), never an empty string a
//! consumer must test.

use std::path::Path;

use orc_engine::{ApprovalGates, Gate, Hook, InvolveGate, OrchestrationConfig};
use orc_protocol::domain::{AutonomyPosture, Harness};
use serde::Deserialize;

// ── The raw on-disk document (one tier; everything optional) ────────────────────────────────────────

/// One tier's raw `.orc/config` document — every field optional so the Option-merge can
/// distinguish *absent* (fall through) from *present* (wins, incl. explicit off). Unknown keys are
/// rejected loudly (a typo'd knob must never silently do nothing).
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawConfig {
    /// The autonomy posture: `"yolo"` | `"interactive"`.
    posture: Option<String>,
    defaults: Option<RawDefaults>,
    approval: Option<RawApproval>,
    planning: Option<RawPlanning>,
    dispatch: Option<RawDispatch>,
    review: Option<RawReview>,
    branching: Option<RawBranching>,
    worktree: Option<RawWorktree>,
    delivery: Option<RawDelivery>,
    tickets: Option<RawTickets>,
    budgets: Option<RawBudgets>,
    board: Option<RawBoard>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawDefaults {
    /// The agent CLI: `"claude"` | `"codex"` | `"gemini"` | `"opencode"` | `"fake"`.
    agent_cmd: Option<String>,
    /// Extra harness CLI flags on every launch (the adapter enforces the interactive invariant).
    agent_flags: Option<Vec<String>>,
    /// A named custom launch template (carried on the launch knobs).
    agent_template: Option<String>,
    /// Custom auto-accept flags overriding the adapter's per-harness yolo default.
    yolo_flags: Option<Vec<String>>,
    /// The per-project concurrent-engineer cap.
    max_workers: Option<u32>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawApproval {
    /// `"ask"` | `"auto"`.
    ask_before_dispatching: Option<String>,
    ask_before_reviewing: Option<String>,
    ask_before_merging: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPlanning {
    goal: Option<RawPlanningGoal>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawPlanningGoal {
    /// NL hook: how to map plan artifacts onto beads (routed to the captain, never parsed).
    bead_creation_instructions: Option<String>,
    /// NL gate: when to pause for the user's plan review (`always`/`never`/condition).
    when_to_involve_user_in_plan: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawDispatch {
    goal: Option<RawDispatchGoal>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawDispatchGoal {
    /// NL hook: the universal assignment-brief addendum.
    assignment_instructions: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawReview {
    dev: Option<RawReviewTier>,
    goal: Option<RawReviewGoal>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawReviewTier {
    /// NL hook: how to review a bead (dev review is always-on; empty = the built-in persona).
    review_instructions: Option<String>,
    /// NL judgment-criteria hook: how the orchestrator judges the reviewer's output.
    how_to_determine_if_review_passed: Option<String>,
    max_rounds: Option<u32>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawReviewGoal {
    /// NL hook: how to review the whole goal (**empty/absent = skip** goal review).
    review_instructions: Option<String>,
    /// NL judgment-criteria hook (the orchestrator is the sole source of truth on pass/fail).
    how_to_determine_if_review_passed: Option<String>,
    /// NL hook: how engineers address goal-review feedback (embedded in corrective beads).
    how_to_address_review_feedback: Option<String>,
    /// NL gate: when to involve the user in goal review (`add-goal-review-gate` consumes this).
    when_to_involve_user_in_goal_review: Option<String>,
    max_rounds: Option<u32>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawBranching {
    /// NL hook: branch-naming guidance.
    strategy: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawWorktree {
    /// NL hook: worktree bootstrap (the engineer's FIRST action).
    setup_instructions: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawDelivery {
    goal: Option<RawDeliveryGoal>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawDeliveryGoal {
    /// NL hook: the delivery pipeline (**empty/absent = manual** branch presentation).
    on_completion_instructions: Option<String>,
    /// NL gate: when to pause for delivery approval (`always`/`never`/condition).
    when_to_involve_user_in_delivery: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTickets {
    /// NL hook: how to keep external trackers in sync over the lifecycle.
    strategy: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawBudgets {
    /// **Workspace-scope** (root tier ONLY): the workspace's monthly spend cap in USD.
    workspace_monthly_cap_usd: Option<f64>,
    /// The per-project spend cap in USD.
    project_cap_usd: Option<f64>,
    /// The fraction of a cap at which to alert (e.g. `0.8`).
    alert_threshold: Option<f64>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawBoard {
    /// The co-planning board roster (3b consumes it; the type is defined once, here).
    roster: Option<Vec<RawBoardMember>>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawBoardMember {
    /// The member's display name.
    name: String,
    /// The member's persona stem (resolved as `PersonaRef::Named` through the persona order).
    persona: String,
}

// ── The resolved slices (typed; meaningful emptiness banned) ─────────────────────────────────────────

/// The **budget slice** (the cost bounded context — 3c — consumes it; defined once, here).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BudgetConfig {
    /// The workspace monthly cap in USD (root tier only). `None` = uncapped.
    pub workspace_monthly_cap_usd: Option<f64>,
    /// The per-project cap in USD. `None` = uncapped.
    pub project_cap_usd: Option<f64>,
    /// The alert threshold as a fraction of a cap. `None` = no alert.
    pub alert_threshold: Option<f64>,
}

/// The **launch slice** — seeds the launch carrier's knobs (`LaunchKnobs`) per project.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LaunchConfig {
    /// Auto-approve permissioned actions (derived from the resolved YOLO posture).
    pub yolo: bool,
    /// Custom auto-accept flags overriding the adapter's per-harness yolo default.
    pub yolo_flags: Vec<String>,
    /// Extra harness CLI flags (the adapter enforces the interactive invariant).
    pub agent_flags: Vec<String>,
    /// A named custom launch template.
    pub template: Option<String>,
}

/// One co-planning board member (the roster type 3b consumes — `PersonaRef::Named(persona)`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardMember {
    pub name: String,
    pub persona: String,
}

/// The **opaque NL hooks with no fold reader** — routed verbatim by their owning consumers (the
/// captain's bead decomposition, the dev-review judgment, the tickets sync), never parsed. The
/// fold-routed hooks (branching, worktree-setup, assignment, dev/goal review instructions + the
/// goal-review judgment/feedback the M2 gate routes, delivery) live on the fold's
/// `OrchestrationConfig` slice instead.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RoutedHooks {
    /// How to map plan artifacts onto beads (`[planning.goal] bead_creation_instructions`).
    pub bead_creation: Option<Hook>,
    /// How the orchestrator judges a dev reviewer's output (`[review.dev] how_to_determine_if_review_passed`).
    pub dev_review_judgment: Option<Hook>,
    /// How to keep external trackers in sync (`[tickets] strategy`).
    pub tickets: Option<Hook>,
}

/// The **one resolved document** a three-tier resolution produces — sliced per consumer.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedConfig {
    /// The fold's slice (posture, harness, gates, rounds, cap, fold-routed hooks, involve gates).
    pub orchestration: OrchestrationConfig,
    /// The launch seam's slice.
    pub launch: LaunchConfig,
    /// The cost context's slice (3c).
    pub budget: BudgetConfig,
    /// The co-planning board roster (3b).
    pub roster: Vec<BoardMember>,
    /// The opaque NL hooks with no fold reader (their consumers route them).
    pub hooks: RoutedHooks,
}

/// A loud, named resolution error: every variant carries enough to point at the exact field + tier.
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("config tier {tier}: {source}")]
    Parse {
        tier: String,
        #[source]
        source: toml::de::Error,
    },
    #[error("config tier {tier}: field `{field}`: {detail}")]
    InvalidField {
        tier: String,
        field: String,
        detail: String,
    },
    #[error("config tier {tier}: field `{field}` is workspace-scope and valid only at the root/global tier")]
    WorkspaceScopeAtProjectTier { tier: String, field: String },
    #[error("config tier {tier}: {detail}")]
    Io { tier: String, detail: String },
}

// ── The three-tier resolution ────────────────────────────────────────────────────────────────────────

/// One parsed tier, tagged with where it came from (for loud errors).
struct Tier {
    name: String,
    raw: RawConfig,
}

/// Resolve a project's configuration: `{project_orc}/config` > `{project_orc}/config.local` >
/// `{root}/config`, merged field-by-field over `Option`s (absent falls through; present — incl.
/// explicit off — wins). `project_orc` is the project's `.orc/` directory; `root` is the optional
/// root/global config directory (e.g. `$ORC_CONFIG_DIR`). A missing file contributes nothing.
pub fn resolve(project_orc: &Path, root: Option<&Path>) -> Result<ResolvedConfig, ConfigError> {
    let tiers = [
        // Nearest first: project > machine-local > root/global.
        (project_orc.join("config"), "project (.orc/config)", false),
        (
            project_orc.join("config.local"),
            "local (.orc/config.local)",
            false,
        ),
    ];
    let mut parsed: Vec<Tier> = Vec::new();
    for (path, tier, _) in &tiers {
        if let Some(raw) = load_tier(path, tier)? {
            // Workspace-scope fields are valid ONLY at the root tier — fail loud here.
            if raw
                .budgets
                .as_ref()
                .and_then(|b| b.workspace_monthly_cap_usd)
                .is_some()
            {
                return Err(ConfigError::WorkspaceScopeAtProjectTier {
                    tier: tier.to_string(),
                    field: "budgets.workspace_monthly_cap_usd".into(),
                });
            }
            parsed.push(Tier {
                name: tier.to_string(),
                raw,
            });
        }
    }
    if let Some(root) = root {
        let path = root.join("config");
        if let Some(raw) = load_tier(&path, "root (global config)")? {
            parsed.push(Tier {
                name: "root (global config)".into(),
                raw,
            });
        }
    }
    merge(&parsed)
}

/// Parse one tier's file. Missing → `None` (not an error); unreadable/unparseable → loud.
fn load_tier(path: &Path, tier: &str) -> Result<Option<RawConfig>, ConfigError> {
    let src = match std::fs::read_to_string(path) {
        Ok(src) => src,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => {
            return Err(ConfigError::Io {
                tier: tier.to_string(),
                detail: format!("{}: {e}", path.display()),
            })
        }
    };
    let raw: RawConfig = toml::from_str(&src).map_err(|source| ConfigError::Parse {
        tier: tier.to_string(),
        source,
    })?;
    Ok(Some(raw))
}

/// The Option-merge: for each field, the **nearest tier where it is present** wins — including a
/// present-but-explicitly-off value (absent ≠ explicitly-off; get this wrong and `goal_review`
/// "skip" semantics silently invert across tiers).
fn merge(tiers: &[Tier]) -> Result<ResolvedConfig, ConfigError> {
    /// The nearest tier where the field is PRESENT wins, tagged with that tier's name (for loud
    /// typed-parse errors).
    macro_rules! nearest {
        ($($path:tt)+) => {
            tiers
                .iter()
                .find_map(|t| t.raw.$($path)+.cloned().map(|v| (v, t.name.clone())))
        };
    }

    // Typed mechanics — parsed at the edge, failing loud with field + tier.
    let posture = match nearest!(posture.as_ref()) {
        Some((s, tier)) => parse_posture(&s, &tier)?,
        None => AutonomyPosture::Interactive,
    };
    let harness = match nearest!(defaults.as_ref().and_then(|d| d.agent_cmd.as_ref())) {
        Some((s, tier)) => parse_harness(&s, &tier)?,
        None => Harness::Claude,
    };
    let gates = ApprovalGates {
        dispatch: match nearest!(approval
            .as_ref()
            .and_then(|a| a.ask_before_dispatching.as_ref()))
        {
            Some((s, tier)) => parse_gate(&s, "approval.ask_before_dispatching", &tier)?,
            None => Gate::Ask,
        },
        review: match nearest!(approval
            .as_ref()
            .and_then(|a| a.ask_before_reviewing.as_ref()))
        {
            Some((s, tier)) => parse_gate(&s, "approval.ask_before_reviewing", &tier)?,
            None => Gate::Auto,
        },
        merge: match nearest!(approval
            .as_ref()
            .and_then(|a| a.ask_before_merging.as_ref()))
        {
            Some((s, tier)) => parse_gate(&s, "approval.ask_before_merging", &tier)?,
            None => Gate::Ask,
        },
    };
    let max_workers = nearest!(defaults.as_ref().and_then(|d| d.max_workers.as_ref()))
        .map(|(v, _)| v)
        .unwrap_or(3);
    let max_review_rounds = nearest!(review
        .as_ref()
        .and_then(|r| r.dev.as_ref())
        .and_then(|d| d.max_rounds.as_ref()))
    .map(|(v, _)| v)
    .unwrap_or(3);
    let max_goal_rounds = nearest!(review
        .as_ref()
        .and_then(|r| r.goal.as_ref())
        .and_then(|g| g.max_rounds.as_ref()))
    .map(|(v, _)| v)
    .unwrap_or(3);

    // NL hooks: the nearest PRESENT string wins (an explicit "" = typed off → None); pass through
    // verbatim otherwise. Meaningful emptiness never reaches the resolved slice.
    let hook = |present: Option<(String, String)>| present.and_then(|(s, _)| Hook::new(s));
    let branching = hook(nearest!(branching
        .as_ref()
        .and_then(|b| b.strategy.as_ref())));
    let worktree_setup = hook(nearest!(worktree
        .as_ref()
        .and_then(|w| w.setup_instructions.as_ref())));
    let assignment_brief = hook(nearest!(dispatch
        .as_ref()
        .and_then(|d| d.goal.as_ref())
        .and_then(|g| g.assignment_instructions.as_ref())));
    let dev_review = hook(nearest!(review
        .as_ref()
        .and_then(|r| r.dev.as_ref())
        .and_then(|d| d.review_instructions.as_ref())));
    let goal_review = hook(nearest!(review
        .as_ref()
        .and_then(|r| r.goal.as_ref())
        .and_then(|g| g.review_instructions.as_ref())));
    // The goal-review judgment + feedback hooks are **fold-routed** (M2 owns these readers): the
    // judgment rides the goal reviewer's kickoff, the feedback the corrective-bead brief.
    let goal_review_judgment = hook(nearest!(review
        .as_ref()
        .and_then(|r| r.goal.as_ref())
        .and_then(|g| g.how_to_determine_if_review_passed.as_ref())));
    let goal_review_feedback = hook(nearest!(review
        .as_ref()
        .and_then(|r| r.goal.as_ref())
        .and_then(|g| g.how_to_address_review_feedback.as_ref())));
    let delivery = hook(nearest!(delivery
        .as_ref()
        .and_then(|d| d.goal.as_ref())
        .and_then(|g| g.on_completion_instructions.as_ref())));

    // Involve gates: the sentinel mapping happens AFTER the merge (a present "never"/"" wins as a
    // value first; `from_config` then types it — `""` is the documented "always").
    let involve = |present: Option<(String, String)>| match present {
        Some((s, _)) => InvolveGate::from_config(&s),
        None => InvolveGate::Always,
    };
    let involve_in_plan = involve(nearest!(planning
        .as_ref()
        .and_then(|p| p.goal.as_ref())
        .and_then(|g| g.when_to_involve_user_in_plan.as_ref())));
    let involve_in_goal_review = involve(nearest!(review
        .as_ref()
        .and_then(|r| r.goal.as_ref())
        .and_then(|g| g.when_to_involve_user_in_goal_review.as_ref())));
    let involve_in_delivery = involve(nearest!(delivery
        .as_ref()
        .and_then(|d| d.goal.as_ref())
        .and_then(|g| g.when_to_involve_user_in_delivery.as_ref())));

    let orchestration = OrchestrationConfig {
        posture,
        harness,
        gates,
        max_workers,
        max_review_rounds,
        max_goal_rounds,
        branching,
        worktree_setup,
        assignment_brief,
        dev_review,
        goal_review,
        goal_review_judgment,
        goal_review_feedback,
        delivery,
        involve_in_plan,
        involve_in_goal_review,
        involve_in_delivery,
    };

    let launch = LaunchConfig {
        yolo: posture == AutonomyPosture::Yolo,
        yolo_flags: nearest!(defaults.as_ref().and_then(|d| d.yolo_flags.as_ref()))
            .map(|(v, _)| v)
            .unwrap_or_default(),
        agent_flags: nearest!(defaults.as_ref().and_then(|d| d.agent_flags.as_ref()))
            .map(|(v, _)| v)
            .unwrap_or_default(),
        template: nearest!(defaults.as_ref().and_then(|d| d.agent_template.as_ref()))
            .and_then(|(s, _)| (!s.trim().is_empty()).then_some(s)),
    };

    let budget = BudgetConfig {
        // Root-tier-only by the project-tier rejection above; merged like any other field.
        workspace_monthly_cap_usd: nearest!(budgets
            .as_ref()
            .and_then(|b| b.workspace_monthly_cap_usd.as_ref()))
        .map(|(v, _)| v),
        project_cap_usd: nearest!(budgets.as_ref().and_then(|b| b.project_cap_usd.as_ref()))
            .map(|(v, _)| v),
        alert_threshold: nearest!(budgets.as_ref().and_then(|b| b.alert_threshold.as_ref()))
            .map(|(v, _)| v),
    };

    let roster = nearest!(board.as_ref().and_then(|b| b.roster.as_ref()))
        .map(|(members, _)| {
            members
                .into_iter()
                .map(|m| BoardMember {
                    name: m.name,
                    persona: m.persona,
                })
                .collect()
        })
        .unwrap_or_default();

    let hooks = RoutedHooks {
        bead_creation: hook(nearest!(planning
            .as_ref()
            .and_then(|p| p.goal.as_ref())
            .and_then(|g| g.bead_creation_instructions.as_ref()))),
        dev_review_judgment: hook(nearest!(review
            .as_ref()
            .and_then(|r| r.dev.as_ref())
            .and_then(|d| d.how_to_determine_if_review_passed.as_ref()))),
        tickets: hook(nearest!(tickets.as_ref().and_then(|t| t.strategy.as_ref()))),
    };

    Ok(ResolvedConfig {
        orchestration,
        launch,
        budget,
        roster,
        hooks,
    })
}

fn parse_posture(s: &str, tier: &str) -> Result<AutonomyPosture, ConfigError> {
    match s.trim().to_ascii_lowercase().as_str() {
        "yolo" => Ok(AutonomyPosture::Yolo),
        "interactive" => Ok(AutonomyPosture::Interactive),
        other => Err(ConfigError::InvalidField {
            tier: tier.to_string(),
            field: "posture".into(),
            detail: format!("`{other}` is not a posture (expected `yolo` or `interactive`)"),
        }),
    }
}

fn parse_harness(s: &str, tier: &str) -> Result<Harness, ConfigError> {
    match s.trim().to_ascii_lowercase().as_str() {
        "claude" => Ok(Harness::Claude),
        "codex" => Ok(Harness::Codex),
        "gemini" => Ok(Harness::Gemini),
        "opencode" => Ok(Harness::OpenCode),
        "fake" => Ok(Harness::Fake),
        other => Err(ConfigError::InvalidField {
            tier: tier.to_string(),
            field: "defaults.agent_cmd".into(),
            detail: format!(
                "`{other}` is not a harness (expected claude|codex|gemini|opencode|fake)"
            ),
        }),
    }
}

fn parse_gate(s: &str, field: &str, tier: &str) -> Result<Gate, ConfigError> {
    match s.trim().to_ascii_lowercase().as_str() {
        "ask" => Ok(Gate::Ask),
        "auto" => Ok(Gate::Auto),
        other => Err(ConfigError::InvalidField {
            tier: tier.to_string(),
            field: field.to_string(),
            detail: format!("`{other}` is not a gate (expected `ask` or `auto`)"),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(dir: &Path, name: &str, content: &str) {
        std::fs::create_dir_all(dir).unwrap();
        std::fs::write(dir.join(name), content).unwrap();
    }

    #[test]
    fn missing_files_resolve_to_the_documented_defaults() {
        let dir = tempfile::tempdir().unwrap();
        let r = resolve(&dir.path().join(".orc"), None).unwrap();
        assert_eq!(r.orchestration, OrchestrationConfig::default());
        assert_eq!(r.launch, LaunchConfig::default());
        assert_eq!(r.budget, BudgetConfig::default());
        assert!(r.roster.is_empty());
        assert_eq!(r.hooks, RoutedHooks::default());
    }

    #[test]
    fn three_tier_precedence_is_project_over_local_over_root() {
        let dir = tempfile::tempdir().unwrap();
        let orc = dir.path().join(".orc");
        let root = dir.path().join("root");
        // A field set at every tier (project wins), one only at local, one only at root.
        write(&orc, "config", "posture = \"yolo\"\n");
        write(
            &orc,
            "config.local",
            "posture = \"interactive\"\n[defaults]\nmax_workers = 7\n",
        );
        write(
            &root,
            "config",
            "posture = \"interactive\"\n[defaults]\nmax_workers = 1\n[review.dev]\nmax_rounds = 9\n",
        );
        let r = resolve(&orc, Some(&root)).unwrap();
        assert_eq!(
            r.orchestration.posture,
            AutonomyPosture::Yolo,
            "project wins"
        );
        assert_eq!(r.orchestration.max_workers, 7, "local beats root");
        assert_eq!(r.orchestration.max_review_rounds, 9, "root fills the rest");
    }

    #[test]
    fn an_explicit_off_wins_over_an_outer_tier_and_differs_from_absent() {
        let dir = tempfile::tempdir().unwrap();
        let orc = dir.path().join(".orc");
        let root = dir.path().join("root");
        // Root configures goal review + a delivery pipeline + involve=never.
        write(
            &root,
            "config",
            concat!(
                "[review.goal]\nreview_instructions = \"review the whole branch\"\n",
                "when_to_involve_user_in_goal_review = \"never\"\n",
                "[delivery.goal]\non_completion_instructions = \"push and open a PR\"\n",
            ),
        );
        // The project EXPLICITLY turns goal review off ("" = the typed skip) — present wins…
        write(
            &orc,
            "config",
            "[review.goal]\nreview_instructions = \"\"\n",
        );
        let r = resolve(&orc, Some(&root)).unwrap();
        assert_eq!(
            r.orchestration.goal_review, None,
            "explicit off wins over the root instruction (absent ≠ explicitly-off)"
        );
        // …while the ABSENT fields fall through to root.
        assert_eq!(
            r.orchestration.delivery.as_ref().map(|h| h.text()),
            Some("push and open a PR"),
            "absent falls through"
        );
        assert_eq!(
            r.orchestration.involve_in_goal_review,
            InvolveGate::Never,
            "the involve sentinel falls through and types at the edge"
        );
    }

    #[test]
    fn invalid_typed_fields_fail_loud_naming_field_and_tier() {
        let dir = tempfile::tempdir().unwrap();
        let orc = dir.path().join(".orc");
        write(&orc, "config", "posture = \"bananas\"\n");
        let err = resolve(&orc, None).unwrap_err().to_string();
        assert!(err.contains("posture"), "names the field: {err}");
        assert!(err.contains("project"), "names the tier: {err}");

        // A malformed gate at the LOCAL tier names that tier.
        let dir = tempfile::tempdir().unwrap();
        let orc = dir.path().join(".orc");
        write(
            &orc,
            "config.local",
            "[approval]\nask_before_merging = \"maybe\"\n",
        );
        let err = resolve(&orc, None).unwrap_err().to_string();
        assert!(err.contains("ask_before_merging"), "{err}");
        assert!(err.contains("local"), "{err}");

        // An unknown key (a typo'd knob) is rejected loudly, never silently ignored.
        let dir = tempfile::tempdir().unwrap();
        let orc = dir.path().join(".orc");
        write(&orc, "config", "[defaults]\nmax_wrokers = 3\n");
        let err = resolve(&orc, None).unwrap_err().to_string();
        assert!(err.contains("project"), "{err}");

        // TOML that does not parse at all is loud too.
        let dir = tempfile::tempdir().unwrap();
        let orc = dir.path().join(".orc");
        write(&orc, "config", "posture = [unclosed\n");
        assert!(resolve(&orc, None).is_err());
    }

    #[test]
    fn workspace_scope_fields_are_root_tier_only() {
        let dir = tempfile::tempdir().unwrap();
        let orc = dir.path().join(".orc");
        let root = dir.path().join("root");
        // At the root tier the workspace cap is valid…
        write(
            &root,
            "config",
            "[budgets]\nworkspace_monthly_cap_usd = 100.0\n",
        );
        let r = resolve(&orc, Some(&root)).unwrap();
        assert_eq!(r.budget.workspace_monthly_cap_usd, Some(100.0));

        // …at a project tier it fails loud, naming field + tier.
        write(
            &orc,
            "config",
            "[budgets]\nworkspace_monthly_cap_usd = 50.0\n",
        );
        let err = resolve(&orc, Some(&root)).unwrap_err().to_string();
        assert!(err.contains("workspace_monthly_cap_usd"), "{err}");
        assert!(err.contains("project"), "{err}");

        // The same field in config.local is equally rejected (machine-local ≠ workspace).
        let dir = tempfile::tempdir().unwrap();
        let orc = dir.path().join(".orc");
        write(
            &orc,
            "config.local",
            "[budgets]\nworkspace_monthly_cap_usd = 50.0\n",
        );
        let err = resolve(&orc, None).unwrap_err().to_string();
        assert!(err.contains("local"), "{err}");
    }

    #[test]
    fn one_resolution_slices_per_consumer_without_field_bleed() {
        let dir = tempfile::tempdir().unwrap();
        let orc = dir.path().join(".orc");
        let root = dir.path().join("root");
        write(
            &orc,
            "config",
            concat!(
                "posture = \"yolo\"\n",
                "[defaults]\nagent_cmd = \"fake\"\nmax_workers = 2\n",
                "agent_flags = [\"--verbose\"]\nagent_template = \"custom\"\n",
                "yolo_flags = [\"--force-yes\"]\n",
                "[approval]\nask_before_merging = \"auto\"\n",
                "[planning.goal]\nbead_creation_instructions = \"one bead per endpoint\"\n",
                "when_to_involve_user_in_plan = \"never\"\n",
                "[dispatch.goal]\nassignment_instructions = \"follow CONTRIBUTING.md\"\n",
                "[review.dev]\nreview_instructions = \"strict\"\nmax_rounds = 2\n",
                "how_to_determine_if_review_passed = \"no should-fix left\"\n",
                "[review.goal]\nreview_instructions = \"cohesion\"\nmax_rounds = 4\n",
                "how_to_address_review_feedback = \"corrective beads\"\n",
                "[branching]\nstrategy = \"feat/ prefix\"\n",
                "[worktree]\nsetup_instructions = \"pnpm install\"\n",
                "[delivery.goal]\non_completion_instructions = \"open a PR\"\n",
                "when_to_involve_user_in_delivery = \"never\"\n",
                "[tickets]\nstrategy = \"sync JIRA\"\n",
                "[budgets]\nproject_cap_usd = 25.0\nalert_threshold = 0.8\n",
                "[board]\nroster = [{ name = \"Ada\", persona = \"architect\" }]\n",
            ),
        );
        write(
            &root,
            "config",
            "[budgets]\nworkspace_monthly_cap_usd = 500.0\n",
        );
        let r = resolve(&orc, Some(&root)).unwrap();

        // The fold's slice — only what the fold reads.
        let o = &r.orchestration;
        assert_eq!(o.posture, AutonomyPosture::Yolo);
        assert_eq!(o.harness, Harness::Fake);
        assert_eq!(o.max_workers, 2);
        assert_eq!(o.gates.merge, Gate::Auto);
        assert_eq!(o.max_review_rounds, 2);
        assert_eq!(o.max_goal_rounds, 4);
        assert_eq!(o.dev_review.as_ref().map(|h| h.text()), Some("strict"));
        assert_eq!(o.goal_review.as_ref().map(|h| h.text()), Some("cohesion"));
        assert_eq!(o.delivery.as_ref().map(|h| h.text()), Some("open a PR"));
        assert_eq!(o.branching.as_ref().map(|h| h.text()), Some("feat/ prefix"));
        assert_eq!(
            o.worktree_setup.as_ref().map(|h| h.text()),
            Some("pnpm install")
        );
        assert_eq!(
            o.assignment_brief.as_ref().map(|h| h.text()),
            Some("follow CONTRIBUTING.md")
        );
        assert_eq!(o.involve_in_plan, InvolveGate::Never);
        assert_eq!(o.involve_in_delivery, InvolveGate::Never);
        // The goal-review judgment/feedback hooks are fold-routed (M2 owns these readers).
        assert_eq!(
            o.goal_review_feedback.as_ref().map(|h| h.text()),
            Some("corrective beads")
        );

        // The launch slice — yolo derived from the posture; knobs verbatim.
        assert!(r.launch.yolo);
        assert_eq!(r.launch.yolo_flags, vec!["--force-yes"]);
        assert_eq!(r.launch.agent_flags, vec!["--verbose"]);
        assert_eq!(r.launch.template.as_deref(), Some("custom"));

        // The budget slice — workspace cap from root, project knobs from the project tier.
        assert_eq!(r.budget.workspace_monthly_cap_usd, Some(500.0));
        assert_eq!(r.budget.project_cap_usd, Some(25.0));
        assert_eq!(r.budget.alert_threshold, Some(0.8));

        // The roster (3b's type, defined once here).
        assert_eq!(
            r.roster,
            vec![BoardMember {
                name: "Ada".into(),
                persona: "architect".into()
            }]
        );

        // The routed-only hooks (no fold reader).
        assert_eq!(
            r.hooks.bead_creation.as_ref().map(|h| h.text()),
            Some("one bead per endpoint")
        );
        assert_eq!(
            r.hooks.dev_review_judgment.as_ref().map(|h| h.text()),
            Some("no should-fix left")
        );
        assert_eq!(
            r.hooks.tickets.as_ref().map(|h| h.text()),
            Some("sync JIRA")
        );
    }
}
