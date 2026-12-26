// SPDX-License-Identifier: GPL-3.0-or-later

//! Titles in one form, so that two spellings of a name compare equal
//! (docs/08-metadata-and-trackers.md, Matching a source result to AniList).

use unicode_normalization::UnicodeNormalization;

/// A title taken apart. Season, part and year are numbers of their own and not words: as words
/// they would make a season and its sequel look nearly the same.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct NormalTitle {
    pub words: Vec<String>,
    pub season: Option<u32>,
    pub part: Option<u32>,
    pub year: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Marker {
    Season,
    Part,
}

/// Words whose number counts films or episodes, not seasons.
const COUNTED: [&str; 10] = [
    "movie", "film", "ova", "oad", "ona", "special", "specials", "episode", "volume", "vol",
];

pub(crate) fn normalise(title: &str) -> NormalTitle {
    let folded = fold(title);
    let (text, year) = without_tail(&folded);
    let mut normal = NormalTitle {
        year,
        ..NormalTitle::default()
    };
    let words = split(text);

    let mut at = 0;
    while at < words.len() {
        let Some((marker, number, length)) = marker(&words[at..]) else {
            normal.words.push(words[at].clone());
            at += 1;
            continue;
        };
        let field = match marker {
            Marker::Season => &mut normal.season,
            Marker::Part => &mut normal.part,
        };
        if *field.get_or_insert(number) != number {
            // A second, other number of the same kind: it stays part of the name.
            normal.words.extend_from_slice(&words[at..at + length]);
        }
        at += length;
    }
    if normal.words.is_empty() {
        // Nothing but markers: then they are the name.
        return NormalTitle {
            words,
            year,
            ..NormalTitle::default()
        };
    }

    if normal.year.is_none()
        && normal.words.len() > 1
        && let Some(year) = normal.words.last().and_then(|word| as_year(word))
    {
        normal.year = Some(year);
        normal.words.pop();
    }
    if normal.season.is_none()
        && let Some((at, number)) = bare_season(&normal.words)
    {
        normal.season = Some(number);
        normal.words.remove(at);
    }
    if normal.words.iter().any(|word| word != "the") {
        normal.words.retain(|word| word != "the");
    }
    normal
}

/// NFKC, lower case, and no accents on Latin letters. The accents are the combining marks up to
/// U+036F; those of Japanese lie elsewhere and tell letters apart.
fn fold(title: &str) -> String {
    title
        .nfkd()
        .flat_map(char::to_lowercase)
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .nfc()
        .collect()
}

/// Takes `(tv)`, `(dub)`, `(sub)` and a year in brackets off the end.
fn without_tail(text: &str) -> (&str, Option<u32>) {
    let mut text = text.trim();
    let mut year = None;
    while let Some(open) = text
        .ends_with([')', ']'])
        .then(|| text.rfind(['(', '[']))
        .flatten()
    {
        let before = text[..open].trim_end();
        let inside = text[open + 1..text.len() - 1].trim();
        let found = as_year(inside);
        let known = matches!(inside, "tv" | "dub" | "sub") || (found.is_some() && year.is_none());
        if before.is_empty() || !known {
            break;
        }
        year = year.or(found);
        text = before;
    }
    (text, year)
}

fn as_year(word: &str) -> Option<u32> {
    (word.len() == 4)
        .then(|| word.parse().ok())
        .flatten()
        .filter(|year| (1950..=2100).contains(year))
}

/// Whatever is neither letter nor digit parts two words, but for an apostrophe, which vanishes,
/// and the sign inside `2.0` and `1/2`.
fn split(text: &str) -> Vec<String> {
    let mut spaced = String::with_capacity(text.len());
    let mut before = None;
    let mut rest = text.chars().peekable();
    while let Some(c) = rest.next() {
        let digits_around = before.is_some_and(|c: char| c.is_ascii_digit())
            && rest.peek().is_some_and(char::is_ascii_digit);
        match c {
            _ if c.is_alphanumeric() => spaced.push(c),
            '.' if digits_around => spaced.push('.'),
            // ½ unfolds to the second sign.
            '/' | '\u{2044}' if digits_around => spaced.push('/'),
            '\'' | '’' | '‘' | '`' => {}
            '&' => spaced.push_str(" and "),
            '×' => spaced.push_str(" x "),
            _ => spaced.push(' '),
        }
        before = Some(c);
    }
    spaced.split_whitespace().map(str::to_owned).collect()
}

/// The marker these words start with, its number, and how many words it takes.
fn marker(words: &[String]) -> Option<(Marker, u32, usize)> {
    let first = words.first()?;
    if let Some(second) = words.get(1) {
        let pair = kind(first)
            .zip(count(second))
            .or_else(|| kind(second).zip(ordinal(first)));
        if let Some((marker, number)) = pair {
            return Some((marker, number, 2));
        }
    }
    // In one word: "s2", "season2".
    [
        ("season", Marker::Season),
        ("s", Marker::Season),
        ("part", Marker::Part),
        ("cour", Marker::Part),
    ]
    .into_iter()
    .find_map(|(name, marker)| Some((marker, digits(first.strip_prefix(name)?)?, 1)))
}

fn kind(word: &str) -> Option<Marker> {
    match word {
        "season" => Some(Marker::Season),
        "part" | "cour" => Some(Marker::Part),
        _ => None,
    }
}

fn digits(word: &str) -> Option<u32> {
    (word.len() <= 2 && word.bytes().all(|byte| byte.is_ascii_digit()))
        .then(|| word.parse().ok())
        .flatten()
        .filter(|number| *number > 0)
}

/// Neither I nor X: alone they are a word and a letter.
fn roman(word: &str) -> Option<u32> {
    Some(match word {
        "ii" => 2,
        "iii" => 3,
        "iv" => 4,
        "v" => 5,
        "vi" => 6,
        "vii" => 7,
        "viii" => 8,
        "ix" => 9,
        _ => return None,
    })
}

/// The number after "season" or "part".
fn count(word: &str) -> Option<u32> {
    const NAMES: [&str; 10] = [
        "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
    ];
    digits(word)
        .or_else(|| roman(word))
        .or_else(|| place(&NAMES, word))
}

/// The number before "season" or "part".
fn ordinal(word: &str) -> Option<u32> {
    const NAMES: [&str; 10] = [
        "first", "second", "third", "fourth", "fifth", "sixth", "seventh", "eighth", "ninth",
        "tenth",
    ];
    ["st", "nd", "rd", "th"]
        .into_iter()
        .find_map(|ending| digits(word.strip_suffix(ending)?))
        .or_else(|| place(&NAMES, word))
}

fn place(names: &[&str], word: &str) -> Option<u32> {
    let at = names.iter().position(|name| *name == word)?;
    u32::try_from(at + 1).ok()
}

/// A number that stands alone counts seasons, as in "Overlord II" and "Psycho-Pass 2". Not as
/// the first word ("7 Seeds"), and not after "movie". Where it belongs to the name after all,
/// as in "Persona 5 the Animation", it does so on both sides, and equal it stays.
fn bare_season(words: &[String]) -> Option<(usize, u32)> {
    (1..words.len()).rev().find_map(|at| {
        let number = roman(&words[at]).or_else(|| {
            digits(&words[at]).filter(|number| *number <= 20 && !words[at].starts_with('0'))
        })?;
        (!COUNTED.contains(&words[at - 1].as_str())).then_some((at, number))
    })
}

#[cfg(test)]
#[path = "normalize_test.rs"]
mod normalize_test;
