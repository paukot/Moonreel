// SPDX-License-Identifier: GPL-3.0-or-later

//! The name of a downloaded file (docs/06-downloads.md, Naming). It fits the strictest
//! file system a library may lie on or be copied to: an exFAT or NTFS drive, an SD card, a
//! network share, another computer.

use std::path::Path;

use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode};
use moonreel_storage::settings::template::{Piece, Template, Token};
use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

const ENDING: &str = ".mp4";
/// Bytes. File systems take 255, some with an encryption on top 143.
const LONGEST: usize = 120;
/// Leaves room for the ending and for what tells two files apart.
const LONGEST_STEM: usize = 96;
/// Stands in a stored path until the quality is known. Never comes of a value: `<` is replaced.
const QUALITY: &str = "<quality>";
/// Stands for a value that is empty, until its brackets are gone with it.
const NOTHING: &str = "<>";

/// The names of a show that a template can ask for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ShowTitles {
    /// In the language that is set. Empty when nothing is known.
    pub title: String,
    pub romaji: Option<String>,
    pub english: Option<String>,
    pub year: Option<i32>,
}

/// What a file is of.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Subject<'a> {
    pub titles: &'a ShowTitles,
    pub show: AnilistId,
    pub episode: &'a EpisodeNumber,
    pub mode: Mode,
}

/// Where the file goes, inside the folder of the downloads. The quality is still open.
pub(crate) fn path_of(template: &Template, subject: Subject<'_>) -> String {
    let segments = template.segments();
    let mut path = String::new();
    for (place, pieces) in segments.iter().enumerate() {
        let is_file = place + 1 == segments.len();
        let longest = if is_file { LONGEST_STEM } else { LONGEST };
        if place > 0 {
            path.push('/');
        }
        path.push_str(&segment(pieces, subject, longest));
    }
    path + ENDING
}

/// Whether the quality has to be put in still.
pub(crate) fn is_open(path: &str) -> bool {
    path.contains(QUALITY)
}

/// Puts the quality in, `1080p` for what a source calls `1080` and nothing for a word like
/// `default`. Only what came of the template can hold its place.
pub(crate) fn with_quality(path: &str, quality: Option<&str>) -> String {
    let quality = quality.unwrap_or_default().trim();
    let digits = quality.trim_end_matches(['p', 'P']);
    let is_height = (3..=4).contains(&digits.len()) && digits.chars().all(|c| c.is_ascii_digit());
    let value = if is_height {
        format!("{digits}p")
    } else {
        NOTHING.into()
    };
    let filled = path.split('/').map(|segment| {
        if !segment.contains(QUALITY) {
            return segment.to_owned();
        }
        match segment.strip_suffix(ENDING) {
            Some(stem) => tidy(&stem.replace(QUALITY, &value)) + ENDING,
            None => tidy(&segment.replace(QUALITY, &value)),
        }
    });
    filled.collect::<Vec<_>>().join("/")
}

/// Two paths that are one file somewhere: exFAT, NTFS and most network shares do not tell cases
/// apart, and some computers not the forms of a letter.
pub(crate) fn key(path: &str) -> String {
    path.nfc().flat_map(char::to_lowercase).nfc().collect()
}

/// A name nobody has. `owner` says whose show the file with a name is of, which is another job's
/// or a known one. The addition is as plain as can be: the version against the same show, the
/// AniList ID against another.
pub(crate) fn apart(
    path: &str,
    show: AnilistId,
    mode: Mode,
    owner: impl Fn(&str) -> Option<AnilistId>,
) -> String {
    let stem = path.strip_suffix(ENDING).unwrap_or(path);
    let version = match mode {
        Mode::Sub => " (sub)",
        Mode::Dub => " (dub)",
    };
    let (mut has_version, mut has_id, mut number) = (false, false, 1_u32);
    loop {
        let mut name = stem.to_owned();
        if has_version {
            name.push_str(version);
        }
        if has_id {
            name.push_str(&format!(" [{}]", show.0));
        }
        if number > 1 {
            name.push_str(&format!(" ({number})"));
        }
        name.push_str(ENDING);
        match owner(&key(&name)) {
            None => return name,
            Some(other) if other == show && !has_version => has_version = true,
            Some(_) if !has_id => has_id = true,
            Some(_) if !has_version => has_version = true,
            // Only by chance: a title that looks like another with its addition.
            Some(_) => number = number.saturating_add(1),
        }
    }
}

/// The name of the video without its ending, for the files beside it.
pub(crate) fn stem(path: &Path) -> String {
    let name = path.file_stem().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

struct Part {
    text: String,
    kind: Kind,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Title,
    Text,
    Value,
}

fn segment(pieces: &[Piece], subject: Subject<'_>, longest: usize) -> String {
    let mut parts: Vec<Part> = pieces.iter().map(|piece| part(piece, subject)).collect();
    // The title is known from the folder too. The number of the episode is not.
    shorten(&mut parts, Kind::Title, longest);
    shorten(&mut parts, Kind::Text, longest);
    let whole: String = parts.iter().map(|part| part.text.as_str()).collect();
    tidy(cut(&whole, longest))
}

fn part(piece: &Piece, subject: Subject<'_>) -> Part {
    let titles = subject.titles;
    let of = |title: &Option<String>| title.clone().unwrap_or_else(|| titles.title.clone());
    let (kind, value) = match piece {
        Piece::Text(text) => {
            return Part {
                text: clean(text),
                kind: Kind::Text,
            };
        }
        Piece::Token(token) => match token {
            Token::Title => (Kind::Title, titles.title.clone()),
            Token::TitleRomaji => (Kind::Title, of(&titles.romaji)),
            Token::TitleEnglish => (Kind::Title, of(&titles.english)),
            Token::Episode(digits) => (Kind::Value, episode(subject.episode, *digits)),
            Token::Mode => (
                Kind::Value,
                match subject.mode {
                    Mode::Sub => "sub".into(),
                    Mode::Dub => "dub".into(),
                },
            ),
            Token::Quality => {
                return Part {
                    text: QUALITY.into(),
                    kind: Kind::Value,
                };
            }
            Token::Year => (
                Kind::Value,
                titles.year.map(|year| year.to_string()).unwrap_or_default(),
            ),
            Token::AnilistId => (Kind::Value, subject.show.0.to_string()),
        },
    };
    let value = clean(&value);
    let text = if value.trim().is_empty() {
        NOTHING.into()
    } else {
        value
    };
    Part { text, kind }
}

/// Fills up the whole number and keeps a fraction as it is.
fn episode(episode: &EpisodeNumber, digits: usize) -> String {
    let text = &episode.0;
    let whole = text.chars().take_while(char::is_ascii_digit).count();
    let missing = digits.saturating_sub(whole);
    "0".repeat(missing) + text
}

/// Shares the room that is left among the parts of this kind.
fn shorten(parts: &mut [Part], kind: Kind, longest: usize) {
    let whole: usize = parts.iter().map(|part| part.text.len()).sum();
    let of_kind = |part: &&mut Part| part.kind == kind;
    let count = parts.iter_mut().filter(of_kind).count();
    let own: usize = parts
        .iter_mut()
        .filter(of_kind)
        .map(|part| part.text.len())
        .sum();
    if whole <= longest || count == 0 {
        return;
    }
    let room = longest.saturating_sub(whole - own) / count;
    for part in parts.iter_mut().filter(of_kind) {
        part.text = cut(&part.text, room).to_owned();
    }
}

/// The beginning of a text, at most so many bytes, with every letter whole.
fn cut(text: &str, longest: usize) -> &str {
    let mut end = text.floor_char_boundary(longest);
    while end > 0 && end < text.len() {
        let (before, after) = text.split_at(end);
        let next = after.chars().next().is_some_and(belongs_to_the_one_before);
        let last = before.chars().next_back();
        if !next && last != Some('\u{200D}') {
            break;
        }
        end -= last.map_or(end, char::len_utf8);
    }
    &text[..end]
}

fn belongs_to_the_one_before(c: char) -> bool {
    is_combining_mark(c)
        || matches!(c, '\u{200C}' | '\u{200D}' | '\u{FE00}'..='\u{FE0F}' | '\u{1F3FB}'..='\u{1F3FF}')
}

/// Replaces what a file name cannot hold somewhere, and takes away what cannot be seen.
fn clean(text: &str) -> String {
    let visible = text.nfc().filter(|c| !is_invisible(*c));
    visible
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect()
}

/// A title as it stands in a file name made from it, by which the diagnostics export finds it.
pub fn as_a_file_name(title: &str) -> String {
    tidy(&clean(title))
}

/// Marks that only change how the text around them is drawn, and can make an ending look like
/// another one. The two joiners stay: emoji and some scripts are written with them.
fn is_invisible(c: char) -> bool {
    matches!(
        c,
        '\u{AD}'
            | '\u{61C}'
            | '\u{180E}'
            | '\u{200B}'
            | '\u{200E}'
            | '\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{206F}'
            | '\u{FEFF}'
            | '\u{FFF9}'..='\u{FFFB}'
            | '\u{E0000}'..='\u{E007F}'
    )
}

/// The last step for a segment, when its values are in.
fn tidy(segment: &str) -> String {
    let mut text = segment.to_owned();
    for (open, close) in [('(', ')'), ('[', ']'), ('{', '}')] {
        text = text.replace(&format!("{open}{NOTHING}{close}"), "");
    }
    let words = text.replace(NOTHING, "");
    let words: Vec<&str> = words.split_whitespace().collect();
    // Windows drops these at the end without a word, also on a share.
    let text = words.join(" ");
    let text = text.trim_end_matches(['.', ' ']);
    let base = text.split('.').next().unwrap_or_default().trim_end();
    match text.strip_prefix('.') {
        // A name that begins with a dot is a hidden one.
        Some(rest) => format!("_{rest}"),
        None if text.is_empty() => "_".into(),
        None if is_reserved(base) => format!("{base}_{}", &text[base.len()..]),
        None => text.into(),
    }
}

/// The names of devices, which Windows takes for them with any ending.
fn is_reserved(base: &str) -> bool {
    let base = base.to_uppercase();
    if matches!(
        base.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) {
        return true;
    }
    let number = base
        .strip_prefix("COM")
        .or_else(|| base.strip_prefix("LPT"));
    let mut number = number.unwrap_or_default().chars();
    matches!(number.next(), Some('1'..='9' | '¹' | '²' | '³')) && number.next().is_none()
}

#[cfg(test)]
#[path = "naming_test.rs"]
mod naming_test;
