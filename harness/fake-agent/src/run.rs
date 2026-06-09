//! The `fake-agent` run loop — a real TTY app, deterministic in what it emits.
//!
//! Enters the alternate screen, (optionally) enables bracketed paste, prints a banner, then walks
//! the script. Output is captured by the daemon via `capture-pane`; prompts block on stdin exactly
//! as a real CLI does (the human/daemon `send-keys` route). The Claude profile additionally writes a
//! transcript JSONL (the structured-observation substrate).

use std::fs::OpenOptions;
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::time::Duration;

use crate::script::{Script, Step};

const SPINNER: [&str; 4] = ["⠋", "⠙", "⠹", "⠸"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Profile {
    Generic,
    Claude,
}

#[derive(Debug, Clone)]
pub struct Options {
    pub label: String,
    pub profile: Profile,
    pub bracketed_paste: bool,
    pub transcript: Option<PathBuf>,
}

/// Run the script to completion (or until it hangs/crashes). Returns the process exit code.
pub fn run(script: &Script, opts: &Options) -> i32 {
    let mut out = std::io::stdout();
    let _ = write!(out, "\x1b[?1049h\x1b[2J\x1b[H"); // alternate screen + clear
    if opts.bracketed_paste {
        let _ = write!(out, "\x1b[?2004h"); // enable bracketed paste
    }
    let profile = match opts.profile {
        Profile::Generic => "generic",
        Profile::Claude => "claude",
    };
    let _ = writeln!(out, "┌─ fake-agent [{}] · profile={profile} ─┐", opts.label);
    let _ = out.flush();

    for step in &script.steps {
        match step {
            Step::Output { text } => {
                let _ = writeln!(out, "{text}");
                let _ = out.flush();
                transcript_append(opts, &json_line("assistant", text));
            }
            Step::Spinner { ticks } => {
                for i in 0..*ticks {
                    let _ = write!(out, "\r{} thinking… {}", SPINNER[(i as usize) % 4], i + 1);
                    let _ = out.flush();
                    std::thread::sleep(Duration::from_millis(80));
                }
                let _ = writeln!(out);
                let _ = out.flush();
            }
            Step::Bell => {
                let _ = write!(out, "\x07");
                let _ = out.flush();
            }
            Step::Permission { prompt } => {
                let _ = writeln!(out, "{prompt}");
                let _ = out.flush();
                let answer = read_line();
                let decision = matches!(answer.trim().chars().next(), Some('y') | Some('Y'));
                let _ = writeln!(out, "→ {}", if decision { "approved" } else { "denied" });
                let _ = out.flush();
            }
            Step::Question { text } => {
                let _ = writeln!(out, "QUESTION: {text}");
                let _ = out.flush();
                let _ = read_line();
            }
            Step::AwaitKeys { pattern } => loop {
                let line = read_line();
                if line.contains(pattern) {
                    break;
                }
            },
            Step::Idle { ms } => match ms {
                Some(ms) => std::thread::sleep(Duration::from_millis(*ms)),
                None => park_forever(),
            },
            Step::Hang => park_forever(),
            Step::Crash { code } => {
                // Abrupt: no alt-screen restore, no transcript stop — a real crash.
                std::process::exit(*code);
            }
            Step::Exit { code } => {
                finish(opts, &mut out);
                return *code;
            }
        }
    }
    finish(opts, &mut out);
    0
}

fn finish(opts: &Options, out: &mut std::io::Stdout) {
    transcript_append(opts, r#"{"type":"stop"}"#);
    let _ = write!(out, "\x1b[?2004l\x1b[?1049l"); // disable bracketed paste, leave alt screen
    let _ = out.flush();
}

fn park_forever() -> ! {
    loop {
        std::thread::park();
        std::thread::sleep(Duration::from_secs(3600));
    }
}

/// Read one line from stdin (the PTY), stripping bracketed-paste markers if present.
fn read_line() -> String {
    let mut line = String::new();
    let _ = std::io::stdin().lock().read_line(&mut line);
    line.replace("\u{1b}[200~", "").replace("\u{1b}[201~", "")
}

fn json_line(kind: &str, text: &str) -> String {
    format!(
        r#"{{"type":"{}","text":{}}}"#,
        kind,
        serde_json::to_string(text).unwrap_or_else(|_| "\"\"".into())
    )
}

fn transcript_append(opts: &Options, line: &str) {
    if opts.profile != Profile::Claude {
        return;
    }
    let Some(path) = &opts.transcript else { return };
    if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(path) {
        let _ = writeln!(f, "{line}");
    }
}
