// SPDX-License-Identifier: GPL-3.0-or-later

//! What the source gives out as subtitles. ffmpeg makes an empty track of an error page and says
//! that all is well, so the text is looked at before (docs/06-downloads.md, Finish).

use std::io;
use std::path::Path;

use tokio::fs;

/// A text of an episode has some ten thousand bytes, one with much styling some hundred thousand.
pub(crate) const LARGEST: usize = 5 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Vtt,
    Srt,
    Ass,
}

impl Kind {
    pub const ALL: [Self; 3] = [Self::Vtt, Self::Srt, Self::Ass];

    /// The ending of a file.
    pub fn ending(self) -> &'static str {
        match self {
            Self::Vtt => "vtt",
            Self::Srt => "srt",
            Self::Ass => "ass",
        }
    }

    /// The name ffmpeg has for it.
    pub fn format(self) -> &'static str {
        match self {
            Self::Vtt => "webvtt",
            Self::Srt => "srt",
            Self::Ass => "ass",
        }
    }

    /// The name of the subtitles in a job folder.
    pub fn file(self) -> String {
        format!("subs.{}", self.ending())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Subtitles {
    pub kind: Kind,
    pub text: String,
}

impl Subtitles {
    /// None for anything without a single line to show.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let text = decoded(bytes);
        let has = |start: &str| {
            text.lines()
                .any(|line| line.trim_start().starts_with(start))
        };
        let kind = if has("[Script Info]") || has("Dialogue:") {
            has("Dialogue:").then_some(Kind::Ass)?
        } else {
            text.lines().find(|line| is_timing(line))?;
            if text.trim_start().starts_with("WEBVTT") {
                Kind::Vtt
            } else {
                Kind::Srt
            }
        };
        Some(Self { kind, text })
    }

    pub async fn write(&self, folder: &Path) -> io::Result<()> {
        fs::write(folder.join(self.kind.file()), &self.text).await
    }

    /// Those that [`Self::write`] has left in a job folder.
    pub async fn found_in(folder: &Path) -> Option<Self> {
        for kind in Kind::ALL {
            if let Ok(text) = fs::read_to_string(folder.join(kind.file())).await {
                return Some(Self { kind, text });
            }
        }
        None
    }
}

/// `00:01.000 --> 00:02.000`. An HTML page has arrows too, at the end of its comments.
fn is_timing(line: &str) -> bool {
    let is_time = |text: &str| {
        text.contains(':')
            && text
                .chars()
                .all(|c| c.is_ascii_digit() || ":.,".contains(c))
    };
    line.split_once("-->").is_some_and(|(from, to)| {
        is_time(from.trim()) && to.split_whitespace().next().is_some_and(is_time)
    })
}

fn decoded(bytes: &[u8]) -> String {
    let wide = |rest: &[u8], from: fn([u8; 2]) -> u16| {
        let units = rest.as_chunks::<2>().0.iter().map(|pair| from(*pair));
        char::decode_utf16(units)
            .map(|unit| unit.unwrap_or(char::REPLACEMENT_CHARACTER))
            .collect()
    };
    match bytes {
        [0xFF, 0xFE, rest @ ..] => wide(rest, u16::from_le_bytes),
        [0xFE, 0xFF, rest @ ..] => wide(rest, u16::from_be_bytes),
        [0xEF, 0xBB, 0xBF, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        _ => std::str::from_utf8(bytes).map_or_else(
            // ffmpeg would leave out every line with such a byte.
            |_| bytes.iter().map(|byte| windows_1252(*byte)).collect(),
            Into::into,
        ),
    }
}

fn windows_1252(byte: u8) -> char {
    const FROM_80: [char; 32] = [
        '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8D}', 'Ž',
        '\u{8F}', '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9D}',
        'ž', 'Ÿ',
    ];
    match byte {
        0x80..=0x9F => FROM_80[usize::from(byte - 0x80)],
        _ => byte.into(),
    }
}

#[cfg(test)]
#[path = "subtitles_test.rs"]
mod subtitles_test;
