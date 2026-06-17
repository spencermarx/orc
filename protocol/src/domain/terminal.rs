//! `TerminalBytes` — a branded raw-terminal-byte payload for the live agent stream.
//!
//! The agent's streamed output is the **raw `pipe-pane` byte tail**: SGR/CSI escape sequences and
//! alt-screen transitions intact, meant to be rendered through a VT parser (never printed verbatim).
//! That meaning is distinct from a normalized capture string, so it carries a **distinct brand**
//! rather than a bare `String` — the rename forces every consumer to acknowledge the new semantics
//! at the wire drift gate.
//!
//! It is **valid UTF-8 by construction**: the supervisor's incremental tail only ever advances its
//! byte offset to the last valid UTF-8 boundary and carries the partial remainder forward, so every
//! emitted chunk decodes cleanly. The newtype wraps `String` (not `Vec<u8>`) to make that invariant
//! structural and to serialize transparently as a TS `string`. Authored **without** the `branded_id!`
//! macro, whose `Hash`/`Ord`/`From<&str>` id semantics do not fit a byte payload.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// Raw terminal output bytes (incl. SGR/CSI escape sequences) — render through a VT parser, never
/// printed verbatim. Valid UTF-8 by construction (the supervisor tail splits on UTF-8 boundaries).
/// Serializes transparently as the inner string (a TS `string`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
pub struct TerminalBytes(pub String);

impl TerminalBytes {
    /// Wrap an already-valid-UTF-8 chunk (the supervisor tail guarantees the boundary).
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    /// Decode a raw byte slice that is known to end on a UTF-8 boundary. Any malformed sequence is
    /// replaced (a defensive backstop — the tail's carry buffer makes truncation at a boundary the
    /// normal path, so replacement should not occur in practice).
    pub fn from_utf8_lossy(bytes: &[u8]) -> Self {
        Self(String::from_utf8_lossy(bytes).into_owned())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}
