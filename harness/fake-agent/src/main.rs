//! `fake-agent` — a deterministic TTY binary held to the real-CLI fidelity bar.
//!
//! Driven by a script (`--script <path>` or `ORC_FAKE_SCRIPT`), it renders an alternate-screen TUI,
//! supports bracketed paste (and a `--no-bracketed-paste` mode), shows ticking spinners, raises
//! permission/question prompts, and can go idle, hang, crash, or ring the bell on cue — so the
//! supervisor cannot distinguish it from a real CLI at the transport boundary. The Claude profile
//! (`--profile claude`) additionally emits a transcript JSONL.
//!
//! With `--cassette <path>` it **replays a cassette recorded from a real CLI**: the script controls
//! *state and failure modes* while the cassette supplies *real-derived output fidelity* (ready frame,
//! working frames, permission grammar, transcript), so the binary is never a hand-authored guess of a
//! harness's behavior.
//!
//! Usage:
//!   fake-agent [--label L] [--script PATH] [--profile generic|claude] [--role LABEL]
//!              [--transcript PATH] [--cassette PATH] [--no-bracketed-paste]
//!              [--append-system-prompt TEXT]
//!
//! Script resolution: `--script` wins; else the **role-scoped** `ORC_FAKE_SCRIPT_<ROLE>` (e.g.
//! `ORC_FAKE_SCRIPT_REVIEWER` when launched `--role reviewer`); else `ORC_FAKE_SCRIPT`; else the
//! built-in default. Role scoping lets one daemon-spawned fleet behave per role (the engineer works
//! its brief while the reviewer it triggers reviews and emits its verdict).

mod run;
mod script;

use std::path::PathBuf;

use orc_cassette::Cassette;
use run::{Options, Profile};
use script::Script;

fn main() {
    let code = real_main();
    std::process::exit(code);
}

fn real_main() -> i32 {
    let mut label = "agent".to_string();
    let mut script_flag: Option<PathBuf> = None;
    let mut role: Option<String> = None;
    let mut profile = Profile::Generic;
    let mut transcript: Option<PathBuf> =
        std::env::var_os("ORC_FAKE_TRANSCRIPT").map(PathBuf::from);
    let mut cassette_path: Option<PathBuf> =
        std::env::var_os("ORC_FAKE_CASSETTE").map(PathBuf::from);
    let mut bracketed_paste = true;
    let mut persona: Option<String> = None;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--label" => label = args.next().unwrap_or(label),
            "--script" => script_flag = args.next().map(PathBuf::from),
            "--role" => role = args.next(),
            "--transcript" => transcript = args.next().map(PathBuf::from),
            "--cassette" => cassette_path = args.next().map(PathBuf::from),
            "--no-bracketed-paste" => bracketed_paste = false,
            // The additive persona addendum (the claude `--append-system-prompt` contract).
            "--append-system-prompt" => persona = args.next(),
            "--profile" => {
                profile = match args.next().as_deref() {
                    Some("claude") => Profile::Claude,
                    _ => Profile::Generic,
                }
            }
            other => {
                eprintln!("fake-agent: unknown argument {other}");
                return 2;
            }
        }
    }

    // Script resolution: explicit flag > role-scoped env > generic env > built-in default.
    let script_path: Option<PathBuf> = script_flag
        .or_else(|| {
            role.as_deref().and_then(|r| {
                std::env::var_os(format!("ORC_FAKE_SCRIPT_{}", r.to_ascii_uppercase()))
                    .map(PathBuf::from)
            })
        })
        .or_else(|| std::env::var_os("ORC_FAKE_SCRIPT").map(PathBuf::from));

    let cassette = match &cassette_path {
        Some(path) => match Cassette::load(path) {
            Ok(c) => Some(c),
            Err(e) => {
                eprintln!("fake-agent: cannot load cassette {}: {e}", path.display());
                return 2;
            }
        },
        None => None,
    };

    let script = match &script_path {
        Some(path) => {
            let src = match std::fs::read_to_string(path) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("fake-agent: cannot read script {}: {e}", path.display());
                    return 2;
                }
            };
            match Script::parse(&src) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("fake-agent: bad script {}: {e}", path.display());
                    return 2;
                }
            }
        }
        None => Script::default_for(&label),
    };

    run::run(
        &script,
        &Options {
            label,
            profile,
            bracketed_paste,
            transcript,
            cassette,
            persona,
        },
    )
}
