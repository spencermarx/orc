//! Multi-client fan-out with backpressure (§4.6).
//!
//! Each client gets an independent bounded buffer. [`Hub::broadcast`] uses non-blocking `try_send`,
//! so a slow client whose buffer is full is **throttled** (marked lagged) rather than stalling the
//! others or exhausting server memory. A lagged client recovers by resuming from its last cursor
//! against the durable `activity_log` in `orc-store` — bounded buffers and the resume cursor are two
//! halves of one design.

use std::collections::HashMap;

use orc_protocol::domain::ProjectId;
use orc_protocol::wire::{Delta, Resync, Seq, Topic};
use tokio::sync::mpsc;

/// An opaque per-connection client id.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClientId(pub u64);

struct Client {
    tx: mpsc::Sender<Delta>,
    /// The last sequence successfully buffered for this client, **keyed per `(project, topic)`
    /// pair** — topic seqs are per-(project, topic) in the durable log, so a single scalar cursor
    /// would let two projects' interleaved deltas overwrite each other's resume point (the deployed
    /// bug this change fixes; direct cutover from the scalar).
    cursors: HashMap<(ProjectId, Topic), Seq>,
    /// The `(project, topic)` pairs whose broadcast was dropped on a full buffer, each mapped to the
    /// **resume cursor at the moment of the first drop** (the last seq the client is confident it
    /// received for that pair) — so a `Resync{project, topic, from}` names the actually-dropped pair
    /// and replays from the pre-gap point, not from the post-recovery cursor. Tracked **per pair**
    /// (not a single connection-wide bool — a lossy scalar that any successful send would reset),
    /// consuming the deployed-but-unread lag signal. Drained by [`Hub::take_resyncs`].
    lagged: HashMap<(ProjectId, Topic), Seq>,
}

/// Fans out deltas to all connected clients with per-client bounded buffers.
#[derive(Default)]
pub struct Hub {
    clients: HashMap<u64, Client>,
    next_id: u64,
}

impl Hub {
    pub fn new() -> Self {
        Self::default()
    }

    /// Connect a client with a bounded buffer; returns its id and the receiving half.
    pub fn connect(&mut self, capacity: usize) -> (ClientId, mpsc::Receiver<Delta>) {
        let id = self.next_id;
        self.next_id += 1;
        let (tx, rx) = mpsc::channel(capacity.max(1));
        self.clients.insert(
            id,
            Client {
                tx,
                cursors: HashMap::new(),
                lagged: HashMap::new(),
            },
        );
        (ClientId(id), rx)
    }

    /// Fan a delta out to every client. Closed clients are dropped; full (slow) clients are marked
    /// lagged without blocking anyone else. The per-pair cursor advances on the delta's own
    /// `(project, topic)` space, so two projects never clobber each other's resume point.
    pub fn broadcast(&mut self, delta: Delta) {
        let mut closed = Vec::new();
        let key = (delta.project.clone(), delta.topic.clone());
        for (id, client) in self.clients.iter_mut() {
            match client.tx.try_send(delta.clone()) {
                Ok(()) => {
                    client.cursors.insert(key.clone(), delta.seq);
                }
                Err(mpsc::error::TrySendError::Full(_)) => {
                    // Backpressure: drop for this pair and record the lag at the **pre-gap** cursor
                    // (the last seq the client received for the pair), so a `Resync` replays the gap.
                    // The first drop for a pair sets the resume point; later drops keep it.
                    let from = client.cursors.get(&key).copied().unwrap_or(Seq::ZERO);
                    client.lagged.entry(key.clone()).or_insert(from);
                }
                Err(mpsc::error::TrySendError::Closed(_)) => closed.push(*id),
            }
        }
        for id in closed {
            self.clients.remove(&id);
        }
    }

    /// Whether any `(project, topic)` pair is lagged for this client (the deployed lag signal, now per
    /// pair). A drained client (its lag surfaced as `Resync`) is no longer lagged.
    pub fn is_lagged(&self, id: ClientId) -> bool {
        self.clients
            .get(&id.0)
            .map(|c| !c.lagged.is_empty())
            .unwrap_or(false)
    }

    /// Drain the client's lagged pairs into `Resync` messages (each naming the dropped `(project,
    /// topic)` and the pre-gap `from` cursor to resume from), clearing the lag. The connection task
    /// sends these on the socket once it can write again — Fleet replays from the cursor; AgentStream
    /// surfaces an honest "reconnected" seam (the ephemeral bytes are gone).
    pub fn take_resyncs(&mut self, id: ClientId) -> Vec<Resync> {
        let Some(client) = self.clients.get_mut(&id.0) else {
            return Vec::new();
        };
        client
            .lagged
            .drain()
            .map(|((project, topic), from)| Resync {
                project,
                topic,
                from,
            })
            .collect()
    }

    /// The client's resume cursor for one `(project, topic)` pair (the last seq it buffered there).
    pub fn cursor(&self, id: ClientId, project: &ProjectId, topic: &Topic) -> Option<Seq> {
        self.clients
            .get(&id.0)
            .and_then(|c| c.cursors.get(&(project.clone(), topic.clone())).copied())
    }

    pub fn client_count(&self) -> usize {
        self.clients.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use orc_protocol::domain::{EventKind, RunId};

    fn delta(seq: u32) -> Delta {
        Delta {
            project: ProjectId::new("p1"),
            topic: Topic::Fleet,
            seq: Seq(seq),
            event: EventKind::AgentOutput {
                run: RunId::new("r1"),
                bytes: orc_protocol::domain::TerminalBytes::new(format!("d{seq}")),
            },
            caused_by: None,
        }
    }

    fn drain(rx: &mut mpsc::Receiver<Delta>) -> Vec<Seq> {
        let mut got = Vec::new();
        while let Ok(d) = rx.try_recv() {
            got.push(d.seq);
        }
        got
    }

    #[tokio::test]
    async fn a_slow_client_does_not_stall_the_others() {
        let mut hub = Hub::new();
        // A slow client with a tiny buffer that never reads; a fast client with ample room.
        let (slow, mut slow_rx) = hub.connect(2);
        let (fast, mut fast_rx) = hub.connect(100);

        // Broadcasting must never block, even though `slow` is not reading.
        for n in 1..=10 {
            hub.broadcast(delta(n));
        }

        // The fast client received every delta in order…
        let fast_got = drain(&mut fast_rx);
        assert_eq!(fast_got.len(), 10);
        assert_eq!(fast_got.first(), Some(&Seq(1)));
        assert_eq!(fast_got.last(), Some(&Seq(10)));

        // …while the slow client was throttled to its bounded buffer and flagged lagged.
        let slow_got = drain(&mut slow_rx);
        assert!(
            slow_got.len() <= 2,
            "slow client bounded to its buffer, got {}",
            slow_got.len()
        );
        assert!(
            hub.is_lagged(slow),
            "slow client should be marked lagged for cursor resume"
        );
        assert!(!hub.is_lagged(fast), "fast client keeps up");

        // The lag surfaces as a per-pair `Resync` naming the dropped `(project, topic)` and the
        // pre-gap resume cursor (the last seq the slow client actually buffered, ≤ its buffer size).
        let resyncs = hub.take_resyncs(slow);
        assert_eq!(resyncs.len(), 1, "one dropped (project, topic) pair");
        let r = &resyncs[0];
        assert_eq!(r.project, ProjectId::new("p1"));
        assert_eq!(r.topic, Topic::Fleet);
        assert!(r.from.value() <= 2, "resume from the pre-gap cursor");
        // Draining clears the lag; the fast client had nothing to resync.
        assert!(!hub.is_lagged(slow), "drained → no longer lagged");
        assert!(hub.take_resyncs(fast).is_empty());
    }

    #[tokio::test]
    async fn closed_clients_are_reaped() {
        let mut hub = Hub::new();
        let (_id, rx) = hub.connect(4);
        drop(rx); // client disconnects
        hub.broadcast(delta(1));
        assert_eq!(hub.client_count(), 0);
    }
}
