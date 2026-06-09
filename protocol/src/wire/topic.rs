//! Subscription topics and the per-topic monotonic sequence (the resume cursor).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::domain::RunId;

/// A per-topic monotonic sequence number that doubles as a **resume cursor** (ADR-011).
///
/// A `u32` (a clean TS `number`, no `bigint` precision hazard) — a per-session, per-topic counter;
/// the durable store owns persistence/reset across daemon restarts (Phase 2).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
pub struct Seq(pub u32);

impl Seq {
    /// The cursor before any delta has been delivered.
    pub const ZERO: Seq = Seq(0);

    /// The next sequence after this one.
    pub const fn next(self) -> Seq {
        Seq(self.0 + 1)
    }

    pub const fn value(self) -> u32 {
        self.0
    }
}

/// A subscribable topic. Internally tagged → a TS discriminated union narrowing on `topic`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[serde(tag = "topic")]
pub enum Topic {
    /// Fleet-level deltas (agents appearing/leaving, run-state changes).
    Fleet,
    /// One agent's streamed pane output.
    AgentStream { run: RunId },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seq_is_monotonic() {
        assert_eq!(Seq::ZERO.next(), Seq(1));
        assert!(Seq(1) < Seq(2));
    }

    #[test]
    fn topic_round_trips() {
        let t = Topic::AgentStream {
            run: RunId::new("r1"),
        };
        let json = serde_json::to_string(&t).unwrap();
        assert!(json.contains(r#""topic":"AgentStream""#));
        assert_eq!(serde_json::from_str::<Topic>(&json).unwrap(), t);
    }
}
