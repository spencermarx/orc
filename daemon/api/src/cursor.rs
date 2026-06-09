//! Per-topic monotonic sequence + resume cursor (§4.4, ADR-011).
//!
//! [`TopicLog`] assigns each appended event a strictly increasing [`Seq`] (starting at 1; [`Seq::ZERO`]
//! means "before any delta"). A client that reconnects with its last cursor resumes with exactly the
//! deltas *after* that cursor — no loss, no duplication. Phase 0 keeps the log in memory; the durable
//! store owns persistence in Phase 2.

use orc_protocol::domain::EventKind;
use orc_protocol::wire::Seq;

/// An append-only, sequence-stamped log for one topic.
#[derive(Debug, Default)]
pub struct TopicLog {
    deltas: Vec<(Seq, EventKind)>,
}

impl TopicLog {
    pub fn new() -> Self {
        Self::default()
    }

    /// Append an event, assigning and returning the next monotonic sequence.
    pub fn append(&mut self, event: EventKind) -> Seq {
        let seq = self.latest().next();
        self.deltas.push((seq, event));
        seq
    }

    /// The most recently assigned sequence ([`Seq::ZERO`] if empty).
    pub fn latest(&self) -> Seq {
        self.deltas.last().map(|(s, _)| *s).unwrap_or(Seq::ZERO)
    }

    /// The deltas strictly after `cursor` — the resume stream for a client at that cursor.
    pub fn since(&self, cursor: Seq) -> impl Iterator<Item = &(Seq, EventKind)> {
        self.deltas.iter().filter(move |(s, _)| *s > cursor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orc_protocol::domain::RunId;

    fn out(n: u32) -> EventKind {
        EventKind::AgentOutput {
            run: RunId::new("r1"),
            chunk: format!("chunk-{n}"),
        }
    }

    #[test]
    fn sequences_are_monotonic_from_one() {
        let mut log = TopicLog::new();
        assert_eq!(log.latest(), Seq::ZERO);
        assert_eq!(log.append(out(1)), Seq(1));
        assert_eq!(log.append(out(2)), Seq(2));
        assert_eq!(log.latest(), Seq(2));
    }

    #[test]
    fn reconnect_resumes_with_no_loss_and_no_duplication() {
        let mut log = TopicLog::new();
        for n in 1..=5 {
            log.append(out(n));
        }
        // A client that saw up to Seq(3) reconnects with cursor 3.
        let resumed: Vec<Seq> = log.since(Seq(3)).map(|(s, _)| *s).collect();
        assert_eq!(
            resumed,
            vec![Seq(4), Seq(5)],
            "exactly the deltas after the cursor"
        );

        // From the start: every delta, once.
        let all: Vec<Seq> = log.since(Seq::ZERO).map(|(s, _)| *s).collect();
        assert_eq!(all, vec![Seq(1), Seq(2), Seq(3), Seq(4), Seq(5)]);

        // Fully caught up: nothing replayed.
        assert_eq!(log.since(Seq(5)).count(), 0);
    }
}
