//! `orc-cassette` — the **record-from-real** fidelity format (the VCR/cassette pattern).
//!
//! A [`Cassette`] is the real observable behavior of one harness *at the pane boundary*, recorded
//! from the real CLI: the ready frame, working/spinner frames, the awaiting prompts with their answer
//! grammar, and (for structured harnesses) the transcript/hook profile. `fake-agent` **replays** a
//! cassette deterministically for CI; the gated real-CLI lane re-records and diffs against the
//! committed cassette so the adapter and `fake-agent` cannot drift from reality.
//!
//! This is the single substitution the classicist doctrine permits — the agent's nondeterministic
//! output — handled by record → replay → verify. We never hand-author a cassette to *stand in* for a
//! real recording: [`Provenance::recorded_from_real_cli`] marks genuine recordings, and a harness
//! with no recording is **not yet supported** (never stubbed).

use std::path::Path;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

// Re-export the domain types a cassette is expressed in, so replay consumers (fake-agent) and
// adapters depend only on `orc-cassette` for the full cassette vocabulary.
pub use orc_protocol::domain::{AwaitingDetail, AwaitingKind, Harness, MenuOption, PromptAnswer};

/// The current cassette schema version.
pub const SCHEMA: u32 = 1;

/// The recorded real-CLI behavior of one harness, replayable by `fake-agent` and verifiable against
/// the real CLI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Cassette {
    pub harness: Harness,
    pub schema: u32,
    pub provenance: Provenance,
    /// The frame shown when the agent is idle and ready for input (the prompt box).
    pub ready: Frame,
    /// Working/spinner/counter frames — the churn the observation layer must normalize.
    pub working: Vec<Frame>,
    /// The awaiting prompts (permission / question / menu), each with its answer grammar.
    pub prompts: Vec<PromptCassette>,
    /// The structured-observation profile (transcript JSONL + hook events), where the harness emits
    /// one (Claude). `None` for capture-only harnesses.
    pub structured: Option<StructuredProfile>,
}

/// How a cassette was produced — the honesty marker that keeps "recorded from real" non-negotiable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Provenance {
    /// `true` only for a genuine recording captured from the real CLI (or the real `fake-agent`
    /// binary, whose behavior *is* its own source of truth). Never set for a hand-authored guess.
    pub recorded_from_real_cli: bool,
    /// A free-form note (the recording environment: tmux/CLI versions, coverage caveats).
    pub note: String,
}

/// One observable state of the pane: what produces it (for replay) and how it is recognized (for the
/// adapter's signature matching).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Frame {
    /// The text `fake-agent` prints to reproduce this frame on replay.
    pub render: String,
    /// A stable substring that identifies this state in a normalized `capture_pane` frame. Sourced
    /// from the recording, never hand-authored independently of `render`.
    pub signature: String,
}

/// A recorded awaiting prompt plus the grammar that answers it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PromptCassette {
    pub kind: AwaitingKind,
    /// The prompt as rendered, and the substring that signals "awaiting input" of this kind.
    pub frame: Frame,
    /// The answer→keystrokes grammar, recorded from the real CLI's prompt.
    pub grammar: Vec<GrammarRule>,
    /// The recorded **option grammar** for a `Menu` prompt — the enumerated `{index, label}` options
    /// extracted from the real menu frame, symmetric with the answer grammar (the `index` is what
    /// [`PromptAnswer::Choice`] injects). Empty for non-menu prompts; an empty list on a `Menu`
    /// prompt is the honest "unsegmentable" case that [`Self::detail`] fails safe to `Unknown`.
    #[serde(default)]
    pub options: Vec<MenuOption>,
}

impl PromptCassette {
    /// The grammar rule for a typed answer, if the recorded grammar covers it.
    pub fn rule_for(&self, answer: &PromptAnswer) -> Option<&GrammarRule> {
        self.grammar.iter().find(|r| r.matches(answer))
    }

    /// The option-bearing [`AwaitingDetail`] this prompt observes. A `Menu` with recorded options
    /// yields `Menu{options}`; a `Menu` whose options could not be segmented **fails safe to
    /// `Unknown`** (→ human, raw pane) — never a fabricated option or a free-text box. The other
    /// kinds map one-to-one.
    pub fn detail(&self) -> AwaitingDetail {
        match self.kind {
            AwaitingKind::Permission => AwaitingDetail::Permission,
            AwaitingKind::Question => AwaitingDetail::Question,
            AwaitingKind::Unknown => AwaitingDetail::Unknown,
            AwaitingKind::Menu => {
                if self.options.is_empty() {
                    AwaitingDetail::Unknown
                } else {
                    AwaitingDetail::Menu {
                        options: self.options.clone(),
                    }
                }
            }
        }
    }
}

/// One recorded answer: the typed decision, the keystrokes that express it, and the resulting
/// pane signature that verifies it took effect.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GrammarRule {
    pub answer: PromptAnswer,
    /// The keystrokes to send (literal text like `"y"` or key-names like `"Down"`, `"Enter"`),
    /// applied in order. Submission is always an explicit, separate key — never bundled.
    pub keys: Vec<String>,
    /// A substring proving the answer was accepted (verified after the fact). Empty if the recording
    /// captured no distinct post-answer frame.
    pub resolved_signature: String,
}

impl GrammarRule {
    /// Whether this rule answers the given decision. `Choice`/`Text` match by discriminant; the
    /// concrete index/text is supplied by the caller's answer, not the recorded exemplar.
    pub fn matches(&self, answer: &PromptAnswer) -> bool {
        matches!(
            (&self.answer, answer),
            (PromptAnswer::Approve, PromptAnswer::Approve)
                | (PromptAnswer::Deny, PromptAnswer::Deny)
                | (PromptAnswer::Choice { .. }, PromptAnswer::Choice { .. })
                | (PromptAnswer::Text { .. }, PromptAnswer::Text { .. })
        )
    }
}

/// Segment the enumerated options of a menu from a captured frame — one option per line of the form
/// `N. label` or `N) label`, optionally preceded by a selection glyph (`❯`/`●`/`>`/`*`). The displayed
/// `N` is 1-based; the returned [`MenuOption::index`] is **0-based** to pair with the deployed
/// [`PromptAnswer::Choice`]. Non-matching lines are ignored. This **extracts from the recorded frame**
/// (recorded-from-real) — it never invents an option, so a frame the parser cannot segment yields an
/// empty list (the caller fails safe to `Unknown`).
pub fn parse_menu_options(frame: &str) -> Vec<MenuOption> {
    let mut options = Vec::new();
    for line in frame.lines() {
        // Strip leading whitespace, then an optional single selection glyph, then whitespace again.
        let body = line.trim_start();
        let body = body
            .strip_prefix('❯')
            .or_else(|| body.strip_prefix('●'))
            .or_else(|| body.strip_prefix('>'))
            .or_else(|| body.strip_prefix('*'))
            .unwrap_or(body)
            .trim_start();
        let digits: String = body.chars().take_while(|c| c.is_ascii_digit()).collect();
        if digits.is_empty() {
            continue;
        }
        let rest = &body[digits.len()..];
        let label = match rest.strip_prefix('.').or_else(|| rest.strip_prefix(')')) {
            Some(after) => after.trim(),
            None => continue,
        };
        let Ok(display_num) = digits.parse::<u32>() else {
            continue;
        };
        if display_num == 0 || label.is_empty() {
            continue;
        }
        options.push(MenuOption {
            index: display_num - 1,
            label: label.to_string(),
        });
    }
    options
}

/// The structured-observation profile a harness emits (Claude): transcript JSONL + hook events +
/// the recorded **domain-signal marker lines**.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StructuredProfile {
    /// Lines appended to the transcript JSONL over a turn (the observation substrate).
    pub transcript: Vec<String>,
    /// Hook events the harness fires at lifecycle moments (e.g. `Stop`, `PreToolUse`).
    pub hooks: Vec<String>,
    /// Domain-signal marker lines **recorded from the real CLI** (the spike: a persona-instructed
    /// append to the supervisor-owned signals file) — the frozen `DomainSignal` wire shape the
    /// observer parses and `fake-agent` replays verbatim. Defaults empty for cassettes recorded
    /// before the domain-signal channel existed.
    #[serde(default)]
    pub domain_signals: Vec<String>,
}

impl Cassette {
    /// Load and validate a cassette from a JSON file.
    pub fn load(path: &Path) -> Result<Cassette> {
        let src = std::fs::read_to_string(path)
            .with_context(|| format!("read cassette {}", path.display()))?;
        Self::parse(&src).with_context(|| format!("parse cassette {}", path.display()))
    }

    /// Parse and validate a cassette from JSON text.
    pub fn parse(src: &str) -> Result<Cassette> {
        let cassette: Cassette = serde_json::from_str(src)?;
        if cassette.schema != SCHEMA {
            anyhow::bail!(
                "cassette schema {} != supported {}",
                cassette.schema,
                SCHEMA
            );
        }
        Ok(cassette)
    }

    /// Serialize the cassette to pretty JSON (the committed-fixture form).
    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("serialize cassette")
    }

    /// Save the cassette as a JSON file.
    pub fn save(&self, path: &Path) -> Result<()> {
        std::fs::write(path, self.to_json())
            .with_context(|| format!("write {}", path.display()))?;
        Ok(())
    }

    /// The prompt cassette of a given kind, if recorded.
    pub fn prompt(&self, kind: AwaitingKind) -> Option<&PromptCassette> {
        self.prompts.iter().find(|p| p.kind == kind)
    }

    /// Every signature this cassette can be recognized by (ready + working + prompts), for the
    /// adapter's signature set. Sourced entirely from the recording.
    pub fn signatures(&self) -> Vec<&str> {
        let mut sigs = vec![self.ready.signature.as_str()];
        sigs.extend(self.working.iter().map(|f| f.signature.as_str()));
        sigs.extend(self.prompts.iter().map(|p| p.frame.signature.as_str()));
        sigs
    }
}

/// The committed cassette for a harness, embedded at compile time from `harness/cassettes/`.
///
/// `None` means the harness has **no recording yet** — it is *not yet supported* (never stubbed). A
/// harness gains a `Some` here only when its cassette is recorded from the real CLI (or, for `fake`,
/// from the real binary). The fidelity matrix and adapters read this so they never claim a fidelity a
/// harness does not have.
pub fn builtin(harness: Harness) -> Option<Cassette> {
    // Each arm embeds a cassette recorded from the real CLI (or the real `fake-agent` binary). A
    // future harness with no recording would return `None` here — not-yet-supported, never stubbed.
    let src = match harness {
        Harness::Fake => include_str!("../../cassettes/fake.json"),
        Harness::Claude => include_str!("../../cassettes/claude.json"),
        Harness::Codex => include_str!("../../cassettes/codex.json"),
        Harness::Gemini => include_str!("../../cassettes/gemini.json"),
        Harness::OpenCode => include_str!("../../cassettes/opencode.json"),
    };
    // A committed cassette must parse; a malformed fixture is a build-breaking bug, not a runtime miss.
    Some(Cassette::parse(src).expect("committed cassette parses"))
}

/// The harnesses with a committed recording — the supported set the contract suite and observation
/// layer can exercise deterministically.
pub fn recorded_harnesses() -> Vec<Harness> {
    Harness::ALL
        .into_iter()
        .filter(|h| builtin(*h).is_some())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Cassette {
        Cassette {
            harness: Harness::Fake,
            schema: SCHEMA,
            provenance: Provenance {
                recorded_from_real_cli: true,
                note: "test".into(),
            },
            ready: Frame {
                render: "> ".into(),
                signature: "> ".into(),
            },
            working: vec![Frame {
                render: "thinking…".into(),
                signature: "thinking".into(),
            }],
            prompts: vec![
                PromptCassette {
                    kind: AwaitingKind::Permission,
                    frame: Frame {
                        render: "Allow edit? [y/N]".into(),
                        signature: "[y/N]".into(),
                    },
                    grammar: vec![
                        GrammarRule {
                            answer: PromptAnswer::Approve,
                            keys: vec!["y".into(), "Enter".into()],
                            resolved_signature: "approved".into(),
                        },
                        GrammarRule {
                            answer: PromptAnswer::Deny,
                            keys: vec!["n".into(), "Enter".into()],
                            resolved_signature: "denied".into(),
                        },
                    ],
                    options: vec![],
                },
                PromptCassette {
                    kind: AwaitingKind::Menu,
                    frame: Frame {
                        render: "Pick one:\n  1. Yes\n  2. No".into(),
                        signature: "Pick one:".into(),
                    },
                    grammar: vec![GrammarRule {
                        answer: PromptAnswer::Choice { index: 0 },
                        keys: vec!["1".into(), "Enter".into()],
                        resolved_signature: "selected".into(),
                    }],
                    options: vec![
                        MenuOption {
                            index: 0,
                            label: "Yes".into(),
                        },
                        MenuOption {
                            index: 1,
                            label: "No".into(),
                        },
                    ],
                },
            ],
            structured: None,
        }
    }

    #[test]
    fn parses_enumerated_options_and_ignores_noise() {
        let frame = "Pick one:\n ❯ 1. Yes, proceed\n   2. No, exit\nsome trailing prose";
        let opts = parse_menu_options(frame);
        assert_eq!(opts.len(), 2);
        assert_eq!(
            opts[0],
            MenuOption {
                index: 0,
                label: "Yes, proceed".into()
            }
        );
        assert_eq!(
            opts[1],
            MenuOption {
                index: 1,
                label: "No, exit".into()
            }
        );
        // A frame with no enumerated lines segments to nothing (caller fails safe to Unknown).
        assert!(parse_menu_options("Do you trust the files in this folder?").is_empty());
    }

    #[test]
    fn round_trips_through_json() {
        let c = sample();
        let json = c.to_json();
        assert_eq!(Cassette::parse(&json).unwrap(), c);
    }

    #[test]
    fn rejects_an_unknown_schema() {
        let mut c = sample();
        c.schema = 999;
        let err = Cassette::parse(&c.to_json()).unwrap_err();
        assert!(err.to_string().contains("schema"), "got: {err}");
    }

    #[test]
    fn looks_up_prompt_grammar_by_kind_and_answer() {
        let c = sample();
        let p = c.prompt(AwaitingKind::Permission).unwrap();
        let rule = p.rule_for(&PromptAnswer::Approve).unwrap();
        assert_eq!(rule.keys, vec!["y".to_string(), "Enter".to_string()]);
        // The Permission prompt records no menu options; its detail is the bare kind.
        assert_eq!(p.detail(), AwaitingDetail::Permission);
    }

    #[test]
    fn a_menu_prompt_yields_its_options_and_unsegmentable_fails_safe() {
        let c = sample();
        let menu = c.prompt(AwaitingKind::Menu).unwrap();
        // The recorded options surface index-aligned to the answer grammar.
        match menu.detail() {
            AwaitingDetail::Menu { options } => {
                assert_eq!(options.len(), 2);
                assert_eq!(options[0].index, 0);
                assert_eq!(options[0].label, "Yes");
                assert_eq!(options[1].index, 1);
            }
            other => panic!("expected Menu, got {other:?}"),
        }
        // A menu whose options could not be segmented fails safe to Unknown (never a fabricated option).
        let unsegmentable = PromptCassette {
            kind: AwaitingKind::Menu,
            frame: Frame {
                render: "??".into(),
                signature: "??".into(),
            },
            grammar: vec![],
            options: vec![],
        };
        assert_eq!(unsegmentable.detail(), AwaitingDetail::Unknown);
    }

    #[test]
    fn signatures_cover_ready_working_and_prompts() {
        let cassette = sample();
        let sigs = cassette.signatures();
        assert!(sigs.contains(&"> "));
        assert!(sigs.contains(&"thinking"));
        assert!(sigs.contains(&"[y/N]"));
    }

    #[test]
    fn the_fake_harness_has_a_committed_recording() {
        let fake = builtin(Harness::Fake).expect("fake.json is committed");
        assert!(fake.provenance.recorded_from_real_cli);
        assert_eq!(fake.harness, Harness::Fake);
        assert!(fake.prompt(AwaitingKind::Permission).is_some());
        assert!(recorded_harnesses().contains(&Harness::Fake));
    }

    #[test]
    fn every_harness_is_recorded_from_real_and_self_consistent() {
        // Every harness's cassette is a *genuine* recording (the real CLI, or the real fake-agent
        // binary) — never a hand-authored stub. This is the honesty guarantee that keeps
        // "recorded from real" non-negotiable; `builtin` returns `None` only for a future harness
        // with no recording (not-yet-supported), never a fabricated cassette.
        for h in Harness::ALL {
            let c = builtin(h).unwrap_or_else(|| panic!("{h:?} cassette is committed"));
            assert!(
                c.provenance.recorded_from_real_cli,
                "{h:?} recorded from real"
            );
            assert_eq!(c.harness, h);
            assert!(!c.ready.signature.is_empty(), "{h:?} has a ready signature");
            for p in &c.prompts {
                // Every recorded prompt carries answer grammar covering its own first answer (Approve
                // for a trust menu / permission; a Choice for an enumerated menu).
                let first = p
                    .grammar
                    .first()
                    .unwrap_or_else(|| panic!("{h:?} {:?} prompt has answer grammar", p.kind));
                assert!(p.rule_for(&first.answer).is_some());
            }
        }
        assert_eq!(recorded_harnesses().len(), Harness::ALL.len());
        // claude/codex/gemini recorded a startup trust-menu grammar; opencode (no provider) is
        // ready-only, so it honestly records no menu grammar (answering fails safe to a human).
        for h in [Harness::Claude, Harness::Codex, Harness::Gemini] {
            assert!(
                builtin(h).unwrap().prompt(AwaitingKind::Menu).is_some(),
                "{h:?} recorded a menu grammar"
            );
        }
        assert!(builtin(Harness::OpenCode).unwrap().prompts.is_empty());
    }
}
