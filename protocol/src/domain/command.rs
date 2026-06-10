//! Command kinds — what the UI asks the daemon to do.
//!
//! These are the *domain* command payloads; the wire wraps each in a correlated, idempotent
//! envelope (see [`crate::wire`]). Phase 1 adds the agent-control commands (`Launch`, `SendPrompt`,
//! `AnswerPrompt`, `Halt`). Respawn/Reap are **engine effects**, not user commands — `Halt` is the
//! user verb that drives a reap (vocabulary triple: `Halt` → `Reap` → `AgentReaped`).

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::agent::{AgentRole, Harness};
use super::ids::RunId;

/// A typed answer to an agent's permission/question/menu prompt. Mapped to the harness's recorded
/// keystroke grammar by the write path; an answer outside the recorded grammar fails safe to a human.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "answer")]
pub enum PromptAnswer {
    /// Approve a permission request (the safe-affirmative choice).
    Approve,
    /// Deny a permission request.
    Deny,
    /// Select a numbered choice from a menu (0-based).
    Choice { index: u32 },
    /// Provide free-form text in answer to a question.
    Text { text: String },
}

/// A command payload. Internally tagged on `command` → a TS discriminated union.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "command")]
pub enum CommandKind {
    /// A no-op round-trip used to prove idempotent command delivery.
    Ping { nonce: String },
    /// Launch an agent run in an interactive tmux session on the given harness (never `-p`). The
    /// worktree cwd, persona, and minted session id are resolved by the supervisor at launch.
    Launch {
        harness: Harness,
        role: AgentRole,
        /// A human label for the run (Phase 1; the bead/worktree binding arrives with orchestration).
        label: String,
    },
    /// Deliver a prompt to a running agent (readiness-gated bracketed paste + submit).
    SendPrompt { run: RunId, text: String },
    /// Answer a running agent's permission/question/menu prompt with a typed answer.
    AnswerPrompt { run: RunId, answer: PromptAnswer },
    /// Stop a running agent (the user verb that drives an engine `Reap`).
    Halt { run: RunId },
}

/// The unit discriminant of [`CommandKind`], for exhaustiveness checks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
pub enum CommandTag {
    Ping,
    Launch,
    SendPrompt,
    AnswerPrompt,
    Halt,
}

impl CommandKind {
    /// Exhaustive match (no catch-all) — adding a command fails to compile until it is tagged.
    pub const fn tag(&self) -> CommandTag {
        match self {
            CommandKind::Ping { .. } => CommandTag::Ping,
            CommandKind::Launch { .. } => CommandTag::Launch,
            CommandKind::SendPrompt { .. } => CommandTag::SendPrompt,
            CommandKind::AnswerPrompt { .. } => CommandTag::AnswerPrompt,
            CommandKind::Halt { .. } => CommandTag::Halt,
        }
    }
}

impl CommandTag {
    pub const ALL: [CommandTag; 5] = [
        CommandTag::Ping,
        CommandTag::Launch,
        CommandTag::SendPrompt,
        CommandTag::AnswerPrompt,
        CommandTag::Halt,
    ];
}

#[cfg(test)]
mod tests {
    use super::*;

    fn samples() -> Vec<CommandKind> {
        vec![
            CommandKind::Ping {
                nonce: "abc".into(),
            },
            CommandKind::Launch {
                harness: Harness::Claude,
                role: AgentRole::Engineer,
                label: "build §3".into(),
            },
            CommandKind::SendPrompt {
                run: RunId::new("r1"),
                text: "do the thing".into(),
            },
            CommandKind::AnswerPrompt {
                run: RunId::new("r1"),
                answer: PromptAnswer::Approve,
            },
            CommandKind::Halt {
                run: RunId::new("r1"),
            },
        ]
    }

    #[test]
    fn every_command_round_trips_and_tags() {
        let kinds = samples();
        // One sample per discriminant; each tags back distinctly.
        assert_eq!(kinds.len(), CommandTag::ALL.len());
        for c in kinds {
            let json = serde_json::to_string(&c).unwrap();
            assert!(json.contains(r#""command":"#), "tagged: {json}");
            assert_eq!(serde_json::from_str::<CommandKind>(&json).unwrap(), c);
            assert!(CommandTag::ALL.contains(&c.tag()));
        }
    }

    #[test]
    fn prompt_answer_round_trips_and_never_defaults() {
        for a in [
            PromptAnswer::Approve,
            PromptAnswer::Deny,
            PromptAnswer::Choice { index: 2 },
            PromptAnswer::Text {
                text: "blue".into(),
            },
        ] {
            let json = serde_json::to_string(&a).unwrap();
            assert_eq!(serde_json::from_str::<PromptAnswer>(&json).unwrap(), a);
        }
        assert!(serde_json::from_str::<CommandKind>(r#"{"command":"Teleport"}"#).is_err());
        assert!(serde_json::from_str::<PromptAnswer>(r#"{"answer":"Maybe"}"#).is_err());
    }
}
