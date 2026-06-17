//! The `fake-agent` run loop — a real TTY app, deterministic in what it emits.
//!
//! Enters the alternate screen, (optionally) enables bracketed paste, prints a banner, then walks
//! the script. Output is captured by the daemon via `capture-pane`; prompts block on stdin exactly
//! as a real CLI does (the human/daemon `send-keys` route). The Claude profile additionally writes a
//! transcript JSONL (the structured-observation substrate).
//!
//! When a [`Cassette`] is supplied the script's *steps* still drive the sequence and failure modes,
//! but the rendered fidelity (ready frame, working frames, permission prompt + grammar, transcript)
//! comes from the recording — so the binary reproduces a real CLI's observable behavior rather than a
//! hand-authored guess.

use std::cell::Cell;
use std::fs::OpenOptions;
use std::io::{BufRead, Write};
use std::path::PathBuf;
use std::time::Duration;

use orc_cassette::{AwaitingKind, Cassette, GrammarRule};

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
    /// A recording whose real-derived frames/grammar/transcript replace the built-in fidelity.
    pub cassette: Option<Cassette>,
    /// The additive system-prompt addendum (`--append-system-prompt`, the claude contract). Surfaced
    /// deterministically as a `[persona] …` banner line so injection is observable at the pane.
    pub persona: Option<String>,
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
    // SGR-colored, box-drawn banner: genuine SGR/CSI + multibyte glyphs into the real pane, so the
    // durable `pipe-pane` log carries the raw VT bytes the terminal-stream tail broadcasts (BF-4).
    let _ = writeln!(
        out,
        "\x1b[36m┌─ fake-agent [{}] · profile={profile} ─┐\x1b[0m",
        opts.label
    );
    if let Some(persona) = &opts.persona {
        // Surface the received addendum (first line) so persona injection is pane-observable.
        let first = persona.lines().next().unwrap_or_default();
        let _ = writeln!(out, "[persona] {first}");
    }
    // Real-derived ready frame (the prompt box), so the adapter's ready signature is observable.
    if let Some(cassette) = &opts.cassette {
        let _ = writeln!(out, "{}", cassette.ready.render);
    }
    let _ = out.flush();

    // Index into the cassette's recorded transcript lines, consumed as the turn progresses.
    let transcript_cursor = Cell::new(0usize);

    for step in &script.steps {
        match step {
            Step::Output { text } => {
                let _ = writeln!(out, "{text}");
                let _ = out.flush();
                emit_transcript_line(opts, &transcript_cursor, text);
            }
            Step::Signal { signal } => {
                // The structured domain-signal channel (distinct from liveness output): the marker
                // line IS the union's own serde shape — the format recorded from the real CLI —
                // so the supervisor's one classifier parses it directly.
                let _ = writeln!(out, "[signal] {:?}", signal.tag());
                let _ = out.flush();
                if let Ok(line) = serde_json::to_string(signal) {
                    transcript_append(opts, &line);
                }
            }
            Step::Spinner { ticks } => {
                let frames = cassette_working(opts);
                for i in 0..*ticks {
                    match &frames {
                        Some(fr) if !fr.is_empty() => {
                            let _ = write!(out, "\r{}", fr[(i as usize) % fr.len()]);
                        }
                        _ => {
                            // SGR-colored spinner (emitted after pane birth, so it lands in the
                            // durable `pipe-pane` log) with a multibyte glyph + ellipsis — the raw VT
                            // bytes the terminal-stream tail carries (BF-4).
                            let _ = write!(
                                out,
                                "\r\x1b[33m{} thinking… {}\x1b[0m",
                                SPINNER[(i as usize) % 4],
                                i + 1
                            );
                        }
                    }
                    let _ = out.flush();
                    std::thread::sleep(Duration::from_millis(80));
                }
                // Clear the spinner line when the spin ends, exactly as a real TUI does — so a stale
                // spinner glyph never lingers on screen and gets misread as still-working.
                let _ = write!(out, "\r\x1b[2K");
                let _ = out.flush();
            }
            Step::Bell => {
                let _ = write!(out, "\x07");
                let _ = out.flush();
            }
            Step::Usage { micro_usd, tokens } => {
                // The `result`-shaped transcript line Claude appends with cost + token usage (3c) —
                // the substrate the supervisor classifies into a `CostObserved`. micro-dollars → USD.
                let cost_usd = *micro_usd as f64 / 1_000_000.0;
                transcript_append(
                    opts,
                    &format!(
                        r#"{{"type":"result","total_cost_usd":{cost_usd},"usage":{{"output_tokens":{tokens}}}}}"#
                    ),
                );
            }
            Step::Permission { prompt } => {
                run_prompt(opts, &mut out, AwaitingKind::Permission, prompt);
            }
            Step::Menu { prompt } => {
                run_prompt(opts, &mut out, AwaitingKind::Menu, prompt);
            }
            Step::Question { text } => {
                run_prompt(
                    opts,
                    &mut out,
                    AwaitingKind::Question,
                    &format!("QUESTION: {text}"),
                );
            }
            Step::AwaitKeys { pattern } => {
                // Read whole *submissions* — a bracketed paste is buffered as one block and submitted
                // only on the trailing Enter, so a multi-line prompt never submits line-by-line.
                // A real CLI marks the turn boundary in its transcript when it returns to its
                // prompt — mirror that (the structured substrate must read TurnComplete here, or a
                // readiness-gated delivery would see a forever-Producing transcript).
                transcript_append(opts, r#"{"type":"stop"}"#);
                let _ = writeln!(out, "fake-agent ready for input");
                let _ = out.flush();
                loop {
                    match read_submission() {
                        Some(s) if s.contains(pattern) => break,
                        Some(_) => continue,
                        None => break,
                    }
                }
                let _ = writeln!(out, "received submission");
                let _ = out.flush();
            }
            Step::Idle { ms } => {
                // An idle CLI has completed its turn — the transcript says so (real-CLI fidelity).
                transcript_append(opts, r#"{"type":"stop"}"#);
                match ms {
                    Some(ms) => std::thread::sleep(Duration::from_millis(*ms)),
                    None => park_forever(),
                }
            }
            Step::Hang => park_forever(),
            Step::Crash { code } => {
                // Abrupt: no alt-screen restore, no transcript stop — a real crash.
                std::process::exit(*code);
            }
            Step::Exit { code } => {
                finish(opts, &transcript_cursor, &mut out);
                return *code;
            }
        }
    }
    finish(opts, &transcript_cursor, &mut out);
    0
}

/// Render a permission/question prompt and block for the answer. With a cassette, render the recorded
/// prompt frame and recognize the answer via the recorded grammar (closing the loop the write path
/// drives), printing the matched rule's `resolved_signature` so the answer is verifiable.
fn run_prompt(
    opts: &Options,
    out: &mut std::io::Stdout,
    kind: AwaitingKind,
    fallback_prompt: &str,
) {
    let recorded = opts.cassette.as_ref().and_then(|c| c.prompt(kind).cloned());
    match recorded {
        Some(prompt) => {
            let _ = writeln!(out, "{}", prompt.frame.render);
            let _ = out.flush();
            let input = read_line();
            let input = input.trim();
            match match_grammar(&prompt.grammar, input) {
                Some(rule) if !rule.resolved_signature.is_empty() => {
                    let _ = writeln!(out, "{}", rule.resolved_signature);
                }
                Some(_) => {
                    let _ = writeln!(out, "→ accepted: {input}");
                }
                // An answer outside the recorded grammar — the real CLI would not act; we echo so the
                // write path's post-answer verification fails (driving fail-safe-to-human).
                None => {
                    let _ = writeln!(out, "→ unrecognized input");
                }
            }
            let _ = out.flush();
        }
        None => {
            // No cassette: the built-in y/N behavior (still a real prompt that blocks on stdin).
            let _ = writeln!(out, "{fallback_prompt}");
            let _ = out.flush();
            let answer = read_line();
            if kind == AwaitingKind::Permission {
                let decision = matches!(answer.trim().chars().next(), Some('y') | Some('Y'));
                let _ = writeln!(out, "→ {}", if decision { "approved" } else { "denied" });
                let _ = out.flush();
            }
        }
    }
}

/// Find the grammar rule whose keystrokes (minus the trailing submit key) the supervisor sent.
fn match_grammar<'a>(grammar: &'a [GrammarRule], input: &str) -> Option<&'a GrammarRule> {
    grammar.iter().find(|rule| {
        let typed: String = rule
            .keys
            .iter()
            .filter(|k| !is_submit_key(k))
            .cloned()
            .collect::<Vec<_>>()
            .join("");
        typed == input
    })
}

fn is_submit_key(key: &str) -> bool {
    matches!(key, "Enter" | "C-m" | "\r" | "\n")
}

fn cassette_working(opts: &Options) -> Option<Vec<String>> {
    opts.cassette
        .as_ref()
        .map(|c| c.working.iter().map(|f| f.render.clone()).collect())
}

fn finish(opts: &Options, transcript_cursor: &Cell<usize>, out: &mut std::io::Stdout) {
    // Drain any remaining recorded transcript lines, then the turn-stop marker + hooks.
    if let (Profile::Claude, Some(cassette)) = (opts.profile, &opts.cassette) {
        if let Some(structured) = &cassette.structured {
            for line in structured.transcript.iter().skip(transcript_cursor.get()) {
                transcript_append(opts, line);
            }
            for hook in &structured.hooks {
                transcript_append(opts, hook);
            }
        }
    }
    transcript_append(opts, r#"{"type":"stop"}"#);
    let _ = write!(out, "\x1b[?2004l\x1b[?1049l"); // disable bracketed paste, leave alt screen
    let _ = out.flush();
}

/// Emit one transcript line for an output step: the next recorded line if a cassette supplies one,
/// otherwise a synthetic assistant line.
fn emit_transcript_line(opts: &Options, transcript_cursor: &Cell<usize>, text: &str) {
    if let Some(cassette) = &opts.cassette {
        if let Some(structured) = &cassette.structured {
            let i = transcript_cursor.get();
            if let Some(line) = structured.transcript.get(i) {
                transcript_append(opts, line);
                transcript_cursor.set(i + 1);
                return;
            }
        }
    }
    transcript_append(opts, &json_line("assistant", text));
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

/// Read one *submission* from the PTY. A **bracketed paste** (`ESC[200~ … ESC[201~`) is accumulated
/// as a single block across its interior newlines and returned only once the closing `201~` line is
/// terminated — which, with `paste-buffer -p` + a separate `send-keys Enter`, happens on the
/// **explicit submit keystroke**. So a multi-line prompt never submits line-by-line. A plain typed
/// line (no markers) is a submission on its own Enter. Returns `None` on EOF.
fn read_submission() -> Option<String> {
    let stdin = std::io::stdin();
    let mut guard = stdin.lock();
    let mut acc = String::new();
    let mut in_paste = false;
    loop {
        let mut line = String::new();
        if guard.read_line(&mut line).unwrap_or(0) == 0 {
            return (in_paste || !acc.is_empty()).then_some(acc);
        }
        let has_start = line.contains("\u{1b}[200~");
        let has_end = line.contains("\u{1b}[201~");
        let cleaned = line.replace("\u{1b}[200~", "").replace("\u{1b}[201~", "");
        if has_start {
            in_paste = true;
        }
        if in_paste {
            acc.push_str(&cleaned);
            if has_end {
                // The paste block is complete; its closing line was terminated by the explicit submit.
                return Some(acc.trim_end().to_string());
            }
            // Otherwise keep accumulating across interior newlines — no premature submit.
        } else {
            // A plain typed line submits on its own Enter.
            return Some(cleaned.trim_end().to_string());
        }
    }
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
