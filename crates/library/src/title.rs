// SPDX-License-Identifier: GPL-3.0-or-later

//! What a title says: the name of a show, and which season and part of it.

use unicode_normalization::UnicodeNormalization;
use unicode_normalization::char::is_combining_mark;

/// The highest number at the end of a title that counts seasons: `Mob Psycho 100` is a name.
const MOST_SEASONS: u32 = 20;

/// How a title of a numbered entry compares with the one that is looked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fit {
    /// The same season and the same part.
    Same,
    /// "Part 2" where season 2 is looked for, or the other way round: releases and AniList
    /// often differ in what they call a second half.
    Alike,
    /// No number, where one is looked for: the first entry of the show.
    First,
    /// Another season or part.
    Other,
}

/// A title in parts, all of it normalized.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Title {
    pub name: String,
    pub season: Option<u32>,
    pub part: Option<u32>,
    /// A number that does not say what it counts, as in `Edgerunners 2`.
    pub number: Option<u32>,
}

impl Title {
    /// Reads `Season 3`, `3rd Season`, `S3`, `Part 2`, `Cour 2`, `III` or `2` off the end.
    pub fn parse(raw: &str) -> Self {
        let normalized = normalize_title(raw);
        let mut words: Vec<&str> = normalized.split_whitespace().collect();
        let mut title = Self {
            name: String::new(),
            season: None,
            part: None,
            number: None,
        };
        // Of "Part 1 & 2" the first counts.
        if let [_, .., "part", first, last] = words[..]
            && counted(first).is_some()
            && counted(last).is_some()
        {
            words.pop();
        }
        loop {
            match words[..] {
                [_, .., "season", number] if counted(number).is_some() => {
                    title.season = counted(number);
                    words.truncate(words.len() - 2);
                }
                [_, .., "part" | "cour", number] if counted(number).is_some() => {
                    title.part = counted(number);
                    words.truncate(words.len() - 2);
                }
                [_, .., number, "season"] if ordinal(number).is_some() => {
                    title.season = ordinal(number);
                    words.truncate(words.len() - 2);
                }
                [_, .., last] if last.strip_prefix('s').and_then(counted).is_some() => {
                    title.season = last.strip_prefix('s').and_then(counted);
                    words.pop();
                }
                [_, .., last]
                    if (title.season, title.part, title.number) == (None, None, None)
                        && counted(last).or_else(|| roman(last)).is_some() =>
                {
                    title.number = counted(last).or_else(|| roman(last));
                    words.pop();
                }
                _ => break,
            }
        }
        title.name = words.join(" ");
        title
    }

    /// The name with the number that is looked for, as AniList is asked.
    pub fn text(&self) -> String {
        let mut text = self.name.clone();
        for (word, number) in [("season", self.season), ("part", self.part)] {
            if let Some(number) = number.filter(|number| *number > 1) {
                text.push_str(&format!(" {word} {number}"));
            }
        }
        if let Some(number) = self.number {
            text.push_str(&format!(" {number}"));
        }
        text
    }

    /// Season and part, each 1 where nothing is said.
    fn place(&self) -> (u32, u32) {
        (
            self.season.or(self.number).unwrap_or(1).max(1),
            self.part.unwrap_or(1).max(1),
        )
    }

    /// Compares the numbers of `found` with those of this title, not the names.
    pub fn fit(&self, found: &Self) -> Fit {
        let (wanted, place) = (self.place(), found.place());
        if wanted == place {
            return Fit::Same;
        }
        let swapped = (place.1, place.0) == wanted;
        // A title that says both, or says "season", means just that.
        if swapped && (self.season.is_none() || found.season.is_none()) {
            return Fit::Alike;
        }
        if place == (1, 1) {
            Fit::First
        } else {
            Fit::Other
        }
    }

    /// Whether this is a later part of a season and no season of its own.
    pub fn continues_a_season(&self) -> bool {
        self.part.is_some_and(|part| part > 1)
    }
}

fn counted(word: &str) -> Option<u32> {
    word.parse()
        .ok()
        .filter(|number| (1..=MOST_SEASONS).contains(number))
}

fn ordinal(word: &str) -> Option<u32> {
    ["st", "nd", "rd", "th"]
        .iter()
        .find_map(|ending| word.strip_suffix(ending))
        .and_then(counted)
}

/// `V` and `X` alone are more often names than numbers.
fn roman(word: &str) -> Option<u32> {
    let numbers = ["ii", "iii", "iv", "vi", "vii", "viii", "ix"];
    let values = [2, 3, 4, 6, 7, 8, 9];
    let at = numbers.iter().position(|number| *number == word)?;
    Some(values[at])
}

/// A title without case, accents and signs. An apostrophe leaves nothing behind, as in the
/// names of files (`JoJos`); any other sign parts two words.
pub fn normalize_title(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.nfkd() {
        if ch.is_alphanumeric() {
            out.extend(ch.to_lowercase());
        } else if !is_combining_mark(ch)
            && !matches!(ch, '\'' | '\u{2019}' | '\u{2018}' | '\u{02bc}' | '`')
            && !out.ends_with(' ')
        {
            out.push(' ');
        }
    }
    out.trim().to_owned()
}
