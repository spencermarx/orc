//! Command kinds — what the UI asks the daemon to do (skeleton-level; expanded in later phases).
//!
//! These are the *domain* command payloads; the wire wraps each in a correlated, idempotent
//! envelope (see [`crate::wire`]). Phase 0 ships only what the walking skeleton needs.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

/// A command payload. Internally tagged on `command` → a TS discriminated union.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "command")]
pub enum CommandKind {
    /// A no-op round-trip used by the walking skeleton to prove idempotent command delivery.
    Ping { nonce: String },
    /// Launch a `fake-agent` in a tmux pane and begin streaming its output (skeleton only).
    LaunchFakeAgent { label: String },
}

/// The unit discriminant of [`CommandKind`], for exhaustiveness checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum CommandTag {
    Ping,
    LaunchFakeAgent,
}

impl CommandKind {
    /// Exhaustive match (no catch-all) — adding a command fails to compile until it is tagged.
    pub const fn tag(&self) -> CommandTag {
        match self {
            CommandKind::Ping { .. } => CommandTag::Ping,
            CommandKind::LaunchFakeAgent { .. } => CommandTag::LaunchFakeAgent,
        }
    }
}

impl CommandTag {
    pub const ALL: [CommandTag; 2] = [CommandTag::Ping, CommandTag::LaunchFakeAgent];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ping_round_trips() {
        let c = CommandKind::Ping {
            nonce: "abc".into(),
        };
        let json = serde_json::to_string(&c).unwrap();
        assert!(json.contains(r#""command":"Ping""#));
        assert_eq!(serde_json::from_str::<CommandKind>(&json).unwrap(), c);
        assert_eq!(c.tag(), CommandTag::Ping);
    }
}
