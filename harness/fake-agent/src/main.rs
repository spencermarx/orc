//! `fake-agent` — a deterministic TTY binary held to the real-CLI fidelity bar.
//!
//! Driven by a script (`--script <path>` or `ORC_FAKE_SCRIPT`), it renders an alternate-screen TUI,
//! supports bracketed paste (and a `--no-bracketed-paste` mode), shows ticking spinners, raises
//! permission/question prompts, and can go idle, hang, crash, or ring the bell on cue — so the
//! supervisor cannot distinguish it from a real CLI at the transport boundary. The Claude profile
//! (`--profile claude`) additionally emits a transcript JSONL.
//!
//! Usage:
//!   fake-agent [--label L] [--script PATH] [--profile generic|claude]
//!              [--transcript PATH] [--no-bracketed-paste]

mod run;
mod script;

use std::path::PathBuf;

use run::{Options, Profile};
use script::Script;

fn main() {
    let code = real_main();
    std::process::exit(code);
}

fn real_main() -> i32 {
    let mut label = "agent".to_string();
    let mut script_path: Option<PathBuf> = std::env::var_os("ORC_FAKE_SCRIPT").map(PathBuf::from);
    let mut profile = Profile::Generic;
    let mut transcript: Option<PathBuf> =
        std::env::var_os("ORC_FAKE_TRANSCRIPT").map(PathBuf::from);
    let mut bracketed_paste = true;

    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--label" => label = args.next().unwrap_or(label),
            "--script" => script_path = args.next().map(PathBuf::from),
            "--transcript" => transcript = args.next().map(PathBuf::from),
            "--no-bracketed-paste" => bracketed_paste = false,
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
        },
    )
}
