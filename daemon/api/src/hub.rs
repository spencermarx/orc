//! Multi-client fan-out with backpressure (§4.6).
//!
//! Each client gets an independent bounded buffer. [`Hub::broadcast`] uses non-blocking `try_send`,
//! so a slow client whose buffer is full is **throttled** (marked lagged) rather than stalling the
//! others or exhausting server memory. A lagged client recovers by resuming from its last cursor
//! against the durable `activity_log` in `orc-store` — bounded buffers and the resume cursor are two
//! halves of one design.

use std::collections::HashMap;

use orc_protocol::domain::ProjectId;
use orc_protocol::wire::{Delta, Seq, Topic};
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
    /// Set when a `try_send` overflows the bounded buffer; cleared on resume.
    lagged: bool,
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
                lagged: false,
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
                    client.lagged = false;
                }
                Err(mpsc::error::TrySendError::Full(_)) => {
                    // Backpressure: throttle this client; it will resume from its per-pair cursor.
                    client.lagged = true;
                }
                Err(mpsc::error::TrySendError::Closed(_)) => closed.push(*id),
            }
        }
        for id in closed {
            self.clients.remove(&id);
        }
    }

    pub fn is_lagged(&self, id: ClientId) -> bool {
        self.clients.get(&id.0).map(|c| c.lagged).unwrap_or(false)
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
                chunk: format!("d{seq}"),
            },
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
