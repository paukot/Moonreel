// SPDX-License-Identifier: GPL-3.0-or-later

//! What upstream's messages mean (docs/04-engine-ani-cli.md, Mapping upstream messages).

use moonreel_common::ids::Mode;
use moonreel_common::redact::Redactor;

use crate::error::EngineError;

/// What the table needs to know about the run that printed the message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Run {
    pub mode: Mode,
    /// The script was started with `-S`.
    pub selected: bool,
    /// The menu stand-in captured a list.
    pub captured: bool,
}

impl Run {
    /// Bridge mode has neither `-S` nor a menu.
    pub fn bridge(mode: Mode) -> Self {
        Self {
            mode,
            selected: false,
            captured: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Meaning {
    /// Nothing was found, which is not an error.
    Empty,
    /// The expected end of a run that only captures a list.
    ListCaptured,
    Error(EngineError),
}

/// The first row of the table that fits. None when no row does.
pub fn known_message(stderr: &str, run: Run) -> Option<Meaning> {
    let text = strip_ansi(stderr);
    let has = |pattern: &str| text.contains(pattern);
    let detail = || detail(&text);

    let error = if has("Blocked by cloudflare") {
        EngineError::CloudflareBlocked { detail: detail() }
    } else if has("Connection error: could not fetch") {
        EngineError::Network { detail: detail() }
    } else if let Some(status) = between(&text, "Request failed: HTTP ", " from") {
        EngineError::HttpStatus {
            status: status.to_owned(),
            detail: detail(),
        }
    } else if has("No results found!") {
        // The index came from a list, so there were results before.
        if !run.selected {
            return Some(Meaning::Empty);
        }
        EngineError::ResultShifted
    } else if has("Episodes not released yet!") {
        EngineError::NoEpisodes
    } else if has("No sources found for") {
        EngineError::NoSources { mode: run.mode }
    } else if has("Episode is released, but no valid sources!") {
        EngineError::NoValidSources
    } else if has("Episode not released!") {
        EngineError::EpisodeNotReleased
    } else if has("Invalid episode!") || has("Invalid range") || has("Out of range") {
        EngineError::InvalidEpisode
    } else if let Some(program) = between(&text, "Program ", " not found") {
        EngineError::DependencyMissing {
            program: program.to_owned(),
        }
    } else if has("Invalid anime selection") && run.selected {
        EngineError::ResultShifted
    } else if has("Invalid anime selection") || has("Invalid episode selection") {
        if run.captured {
            return Some(Meaning::ListCaptured);
        }
        EngineError::ParseFailed { detail: detail() }
    } else {
        return None;
    };
    Some(Meaning::Error(error))
}

/// The last row of the table: a failure that nothing explains.
pub fn unknown_failure(stderr: &str, code: Option<i32>) -> EngineError {
    let ended = match code {
        Some(code) => format!("exit {code}"),
        None => "ended by a signal".to_owned(),
    };
    let text = detail(&strip_ansi(stderr));
    EngineError::UpstreamFailed {
        detail: if text.is_empty() {
            ended
        } else {
            format!("{ended}: {text}")
        },
    }
}

/// The word between two pieces of text on one line.
fn between<'a>(text: &'a str, before: &str, after: &str) -> Option<&'a str> {
    text.lines().find_map(|line| {
        let (_, rest) = line.split_once(before)?;
        let (word, _) = rest.split_once(after)?;
        (!word.is_empty() && !word.contains(char::is_whitespace)).then_some(word)
    })
}

/// For logs and the diagnostics view: shortened addresses, and no more than a few lines.
fn detail(text: &str) -> String {
    const LONGEST: usize = 500;
    let text = Redactor::default().redact(text.trim());
    match text.char_indices().nth(LONGEST) {
        Some((end, _)) => format!("{}…", &text[..end]),
        None => text,
    }
}

/// Removes colours, cursor movements and carriage returns.
pub fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            '\r' => {}
            // ESC [ … ends with the first character from @ to ~. Any other is ESC and one more.
            '\u{1b}' => {
                if chars.next() == Some('[') {
                    chars.by_ref().find(|c| matches!(c, '@'..='~'));
                }
            }
            c => out.push(c),
        }
    }
    out
}
