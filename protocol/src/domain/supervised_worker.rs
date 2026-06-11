//! The **parametric supervised-worker protocol** (ADR-004) and the **domain-signal channel** that
//! produces it.
//!
//! The supervision protocol between an engineer and its captain is the *same definition* as the one
//! between a captain and its project — modeled once via the tier-agnostic [`WorkerSignal`] /
//! [`SupervisorDirective`] unions, and instantiated per [`SupervisionTier`] by binding the two
//! roles. A change to the protocol applies to both tiers from this single source (no shotgun
//! surgery).
//!
//! [`DomainSignal`] is the **one** typed union an agent emits over the structured channel (distinct
//! from liveness): the worker arm (this protocol's upward signals) and the reviewer-verdict arm.
//! Its serde shape **is** the marker line recorded from the real CLI (the spike recording committed
//! in `harness/cassettes/claude.json`): `{"type":"worker_signal","signal":…}` /
//! `{"type":"reviewer_verdict","verdict":…}` — one parser dispatches on the `type` tag, and a
//! future signal is one new arm caught exhaustively everywhere.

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

/// What a [`WorkerSignal::Found`] discovery is — it steers the orchestrator's response: out-of-scope
/// work becomes a new bead (and escalates); a plan issue re-enters the Plan phase (PLAN_INVALIDATED).
/// The *kind* is typed so the engine routes structurally — it never parses the prose `detail`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum FoundKind {
    /// Work outside this assignment's scope (→ `CreateBead` for it, then escalate).
    OutOfScope,
    /// The plan is invalidated by new information (→ `EmitCondition(PLAN_INVALIDATED)` + re-enter Plan).
    PlanIssue,
}

impl FoundKind {
    pub const ALL: [FoundKind; 2] = [FoundKind::OutOfScope, FoundKind::PlanIssue];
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
    /// Discovered something outside the current assignment's scope: out-of-scope work, or a plan issue.
    /// The typed `kind` is routed structurally; `detail` is opaque prose the engine never parses.
    Found { kind: FoundKind, detail: String },
}

/// The unit discriminant of [`WorkerSignal`], for exhaustiveness checks (mirrors `CommandTag`/`EventTag`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum WorkerSignalTag {
    Working,
    NeedsReview,
    Question,
    Blocked,
    Completed,
    Found,
}

impl WorkerSignal {
    /// Exhaustive match (no catch-all) — adding a signal fails to compile until it is tagged.
    pub const fn tag(&self) -> WorkerSignalTag {
        match self {
            WorkerSignal::Working => WorkerSignalTag::Working,
            WorkerSignal::NeedsReview => WorkerSignalTag::NeedsReview,
            WorkerSignal::Question { .. } => WorkerSignalTag::Question,
            WorkerSignal::Blocked { .. } => WorkerSignalTag::Blocked,
            WorkerSignal::Completed => WorkerSignalTag::Completed,
            WorkerSignal::Found { .. } => WorkerSignalTag::Found,
        }
    }
}

impl WorkerSignalTag {
    pub const ALL: [WorkerSignalTag; 6] = [
        WorkerSignalTag::Working,
        WorkerSignalTag::NeedsReview,
        WorkerSignalTag::Question,
        WorkerSignalTag::Blocked,
        WorkerSignalTag::Completed,
        WorkerSignalTag::Found,
    ];
}

/// A reviewer's structured verdict — the reviewer **reports**, the orchestrator (the engine fold)
/// **decides** the mechanical outcome (ff-merge / feedback / escalation). Serializable as the
/// **marker payload** of the domain-signal channel (the shape frozen from the real-CLI spike
/// recording: `{"verdict":"Approved"}` / `{"verdict":"ChangesRequested","feedback":…}`); it does
/// **not** enter `EventKind` or the WS wire — only the folded consequences are recorded there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "verdict")]
pub enum ReviewVerdict {
    /// The work passes review.
    Approved,
    /// Changes are requested; the feedback is delivered down-channel to the worker.
    ChangesRequested { feedback: String },
}

/// The unit discriminant of [`ReviewVerdict`], for exhaustiveness checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum ReviewVerdictTag {
    Approved,
    ChangesRequested,
}

impl ReviewVerdict {
    /// Exhaustive match (no catch-all) — adding a verdict fails to compile until it is tagged.
    pub const fn tag(&self) -> ReviewVerdictTag {
        match self {
            ReviewVerdict::Approved => ReviewVerdictTag::Approved,
            ReviewVerdict::ChangesRequested { .. } => ReviewVerdictTag::ChangesRequested,
        }
    }
}

impl ReviewVerdictTag {
    pub const ALL: [ReviewVerdictTag; 2] = [
        ReviewVerdictTag::Approved,
        ReviewVerdictTag::ChangesRequested,
    ];
}

/// The **one domain-signal union** — every signal an agent emits over the structured channel,
/// distinct from liveness. Serde-tagged on `type` so a serialized value **is** the recorded marker
/// line: the worker arm keeps the deployed `{"type":"worker_signal",…}` envelope byte-for-byte
/// (incl. `Found` — discovery rides this arm; there is **no** separate scout channel), and the
/// reviewer arm is the spike-recorded `{"type":"reviewer_verdict",…}`. One `observe_domain_signal`
/// parser dispatches on the tag — no per-signal sibling pipelines, no marker→internal mapping layer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type")]
pub enum DomainSignal {
    /// A worker's upward protocol signal (both tiers; `Found` rides here).
    #[serde(rename = "worker_signal")]
    Worker(WorkerSignal),
    /// A reviewer's structured verdict (dev review on a bead; goal review on a goal).
    #[serde(rename = "reviewer_verdict")]
    ReviewerVerdict(ReviewVerdict),
}

/// The unit discriminant of [`DomainSignal`], for exhaustiveness checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum DomainSignalTag {
    Worker,
    ReviewerVerdict,
}

impl DomainSignal {
    /// Exhaustive match (no catch-all) — adding a signal arm fails to compile until it is tagged.
    pub const fn tag(&self) -> DomainSignalTag {
        match self {
            DomainSignal::Worker(_) => DomainSignalTag::Worker,
            DomainSignal::ReviewerVerdict(_) => DomainSignalTag::ReviewerVerdict,
        }
    }
}

impl DomainSignalTag {
    pub const ALL: [DomainSignalTag; 2] =
        [DomainSignalTag::Worker, DomainSignalTag::ReviewerVerdict];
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

    #[test]
    fn every_signal_round_trips_and_tags() {
        // One sample per discriminant; each tags back distinctly (mirrors the Command/Event pattern).
        let samples = [
            WorkerSignal::Working,
            WorkerSignal::NeedsReview,
            WorkerSignal::Question {
                text: "which db?".into(),
            },
            WorkerSignal::Blocked {
                reason: "waiting on the schema".into(),
            },
            WorkerSignal::Completed,
            WorkerSignal::Found {
                kind: FoundKind::OutOfScope,
                detail: "the auth module also needs migrating".into(),
            },
        ];
        assert_eq!(samples.len(), WorkerSignalTag::ALL.len());
        for s in samples {
            let json = serde_json::to_string(&s).unwrap();
            assert!(json.contains(r#""signal":"#), "tagged: {json}");
            assert_eq!(serde_json::from_str::<WorkerSignal>(&json).unwrap(), s);
            assert!(WorkerSignalTag::ALL.contains(&s.tag()));
        }
    }

    #[test]
    fn domain_signal_serde_is_the_recorded_marker_shape() {
        // The union's serde shape IS the marker line: the worker arm keeps the deployed
        // `{"type":"worker_signal",…}` envelope byte-for-byte…
        let worker = DomainSignal::Worker(WorkerSignal::NeedsReview);
        assert_eq!(
            serde_json::to_string(&worker).unwrap(),
            r#"{"type":"worker_signal","signal":"NeedsReview"}"#
        );
        // …and the reviewer arm is exactly the spike-recorded shape (see
        // openspec/changes/wire-agent-domain-signals/spike-recording.md + cassettes/claude.json).
        let approved = DomainSignal::ReviewerVerdict(ReviewVerdict::Approved);
        assert_eq!(
            serde_json::to_string(&approved).unwrap(),
            r#"{"type":"reviewer_verdict","verdict":"Approved"}"#
        );
        let changes = DomainSignal::ReviewerVerdict(ReviewVerdict::ChangesRequested {
            feedback: "add tests".into(),
        });
        assert_eq!(
            serde_json::to_string(&changes).unwrap(),
            r#"{"type":"reviewer_verdict","verdict":"ChangesRequested","feedback":"add tests"}"#
        );
    }

    #[test]
    fn every_domain_signal_round_trips_and_tags() {
        let samples = [
            DomainSignal::Worker(WorkerSignal::Found {
                kind: FoundKind::OutOfScope,
                detail: "auth too".into(),
            }),
            DomainSignal::ReviewerVerdict(ReviewVerdict::ChangesRequested {
                feedback: "handle b == 0".into(),
            }),
        ];
        assert_eq!(samples.len(), DomainSignalTag::ALL.len());
        for s in samples {
            let json = serde_json::to_string(&s).unwrap();
            assert!(json.contains(r#""type":"#), "tagged: {json}");
            assert_eq!(serde_json::from_str::<DomainSignal>(&json).unwrap(), s);
            assert!(DomainSignalTag::ALL.contains(&s.tag()));
        }
        for v in [
            ReviewVerdict::Approved,
            ReviewVerdict::ChangesRequested {
                feedback: "x".into(),
            },
        ] {
            let json = serde_json::to_string(&v).unwrap();
            assert_eq!(serde_json::from_str::<ReviewVerdict>(&json).unwrap(), v);
            assert!(ReviewVerdictTag::ALL.contains(&v.tag()));
        }
        // An unknown type/verdict is rejected, never silently defaulted.
        assert!(serde_json::from_str::<DomainSignal>(r#"{"type":"telepathy"}"#).is_err());
        assert!(serde_json::from_str::<ReviewVerdict>(r#"{"verdict":"Maybe"}"#).is_err());
        // A liveness transcript line is NOT a domain signal (the channels never collide).
        assert!(
            serde_json::from_str::<DomainSignal>(r#"{"type":"assistant","text":"x"}"#).is_err()
        );
        assert!(serde_json::from_str::<DomainSignal>(r#"{"type":"stop"}"#).is_err());
    }

    #[test]
    fn the_recorded_spike_lines_parse_as_the_union() {
        // The two marker lines recorded verbatim from the real Claude CLI (the spike) parse as the
        // union — the schema was frozen FROM the recording, so this can never drift silently.
        let approved = r#"{"type":"reviewer_verdict","verdict":"Approved"}"#;
        assert_eq!(
            serde_json::from_str::<DomainSignal>(approved).unwrap(),
            DomainSignal::ReviewerVerdict(ReviewVerdict::Approved)
        );
        let changes = r#"{"type":"reviewer_verdict","verdict":"ChangesRequested","feedback":"1) div() does not handle division by zero — either guard b == 0 with a clear ValueError/documented behavior or document that ZeroDivisionError propagates. 2) No tests — add tests for div() covering normal division, negative/float inputs, and the b == 0 case."}"#;
        match serde_json::from_str::<DomainSignal>(changes).unwrap() {
            DomainSignal::ReviewerVerdict(ReviewVerdict::ChangesRequested { feedback }) => {
                assert!(feedback.contains("division by zero"));
            }
            other => panic!("expected ChangesRequested, got {other:?}"),
        }
    }

    #[test]
    fn found_kind_round_trips_and_never_defaults() {
        for kind in FoundKind::ALL {
            let mid = WorkerSignal::Found {
                kind,
                detail: "x".into(),
            };
            let json = serde_json::to_string(&mid).unwrap();
            assert_eq!(serde_json::from_str::<WorkerSignal>(&json).unwrap(), mid);
        }
        // Unknown discriminants are rejected, never silently defaulted.
        assert!(serde_json::from_str::<WorkerSignal>(r#"{"signal":"Teleport"}"#).is_err());
        assert!(serde_json::from_str::<FoundKind>(r#""Whatever""#).is_err());
    }
}
