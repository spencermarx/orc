//! The **control-plane configuration** the orchestration fold *routes* but **never parses** (the v1
//! "config is natural-language hooks interpreted by agents" invariant).
//!
//! Every NL field is an opaque [`Hook`] — the engine only decides *when* it fires and *who* receives
//! it; the agent interprets the semantics. The deterministic knobs (the binary approval [`Gate`]s, the
//! per-project [`AutonomyPosture`], the bounded review-round limits) are the only typed mechanics. The
//! string→typed mapping for gates happens at the edge (config load), so the **fold itself never parses
//! a string**.
//!
//! Defaults mirror v1 (`v1-2-domain-config.md` §3): dispatch=ask, review=auto, merge=ask; review
//! rounds = 3; involve-me empty = "always".

use orc_protocol::domain::{AutonomyPosture, Harness};

/// An opaque natural-language hook — routed to an agent verbatim, **never parsed** by the engine.
/// Empty means "use the field's documented default" (skip / built-in), per the resolution rules.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Hook(pub String);

impl Hook {
    /// An empty hook (the default — "skip" / "use built-in").
    pub fn none() -> Self {
        Hook(String::new())
    }

    /// Build from any string-like (trims to decide emptiness, keeps the raw text for routing).
    pub fn new(s: impl Into<String>) -> Self {
        Hook(s.into())
    }

    /// Whether the hook carries instructions (a non-blank string). Empty = use the default.
    pub fn is_set(&self) -> bool {
        !self.0.trim().is_empty()
    }

    /// The raw text to route to the agent (verbatim — the engine never interprets it).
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

/// The two binary gates wrapping the dispatch and merge transitions (`[approval]` in v1). The review
/// gate (`ask_before_reviewing`, default auto) governs whether spawning a reviewer pauses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApprovalGates {
    pub dispatch: Gate,
    pub review: Gate,
    pub merge: Gate,
}

impl Default for ApprovalGates {
    /// v1 defaults: dispatch=ask, review=auto, merge=ask.
    fn default() -> Self {
        Self {
            dispatch: Gate::Ask,
            review: Gate::Auto,
            merge: Gate::Ask,
        }
    }
}

/// A per-goal "involve me" gate (`when_to_involve_user_in_{plan,delivery}`). The string→enum mapping
/// is done at config load (recognizing the documented `always`/`never` sentinels) so the **fold never
/// parses**; a free-form NL condition is carried as [`InvolveGate::Conditional`] and treated
/// pause-safe (the agent would evaluate the condition; until then the engine surfaces for review).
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
            _ => InvolveGate::Conditional(Hook::new(s)),
        }
    }

    /// Whether this gate pauses for the user at its lifecycle moment. A free-form condition is
    /// pause-safe (surface for review rather than silently proceed — the hard-safety-net philosophy).
    pub fn pauses(&self) -> bool {
        !matches!(self, InvolveGate::Never)
    }
}

/// The resolved orchestration configuration for a project — the NL hooks (routed, never parsed) plus
/// the deterministic mechanics (posture, gates, bounded rounds). Seeded by the shell from the
/// project's resolved `.orc/config` (`{project}/.orc/config` > local > global); the fold treats it as
/// data. Per-goal involvement (`involve_in_plan`) is evaluated per goal at the plan moment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrchestrationConfig {
    /// YOLO (auto-proceed where safe) vs Interactive (confirm at gates). The hard safety net is
    /// non-bypassable under either.
    pub posture: AutonomyPosture,
    /// The agent CLI launched for this project's workers (`[defaults] agent_cmd`; v1 prefers Claude).
    pub harness: Harness,
    /// The binary approval gates.
    pub gates: ApprovalGates,
    /// Max dev-review rounds before escalation (`[review.dev] max_rounds`, default 3).
    pub max_review_rounds: u32,
    /// Max goal-review rounds before escalation (`[review.goal] max_rounds`, default 3).
    pub max_goal_rounds: u32,
    /// Branch-naming guidance (`[branching] strategy`) — routed at goal creation.
    pub branching: Hook,
    /// Worktree bootstrap (`[worktree] setup_instructions`) — routed as the engineer's FIRST action.
    pub worktree_setup: Hook,
    /// Universal assignment-brief addendum (`[dispatch.goal] assignment_instructions`).
    pub assignment_brief: Hook,
    /// How to review a bead (`[review.dev] review_instructions`) — routed to the reviewer. Always-on.
    pub dev_review: Hook,
    /// How to review the whole goal (`[review.goal] review_instructions`) — **empty = skip** goal review.
    pub goal_review: Hook,
    /// The delivery pipeline (`[delivery.goal] on_completion_instructions`) — **empty = manual** branch
    /// presentation.
    pub delivery: Hook,
    /// Per-goal plan-involvement gate (`when_to_involve_user_in_plan`).
    pub involve_in_plan: InvolveGate,
    /// Per-goal delivery-involvement gate (`when_to_involve_user_in_delivery`).
    pub involve_in_delivery: InvolveGate,
}

impl Default for OrchestrationConfig {
    /// The v1 defaults: Interactive, default gates, 3 rounds, all NL hooks empty (built-in/skip),
    /// involve-me = always.
    fn default() -> Self {
        Self {
            posture: AutonomyPosture::Interactive,
            harness: Harness::Claude,
            gates: ApprovalGates::default(),
            max_review_rounds: 3,
            max_goal_rounds: 3,
            branching: Hook::none(),
            worktree_setup: Hook::none(),
            assignment_brief: Hook::none(),
            dev_review: Hook::none(),
            goal_review: Hook::none(),
            delivery: Hook::none(),
            involve_in_plan: InvolveGate::Always,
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
        assert_eq!(c.gates.review, Gate::Auto);
        assert_eq!(c.gates.merge, Gate::Ask);
        assert_eq!(c.max_review_rounds, 3);
        assert_eq!(c.max_goal_rounds, 3);
        assert!(!c.delivery.is_set()); // empty = manual presentation
        assert!(!c.goal_review.is_set()); // empty = skip goal review
        assert_eq!(c.involve_in_plan, InvolveGate::Always);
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
    fn hook_emptiness_is_blank_aware() {
        assert!(!Hook::none().is_set());
        assert!(!Hook::new("   ").is_set());
        assert!(Hook::new("gh pr create").is_set());
        assert_eq!(Hook::new("push then PR").text(), "push then PR");
    }
}
