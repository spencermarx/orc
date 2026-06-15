//! The **control-plane configuration** the orchestration fold *routes* but **never parses** (the v1
//! "config is natural-language hooks interpreted by agents" invariant).
//!
//! Every NL field is an opaque [`Hook`] — the engine only decides *when* it fires and *who* receives
//! it; the agent interprets the semantics. The deterministic knobs (the binary approval [`Gate`]s, the
//! per-project [`AutonomyPosture`], the bounded review-round limits, the worker cap) are the only
//! typed mechanics. The string→typed mapping happens at the edge (the config loader resolving
//! `{project}/.orc/config` > `{project}/.orc/config.local` > the root/global defaults), so the
//! **fold itself never parses a string**.
//!
//! **Meaningful emptiness is banned in this resolved layer**: skip/always/off are typed values —
//! an optional hook is `Option<Hook>` (`None` = skip / use the built-in), an involvement gate is
//! [`InvolveGate`] — never an empty string the fold tests for control flow.
//!
//! Defaults mirror v1 (`v1-2-domain-config.md` §3): dispatch=ask, merge=ask (dev review is
//! always-on — no review gate); review rounds = 3; worker cap = 3; involve-me = always; goal review
//! skipped; delivery manual.

use orc_protocol::domain::{AutonomyPosture, Harness};

/// An opaque, **non-blank** natural-language hook — routed to an agent verbatim, **never parsed**
/// by the engine. "No instruction" is `Option<Hook>::None` at the resolved layer, never an empty
/// string (meaningful emptiness is banned; the loader maps a blank/explicit-off value to `None`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hook(String);

impl Hook {
    /// Build from any string-like. Returns `None` for a blank string — an absent instruction is
    /// `Option<Hook>::None` by construction, not an empty `Hook` a consumer must test.
    pub fn new(s: impl Into<String>) -> Option<Self> {
        let s = s.into();
        if s.trim().is_empty() {
            None
        } else {
            Some(Hook(s))
        }
    }

    /// The raw text to route to the agent (verbatim — the engine never interprets it; non-blank by
    /// construction).
    pub fn text(&self) -> &str {
        &self.0
    }
}

/// A binary approval gate. Whether it *pauses* additionally depends on the [`AutonomyPosture`]
/// (YOLO never pauses).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    /// Confirm with a human at this point (under an Interactive posture).
    Ask,
    /// Proceed without a human gate.
    Auto,
}

/// The two binary human-judgment gates wrapping the **dispatch** and **merge** transitions
/// (`[approval]` in v1). There is no `review` gate: **dev review is always-on** (the review loop runs
/// unconditionally), so a `review` gate mode would be a parsed knob with no behavioral consumer — it
/// is deleted end-to-end (direct cutover, no dead config).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApprovalGates {
    pub dispatch: Gate,
    pub merge: Gate,
}

impl Default for ApprovalGates {
    /// v1 defaults: dispatch=ask, merge=ask.
    fn default() -> Self {
        Self {
            dispatch: Gate::Ask,
            merge: Gate::Ask,
        }
    }
}

/// A per-goal "involve me" gate (`when_to_involve_user_in_{plan,goal_review,delivery}`). The
/// string→enum mapping is done at config load (recognizing the documented `always`/`never`
/// sentinels) so the **fold never parses**; a free-form NL condition is carried as
/// [`InvolveGate::Conditional`] and treated pause-safe (the agent would evaluate the condition;
/// until then the engine surfaces for review).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum InvolveGate {
    /// Always pause for the user (the v1 default, including an empty hook).
    #[default]
    Always,
    /// Never pause — proceed autonomously.
    Never,
    /// A natural-language condition (routed to the agent; pause-safe until evaluated).
    Conditional(Hook),
}

impl InvolveGate {
    /// Map a config string to the typed gate at the **edge** (config load) — the documented
    /// `always`/`never` sentinels, else a routed NL condition. The fold consumes only the enum.
    pub fn from_config(s: &str) -> Self {
        match s.trim().to_ascii_lowercase().as_str() {
            "" | "always" => InvolveGate::Always,
            "never" => InvolveGate::Never,
            _ => InvolveGate::Conditional(Hook::new(s).expect("non-blank by the match above")),
        }
    }

    /// Whether this gate pauses for the user at its lifecycle moment. A free-form condition is
    /// pause-safe (surface for review rather than silently proceed — the hard-safety-net philosophy).
    pub fn pauses(&self) -> bool {
        !matches!(self, InvolveGate::Never)
    }
}

/// The resolved orchestration configuration for a project — **only what the fold reads**: the NL
/// hooks it routes (verbatim, never parsed) plus the deterministic mechanics (posture, gates,
/// bounded rounds, the worker cap). One slice of the loader's resolved document (budgets, launch
/// knobs, and the board roster live on their own slices — this type never carries fields the fold
/// doesn't read). Seeded by the shell from the project's resolved `.orc/config`
/// (`{project}/.orc/config` > local > global) via [`crate::OrchestrationState::configure`]; the
/// fold treats it as data.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrchestrationConfig {
    /// YOLO (auto-proceed where safe) vs Interactive (confirm at gates). The hard safety net is
    /// non-bypassable under either.
    pub posture: AutonomyPosture,
    /// The agent CLI launched for this project's workers (`[defaults] agent_cmd`; v1 prefers Claude).
    pub harness: Harness,
    /// The binary approval gates.
    pub gates: ApprovalGates,
    /// The per-project concurrent-engineer cap (`[defaults] max_workers`, default 3) — **one home**:
    /// dispatch reads it from this per-project config (never a fleet singleton).
    pub max_workers: u32,
    /// Max dev-review rounds before escalation (`[review.dev] max_rounds`, default 3).
    pub max_review_rounds: u32,
    /// Max goal-review rounds before escalation (`[review.goal] max_rounds`, default 3).
    pub max_goal_rounds: u32,
    /// Branch-naming guidance (`[branching] strategy`) — routed at goal creation. `None` = built-in.
    pub branching: Option<Hook>,
    /// Worktree bootstrap (`[worktree] setup_instructions`) — routed as the engineer's FIRST action.
    /// `None` = no setup.
    pub worktree_setup: Option<Hook>,
    /// Universal assignment-brief addendum (`[dispatch.goal] assignment_instructions`). `None` = none.
    pub assignment_brief: Option<Hook>,
    /// How to review a bead (`[review.dev] review_instructions`) — routed to the reviewer. Dev
    /// review is always-on; `None` = the built-in reviewer persona.
    pub dev_review: Option<Hook>,
    /// How the orchestrator judges a dev reviewer's output
    /// (`[review.dev] how_to_determine_if_review_passed`) — routed into the dev reviewer's kickoff
    /// brief alongside `dev_review` (the dev-tier mirror of `goal_review_judgment`). `None` = the
    /// built-in judgment.
    pub dev_review_judgment: Option<Hook>,
    /// How to review the whole goal (`[review.goal] review_instructions`) — **`None` = skip** goal
    /// review (the typed value, never an empty string).
    pub goal_review: Option<Hook>,
    /// How the orchestrator judges a goal reviewer's output
    /// (`[review.goal] how_to_determine_if_review_passed`) — routed into the goal reviewer's kickoff
    /// brief alongside `goal_review`. `None` = the built-in judgment. (M2 owns this fold reader.)
    pub goal_review_judgment: Option<Hook>,
    /// How engineers address goal-review feedback (`[review.goal] how_to_address_review_feedback`) —
    /// routed into the corrective-bead brief on a ChangesRequested goal verdict. `None` = none.
    pub goal_review_feedback: Option<Hook>,
    /// The delivery pipeline (`[delivery.goal] on_completion_instructions`) — **`None` = manual**
    /// branch presentation.
    pub delivery: Option<Hook>,
    /// Per-goal plan-involvement gate (`when_to_involve_user_in_plan`).
    pub involve_in_plan: InvolveGate,
    /// Per-goal goal-review-involvement gate (`when_to_involve_user_in_goal_review`) — the field
    /// `add-goal-review-gate` consumes (the routing/gating semantics land there).
    pub involve_in_goal_review: InvolveGate,
    /// Per-goal delivery-involvement gate (`when_to_involve_user_in_delivery`).
    pub involve_in_delivery: InvolveGate,
}

impl Default for OrchestrationConfig {
    /// The v1 defaults: Interactive, default gates, 3 rounds, cap 3, all NL hooks absent
    /// (built-in/skip), involve-me = always.
    fn default() -> Self {
        Self {
            posture: AutonomyPosture::Interactive,
            harness: Harness::Claude,
            gates: ApprovalGates::default(),
            max_workers: 3,
            max_review_rounds: 3,
            max_goal_rounds: 3,
            branching: None,
            worktree_setup: None,
            assignment_brief: None,
            dev_review: None,
            dev_review_judgment: None,
            goal_review: None,
            goal_review_judgment: None,
            goal_review_feedback: None,
            delivery: None,
            involve_in_plan: InvolveGate::Always,
            involve_in_goal_review: InvolveGate::Always,
            involve_in_delivery: InvolveGate::Always,
        }
    }
}

impl OrchestrationConfig {
    /// A YOLO-posture config (auto-proceed where safe; the hard safety net still holds).
    pub fn yolo() -> Self {
        Self {
            posture: AutonomyPosture::Yolo,
            ..Self::default()
        }
    }

    /// Whether a binary gate pauses for a human: only under an Interactive posture **and** when the
    /// gate is `Ask`. YOLO auto-proceeds at every gate (it never suppresses the hard safety net).
    pub fn gate_pauses(&self, gate: Gate) -> bool {
        matches!(self.posture, AutonomyPosture::Interactive) && matches!(gate, Gate::Ask)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_mirror_v1() {
        let c = OrchestrationConfig::default();
        assert_eq!(c.posture, AutonomyPosture::Interactive);
        assert_eq!(c.gates.dispatch, Gate::Ask);
        assert_eq!(c.gates.merge, Gate::Ask);
        assert_eq!(c.max_workers, 3);
        assert_eq!(c.max_review_rounds, 3);
        assert_eq!(c.max_goal_rounds, 3);
        // Typed emptiness: skip/manual are None, never an empty string the fold tests.
        assert_eq!(c.delivery, None); // None = manual presentation
        assert_eq!(c.goal_review, None); // None = skip goal review
        assert_eq!(c.involve_in_plan, InvolveGate::Always);
        assert_eq!(c.involve_in_goal_review, InvolveGate::Always);
        assert_eq!(c.involve_in_delivery, InvolveGate::Always);
    }

    #[test]
    fn yolo_never_pauses_at_a_binary_gate_interactive_respects_it() {
        let yolo = OrchestrationConfig::yolo();
        // YOLO auto-proceeds at every gate.
        assert!(!yolo.gate_pauses(Gate::Ask));
        assert!(!yolo.gate_pauses(Gate::Auto));
        // Interactive pauses only on an `Ask` gate.
        let inter = OrchestrationConfig::default();
        assert!(inter.gate_pauses(Gate::Ask));
        assert!(!inter.gate_pauses(Gate::Auto));
    }

    #[test]
    fn involve_gate_maps_sentinels_at_the_edge_and_is_pause_safe() {
        assert_eq!(InvolveGate::from_config(""), InvolveGate::Always);
        assert_eq!(InvolveGate::from_config("always"), InvolveGate::Always);
        assert_eq!(InvolveGate::from_config("ALWAYS"), InvolveGate::Always);
        assert_eq!(InvolveGate::from_config("never"), InvolveGate::Never);
        assert!(matches!(
            InvolveGate::from_config("only for schema changes"),
            InvolveGate::Conditional(_)
        ));
        // Pause-safe: only an explicit opt-out proceeds.
        assert!(InvolveGate::Always.pauses());
        assert!(!InvolveGate::Never.pauses());
        assert!(InvolveGate::from_config("when risky").pauses());
    }

    #[test]
    fn a_hook_is_non_blank_by_construction() {
        // Meaningful emptiness is unrepresentable: a blank instruction cannot become a Hook.
        assert_eq!(Hook::new(""), None);
        assert_eq!(Hook::new("   "), None);
        let h = Hook::new("gh pr create").expect("non-blank");
        assert_eq!(h.text(), "gh pr create");
    }
}
