//! The **parametric supervised-worker protocol** (ADR-004).
//!
//! The supervision protocol between an engineer and its captain is the *same definition* as the one
//! between a captain and its project — modeled once via the tier-agnostic [`WorkerSignal`] /
//! [`SupervisorDirective`] unions, and instantiated per [`SupervisionTier`] by binding the two
//! roles. A change to the protocol applies to both tiers from this single source (no shotgun
//! surgery).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::agent::AgentRole;

/// Which tier of the recursion a supervised-worker relationship sits at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum SupervisionTier {
    /// An engineer supervised by its captain.
    EngineerUnderCaptain,
    /// A captain supervised by its project orchestrator.
    CaptainUnderProject,
}

impl SupervisionTier {
    pub const ALL: [SupervisionTier; 2] = [
        SupervisionTier::EngineerUnderCaptain,
        SupervisionTier::CaptainUnderProject,
    ];
}

/// A message from a worker up to its supervisor. **One definition, used by every tier.**
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "signal")]
pub enum WorkerSignal {
    /// Actively making progress.
    Working,
    /// Ready for review.
    NeedsReview,
    /// Cannot proceed without an answer.
    Question { text: String },
    /// Blocked on a dependency or decision.
    Blocked { reason: String },
    /// The assignment is complete.
    Completed,
}

/// A directive from a supervisor down to its worker. **One definition, used by every tier.**
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "directive")]
pub enum SupervisorDirective {
    /// Begin work on an assignment.
    Dispatch { assignment: String },
    /// Answer a worker's question.
    ProvideAnswer { answer: String },
    /// Accept the work under review.
    ApproveReview,
    /// Return the work with feedback (bounded by the review-round limit before escalation).
    RequestChanges { feedback: String },
    /// Stop the worker.
    Halt,
}

/// A supervised-worker relationship: the same protocol, with the two roles bound for a tier.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct SupervisedWorker {
    pub tier: SupervisionTier,
    pub supervisor: AgentRole,
    pub worker: AgentRole,
}

/// Instantiate the protocol for a tier — the single definition, with roles bound per tier.
pub const fn supervised_worker_for(tier: SupervisionTier) -> SupervisedWorker {
    let (supervisor, worker) = match tier {
        SupervisionTier::EngineerUnderCaptain => (AgentRole::Captain, AgentRole::Engineer),
        SupervisionTier::CaptainUnderProject => (AgentRole::ProjectOrc, AgentRole::Captain),
    };
    SupervisedWorker {
        tier,
        supervisor,
        worker,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_protocol_two_tiers() {
        // The same tier-agnostic protocol messages serve both tiers — only the bound roles differ.
        let eng = supervised_worker_for(SupervisionTier::EngineerUnderCaptain);
        let cap = supervised_worker_for(SupervisionTier::CaptainUnderProject);

        assert_eq!(eng.supervisor, AgentRole::Captain);
        assert_eq!(eng.worker, AgentRole::Engineer);
        assert_eq!(cap.supervisor, AgentRole::ProjectOrc);
        assert_eq!(cap.worker, AgentRole::Captain);

        // A single directive/signal value is valid at *every* tier — proving one definition. If the
        // protocol changed (a variant added/removed), this exercise would change for both tiers at
        // once, from the single union above.
        let directive = SupervisorDirective::RequestChanges {
            feedback: "tighten the types".into(),
        };
        let signal = WorkerSignal::NeedsReview;
        for tier in SupervisionTier::ALL {
            let w = supervised_worker_for(tier);
            // The same protocol messages apply regardless of tier.
            assert!(matches!(
                directive,
                SupervisorDirective::RequestChanges { .. }
            ));
            assert!(matches!(signal, WorkerSignal::NeedsReview));
            assert_ne!(w.supervisor, w.worker);
        }
    }

    #[test]
    fn protocol_messages_round_trip() {
        let d = SupervisorDirective::Dispatch {
            assignment: "implement §3".into(),
        };
        let json = serde_json::to_string(&d).unwrap();
        assert!(json.contains(r#""directive":"Dispatch""#));
        assert_eq!(
            serde_json::from_str::<SupervisorDirective>(&json).unwrap(),
            d
        );

        let s = WorkerSignal::Question {
            text: "which adapter?".into(),
        };
        let json = serde_json::to_string(&s).unwrap();
        assert!(json.contains(r#""signal":"Question""#));
        assert_eq!(serde_json::from_str::<WorkerSignal>(&json).unwrap(), s);
    }
}
