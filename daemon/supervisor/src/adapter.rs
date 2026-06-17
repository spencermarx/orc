//! Harness adapters — **one orchestration-shaped trait, one adapter per harness**.
//!
//! Orc drives an underlying agent CLI; it never becomes one. The [`HarnessAdapter`] trait is shaped
//! by what *orchestration* needs — the interactive spawn argv (never `-p`), the observation source,
//! the ready/awaiting/working signatures, the permission grammar, and where cost telemetry comes
//! from — **not** by any one harness's surface. Adding a harness is a new adapter, no caller change.
//!
//! Signatures and permission grammar are sourced from the harness's **recorded cassette**
//! ([`orc_cassette::builtin`]), never hand-authored. A harness with no committed recording is
//! **not yet supported** (its adapter reports `supported = false`); the gated real-CLI lane is what
//! promotes it. The launch argv is a CLI invocation contract (verified by actually launching in the
//! gated lane), so the per-harness flags are sourced from the real `--help`, with the **interactive,
//! never-`-p`** invariant enforced structurally.

use std::path::Path;

use orc_cassette::{builtin, Cassette, GrammarRule, PromptCassette};
use orc_protocol::domain::{
    AgentObservation, AgentRole, AwaitingKind, FidelityEntry, FidelityMatrix, Harness,
    ObservationSource, PromptAnswer,
};

/// The flags that must never appear in an interactive launch — a headless/one-shot mode would defeat
/// multiplexing, persistence, and harness-agnostic supervision.
const HEADLESS_FLAGS: &[&str] = &["-p", "--print", "--prompt", "--headless"];

/// What the supervisor needs to launch one agent interactively. The worktree is the spawn **cwd**
/// (not an argv element); persona/session-id flow into the argv where the harness supports them.
/// All three are optional: Phase 1 has no orchestration-assigned worktree/persona yet, and a session
/// id is minted only for harnesses that accept one.
pub struct AdapterLaunch<'a> {
    pub worktree: Option<&'a Path>,
    pub persona: Option<&'a str>,
    pub session_id: Option<&'a str>,
    /// Where this run's structured transcript JSONL should be written/located (the observation
    /// substrate for structured harnesses). The `fake` harness writes here directly; a real `claude`
    /// writes to its own session path and the supervisor locates it from the session id + cwd.
    pub transcript: Option<&'a Path>,
    pub label: &'a str,
    /// The run's role. A real CLI receives it through its persona; the deterministic `fake-agent`
    /// additionally receives `--role <label>` so its script can be selected per role
    /// (`ORC_FAKE_SCRIPT_<ROLE>` — an engineer and the reviewer it triggers behave differently).
    pub role: AgentRole,
    /// Auto-approve permissioned actions: the adapter maps this to its harness's recorded
    /// auto-accept flags (`claude --dangerously-skip-permissions`, …), overridden by `yolo_flags`.
    pub yolo: bool,
    /// Custom auto-accept flags overriding the per-harness yolo default (the v1 `yolo_flags` knob).
    pub yolo_flags: &'a [String],
    /// Extra harness CLI flags from the resolved launch config. The adapter enforces the
    /// interactive invariant structurally: a headless flag here is never emitted.
    pub agent_flags: &'a [String],
}

/// An interactive spawn command — a program plus argv guaranteed free of any headless flag.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpawnCommand {
    pub program: String,
    pub args: Vec<String>,
}

impl SpawnCommand {
    /// Whether this command is interactive (no `-p`/headless flag) — the load-bearing invariant.
    pub fn is_interactive(&self) -> bool {
        !self
            .args
            .iter()
            .any(|a| HEADLESS_FLAGS.contains(&a.as_str()))
    }
}

/// Where a harness's per-session cost telemetry is sourced from. Ingestion/rollup is the Phase-3 cost
/// bounded context; Phase 1 only records the source honestly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CostSource {
    /// Token usage is reported in the transcript JSONL (Claude).
    Transcript,
    /// No machine-readable cost is exposed at the pane boundary.
    Unavailable,
}

/// The orchestration-shaped harness adapter. Every harness implements this one trait; the supervisor
/// drives them all through it.
pub trait HarnessAdapter: Send + Sync {
    fn harness(&self) -> Harness;

    /// The richest observation source this harness provides.
    fn observation_source(&self) -> ObservationSource;

    /// Where this harness's cost telemetry comes from.
    fn cost_source(&self) -> CostSource;

    /// Build the interactive spawn command (never `-p`), carrying the persona as a system prompt and
    /// a minted session id **where the harness supports them**.
    fn spawn_command(&self, launch: &AdapterLaunch) -> SpawnCommand;

    /// Classify a (normalized) capture frame into an observation, by matching the recorded
    /// signatures. `None` when no signature matches. Precedence: awaiting › working › ready.
    fn classify_capture(&self, frame: &str) -> Option<AgentObservation>;

    /// The recorded grammar for a prompt kind, if any.
    fn grammar(&self, kind: AwaitingKind) -> Option<&PromptCassette>;

    /// The keystrokes that express a typed answer, from the recorded grammar — or `None` to fail safe
    /// to a human (an answer/kind outside the recorded grammar is never blindly keyed).
    fn answer_keys(&self, kind: AwaitingKind, answer: &PromptAnswer) -> Option<Vec<String>>;

    /// The explicit submit keystroke (never bundled with the prompt text). Default `Enter` (`C-m`).
    fn submit_key(&self) -> &'static str {
        "Enter"
    }

    /// Whether the spawn argv itself carries the signals-file path (`fake-agent --transcript`).
    /// Where it does not (a real CLI writes no file at the supervisor's path natively), the launch
    /// host names the path in the system-prompt addendum so the persona's marker-emission clause
    /// has a concrete target — the spike-recorded mechanism (persona-instructed write).
    fn transcript_in_argv(&self) -> bool;

    /// The committed cassette backing this adapter, if recorded.
    fn cassette(&self) -> Option<&Cassette>;

    /// This harness's honest fidelity-matrix entry.
    fn fidelity(&self) -> FidelityEntry;
}

/// A data-driven adapter (DRY): one struct instantiated per harness from its launch flags + recorded
/// cassette, rather than five bespoke implementations.
pub struct Adapter {
    harness: Harness,
    program: String,
    session_id_flag: Option<&'static str>,
    system_prompt_flag: Option<&'static str>,
    /// `fake-agent`'s structured-profile selector (`--profile <p>`); `None` for real CLIs.
    profile: Option<&'static str>,
    /// The flag that points a harness at its transcript file (`fake-agent`'s `--transcript`); `None`
    /// where the CLI writes its transcript to a path the supervisor locates instead.
    transcript_flag: Option<&'static str>,
    observation_source: ObservationSource,
    cost_source: CostSource,
    /// The harness's recorded auto-accept flags (the yolo mapping; v1 adapter defaults). Empty
    /// where the harness has none at the CLI boundary (opencode is file-based; `fake` is scripted).
    yolo_flags: &'static [&'static str],
    cassette: Option<Cassette>,
    supported: bool,
}

impl Adapter {
    /// The `claude` adapter — interactive by default (never `-p`); mints `--session-id`, carries the
    /// persona via `--append-system-prompt`; structured observation (hooks + transcript JSONL).
    pub fn claude() -> Adapter {
        Adapter {
            harness: Harness::Claude,
            program: "claude".into(),
            session_id_flag: Some("--session-id"),
            system_prompt_flag: Some("--append-system-prompt"),
            profile: None,
            transcript_flag: None,
            observation_source: ObservationSource::Structured,
            cost_source: CostSource::Transcript,
            yolo_flags: &["--dangerously-skip-permissions"],
            cassette: builtin(Harness::Claude),
            supported: builtin(Harness::Claude).is_some(),
        }
    }

    /// The `gemini` adapter — interactive by default (never `-p`); no minted session id (resume is
    /// by index) and persona via context files, so no launch flag for either; capture observation.
    pub fn gemini() -> Adapter {
        Adapter {
            harness: Harness::Gemini,
            program: "gemini".into(),
            session_id_flag: None,
            system_prompt_flag: None,
            profile: None,
            transcript_flag: None,
            observation_source: ObservationSource::Capture,
            cost_source: CostSource::Unavailable,
            yolo_flags: &["--yolo"],
            cassette: builtin(Harness::Gemini),
            supported: builtin(Harness::Gemini).is_some(),
        }
    }

    /// The `codex` adapter — interactive launch; flags to be confirmed against the real CLI by the
    /// gated lane (the CLI is not present in this environment → not yet supported).
    pub fn codex() -> Adapter {
        Adapter {
            harness: Harness::Codex,
            program: "codex".into(),
            session_id_flag: None,
            system_prompt_flag: None,
            profile: None,
            transcript_flag: None,
            observation_source: ObservationSource::Capture,
            cost_source: CostSource::Unavailable,
            yolo_flags: &["--dangerously-bypass-approvals-and-sandbox"],
            cassette: builtin(Harness::Codex),
            supported: builtin(Harness::Codex).is_some(),
        }
    }

    /// The `opencode` adapter — interactive launch; flags to be confirmed against the real CLI by the
    /// gated lane (the CLI is not present in this environment → not yet supported).
    pub fn opencode() -> Adapter {
        Adapter {
            harness: Harness::OpenCode,
            program: "opencode".into(),
            session_id_flag: None,
            system_prompt_flag: None,
            profile: None,
            transcript_flag: None,
            observation_source: ObservationSource::Capture,
            cost_source: CostSource::Unavailable,
            yolo_flags: &[],
            cassette: builtin(Harness::OpenCode),
            supported: builtin(Harness::OpenCode).is_some(),
        }
    }

    /// The `fake` adapter over the deterministic `fake-agent` binary at `bin`. Structured (it can emit
    /// a transcript), always supported (its cassette is recorded from the real binary). Carries the
    /// persona via `--append-system-prompt` (the claude-profile fidelity bar), so persona injection
    /// is exercisable end-to-end with the fake fleet.
    pub fn fake(bin: impl Into<String>) -> Adapter {
        Adapter {
            harness: Harness::Fake,
            program: bin.into(),
            session_id_flag: None,
            system_prompt_flag: Some("--append-system-prompt"),
            profile: Some("claude"),
            transcript_flag: Some("--transcript"),
            observation_source: ObservationSource::Structured,
            cost_source: CostSource::Transcript,
            yolo_flags: &[],
            cassette: builtin(Harness::Fake),
            supported: builtin(Harness::Fake).is_some(),
        }
    }
}

impl HarnessAdapter for Adapter {
    fn harness(&self) -> Harness {
        self.harness
    }

    fn observation_source(&self) -> ObservationSource {
        self.observation_source
    }

    fn cost_source(&self) -> CostSource {
        self.cost_source
    }

    fn spawn_command(&self, launch: &AdapterLaunch) -> SpawnCommand {
        let mut args = Vec::new();
        if let Some(profile) = self.profile {
            args.push("--profile".to_string());
            args.push(profile.to_string());
            // The fake binary is role-aware (per-role script selection); real CLIs get the role
            // through their persona instead, so the flag rides only the `--profile`-bearing fake.
            args.push("--role".to_string());
            args.push(launch.role.label().to_string());
        }
        if let (Some(flag), Some(id)) = (self.session_id_flag, launch.session_id) {
            args.push(flag.to_string());
            args.push(id.to_string());
        }
        if let (Some(flag), Some(persona)) = (self.system_prompt_flag, launch.persona) {
            args.push(flag.to_string());
            args.push(persona.to_string());
        }
        if let (Some(flag), Some(path)) = (self.transcript_flag, launch.transcript) {
            args.push(flag.to_string());
            args.push(path.display().to_string());
        }
        // The yolo mapping: the harness's recorded auto-accept flags, overridden by custom
        // `yolo_flags` from the resolved launch config.
        if launch.yolo {
            if launch.yolo_flags.is_empty() {
                args.extend(self.yolo_flags.iter().map(|f| f.to_string()));
            } else {
                args.extend(launch.yolo_flags.iter().cloned());
            }
        }
        // Extra flags from the resolved launch config — the interactive invariant is enforced
        // structurally: a headless flag is never emitted (dropped here, not trusted to config).
        args.extend(
            launch
                .agent_flags
                .iter()
                .filter(|f| !HEADLESS_FLAGS.contains(&f.as_str()))
                .cloned(),
        );
        SpawnCommand {
            program: self.program.clone(),
            args,
        }
    }

    fn classify_capture(&self, frame: &str) -> Option<AgentObservation> {
        let cassette = self.cassette.as_ref()?;
        // Awaiting is the most specific (a live prompt), then working, then a settled ready frame.
        // When more than one recorded prompt signature is present (an append-mode pane keeps a stale
        // prior prompt in scrollback; a real CLI's alt-screen shows only one), the **active** prompt
        // is the one whose signature appears **latest** in the frame (lowest on screen).
        let active = cassette
            .prompts
            .iter()
            .filter_map(|prompt| {
                frame
                    .rfind(&prompt.frame.signature)
                    .map(|pos| (pos, prompt))
            })
            .max_by_key(|(pos, _)| *pos);
        if let Some((_, prompt)) = active {
            // The option-bearing detail: a `Menu` with recorded options carries them; a menu the
            // recording could not segment fails safe to `Unknown` (never a fabricated option).
            return Some(AgentObservation::AwaitingInput {
                detail: prompt.detail(),
            });
        }
        if cassette
            .working
            .iter()
            .any(|f| frame.contains(&f.signature))
        {
            return Some(AgentObservation::Producing);
        }
        if frame.contains(&cassette.ready.signature) {
            return Some(AgentObservation::TurnComplete);
        }
        None
    }

    fn grammar(&self, kind: AwaitingKind) -> Option<&PromptCassette> {
        self.cassette.as_ref()?.prompt(kind)
    }

    fn answer_keys(&self, kind: AwaitingKind, answer: &PromptAnswer) -> Option<Vec<String>> {
        let prompt = self.grammar(kind)?;
        let rule: &GrammarRule = prompt.rule_for(answer)?;
        // Concrete index/text comes from the caller's answer; the recorded keys give the shape.
        Some(specialize_keys(rule, answer))
    }

    fn transcript_in_argv(&self) -> bool {
        self.transcript_flag.is_some()
    }

    fn cassette(&self) -> Option<&Cassette> {
        self.cassette.as_ref()
    }

    fn fidelity(&self) -> FidelityEntry {
        FidelityEntry {
            harness: self.harness,
            observation: self.observation_source,
            mints_session_id: self.session_id_flag.is_some(),
            permission_grammar: self
                .cassette
                .as_ref()
                .map(|c| !c.prompts.is_empty())
                .unwrap_or(false),
            bracketed_paste: true,
            supported: self.supported,
        }
    }
}

/// Specialize a recorded grammar rule for the concrete answer (a `Choice` index / `Text` body
/// supplied by the caller replaces the recorded exemplar's value; `Approve`/`Deny` use the recorded
/// keys verbatim).
fn specialize_keys(rule: &GrammarRule, answer: &PromptAnswer) -> Vec<String> {
    match answer {
        PromptAnswer::Approve | PromptAnswer::Deny => rule.keys.clone(),
        PromptAnswer::Choice { index } => {
            // The recorded keys are e.g. ["<n>", "Enter"]; substitute the chosen 1-based index.
            let mut keys = rule.keys.clone();
            if let Some(first) = keys.first_mut() {
                *first = (index + 1).to_string();
            }
            keys
        }
        PromptAnswer::Text { text } => {
            let mut keys = vec![text.clone()];
            keys.extend(rule.keys.iter().filter(|k| is_submit_key(k)).cloned());
            keys
        }
    }
}

fn is_submit_key(key: &str) -> bool {
    matches!(key, "Enter" | "C-m" | "\r" | "\n")
}

/// The adapter for a harness (`fake` carries the `fake-agent` bin path). Used by the supervisor to
/// resolve a pane's harness — read from its `@orc_harness` cache — back to its adapter.
pub fn adapter_for(harness: Harness, fake_bin: impl Into<String>) -> Adapter {
    match harness {
        Harness::Claude => Adapter::claude(),
        Harness::Codex => Adapter::codex(),
        Harness::Gemini => Adapter::gemini(),
        Harness::OpenCode => Adapter::opencode(),
        Harness::Fake => Adapter::fake(fake_bin),
    }
}

/// The Phase-1 supported set — one adapter per harness. `fake` carries the `fake-agent` bin path.
pub fn adapters(fake_bin: impl Into<String>) -> Vec<Adapter> {
    vec![
        Adapter::claude(),
        Adapter::codex(),
        Adapter::gemini(),
        Adapter::opencode(),
        Adapter::fake(fake_bin),
    ]
}

/// The published per-harness fidelity matrix, assembled from each adapter's honest entry.
pub fn fidelity_matrix(fake_bin: impl Into<String>) -> FidelityMatrix {
    FidelityMatrix::new(adapters(fake_bin).iter().map(|a| a.fidelity()).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn launch() -> AdapterLaunch<'static> {
        AdapterLaunch {
            worktree: Some(Path::new("/tmp/wt")),
            persona: Some("you are an engineer"),
            session_id: Some("11111111-1111-1111-1111-111111111111"),
            transcript: None,
            label: "build",
            role: AgentRole::Engineer,
            yolo: false,
            yolo_flags: &[],
            agent_flags: &[],
        }
    }

    #[test]
    fn claude_launches_interactively_with_session_and_persona() {
        let cmd = Adapter::claude().spawn_command(&launch());
        assert_eq!(cmd.program, "claude");
        assert!(cmd.is_interactive(), "never -p/headless");
        assert!(cmd.args.iter().any(|a| a == "--session-id"));
        assert!(cmd.args.iter().any(|a| a == "--append-system-prompt"));
        assert!(cmd
            .args
            .iter()
            .any(|a| a == "11111111-1111-1111-1111-111111111111"));
    }

    #[test]
    fn yolo_maps_to_the_recorded_per_harness_flags_and_agent_flags_stay_interactive() {
        let yolo_launch = AdapterLaunch {
            yolo: true,
            ..launch()
        };
        let cmd = Adapter::claude().spawn_command(&yolo_launch);
        assert!(cmd
            .args
            .iter()
            .any(|a| a == "--dangerously-skip-permissions"));
        assert!(cmd.is_interactive());

        // A custom yolo_flags override replaces the per-harness default.
        let custom = vec!["--force-yes".to_string()];
        let custom_launch = AdapterLaunch {
            yolo: true,
            yolo_flags: &custom,
            ..launch()
        };
        let cmd = Adapter::claude().spawn_command(&custom_launch);
        assert!(cmd.args.iter().any(|a| a == "--force-yes"));
        assert!(!cmd
            .args
            .iter()
            .any(|a| a == "--dangerously-skip-permissions"));

        // agent_flags pass through, but a headless flag is structurally dropped (the interactive
        // invariant is enforced, never trusted to config).
        let flags = vec!["--verbose".to_string(), "-p".to_string()];
        let flagged = AdapterLaunch {
            agent_flags: &flags,
            ..launch()
        };
        let cmd = Adapter::claude().spawn_command(&flagged);
        assert!(cmd.args.iter().any(|a| a == "--verbose"));
        assert!(cmd.is_interactive(), "the headless flag was dropped");
    }

    #[test]
    fn no_adapter_ever_emits_a_headless_flag() {
        for adapter in adapters("/bin/fake-agent") {
            let cmd = adapter.spawn_command(&launch());
            assert!(
                cmd.is_interactive(),
                "{:?} must launch interactively",
                adapter.harness()
            );
        }
    }

    #[test]
    fn gemini_mints_no_session_id_and_is_honest_about_it() {
        let g = Adapter::gemini();
        let cmd = g.spawn_command(&launch());
        assert!(!cmd.args.iter().any(|a| a == "--session-id"));
        assert!(!g.fidelity().mints_session_id);
    }

    #[test]
    fn fake_classifies_capture_frames_from_its_cassette() {
        let a = Adapter::fake("/bin/fake-agent");
        let c = a.cassette().expect("fake cassette");
        assert_eq!(
            a.classify_capture(&c.working[0].render),
            Some(AgentObservation::Producing)
        );
        assert_eq!(
            a.classify_capture(&c.prompts[0].frame.render),
            Some(AgentObservation::AwaitingInput {
                detail: c.prompts[0].detail()
            })
        );
        assert_eq!(
            a.classify_capture(&c.ready.render),
            Some(AgentObservation::TurnComplete)
        );
        assert_eq!(a.classify_capture("totally unrelated output"), None);
    }

    #[test]
    fn fake_answer_keys_come_from_the_recorded_grammar() {
        let a = Adapter::fake("/bin/fake-agent");
        assert_eq!(
            a.answer_keys(AwaitingKind::Permission, &PromptAnswer::Approve),
            Some(vec!["y".into(), "Enter".into()])
        );
        assert_eq!(
            a.answer_keys(AwaitingKind::Permission, &PromptAnswer::Deny),
            Some(vec!["n".into(), "Enter".into()])
        );
        // A kind with no recorded grammar → fail safe (None), never a blind key.
        assert_eq!(
            a.answer_keys(AwaitingKind::Menu, &PromptAnswer::Approve),
            None
        );
    }

    #[test]
    fn fidelity_matrix_is_honest_per_harness() {
        let m = fidelity_matrix("/bin/fake-agent");
        // Every harness is recorded from its real CLI → all supported.
        for h in Harness::ALL {
            assert!(m.entry(h).unwrap().supported, "{h:?} supported");
        }
        // claude is structured (hooks + transcript); the real-CLI capture harnesses are capture-only.
        assert_eq!(
            m.entry(Harness::Claude).unwrap().observation,
            ObservationSource::Structured
        );
        assert_eq!(
            m.entry(Harness::Codex).unwrap().observation,
            ObservationSource::Capture
        );
        // claude/codex/gemini recorded a startup trust-menu grammar; opencode (no provider) is
        // ready-only and honestly records none (its answering fails safe to a human).
        assert!(m.entry(Harness::Claude).unwrap().permission_grammar);
        assert!(m.entry(Harness::Codex).unwrap().permission_grammar);
        assert!(m.entry(Harness::Gemini).unwrap().permission_grammar);
        assert!(!m.entry(Harness::OpenCode).unwrap().permission_grammar);
        assert_eq!(m.entries.len(), 5);
    }

    #[test]
    fn an_unrecorded_adapter_fails_safe() {
        // The not-yet-supported contract (for a future harness or a missing cassette): with no
        // recorded cassette an adapter classifies nothing and reports unsupported — never fabricated.
        let unrecorded = Adapter {
            harness: Harness::Gemini,
            program: "future".into(),
            session_id_flag: None,
            system_prompt_flag: None,
            profile: None,
            transcript_flag: None,
            observation_source: ObservationSource::Capture,
            cost_source: CostSource::Unavailable,
            yolo_flags: &[],
            cassette: None,
            supported: false,
        };
        assert_eq!(unrecorded.classify_capture("anything"), None);
        assert!(unrecorded.cassette().is_none());
        assert!(!unrecorded.fidelity().supported);
        assert!(unrecorded
            .answer_keys(AwaitingKind::Permission, &PromptAnswer::Approve)
            .is_none());
    }
}
