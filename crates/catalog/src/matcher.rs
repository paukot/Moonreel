// SPDX-License-Identifier: GPL-3.0-or-later

//! Which AniList show a source's title means (docs/08-metadata-and-trackers.md, Matching a
//! source result to AniList). Pure: whoever calls it brings the candidates.
//!
//! A wrong match files progress under another show, so every doubt lowers the score. A factor
//! below [`MATCHED`] rules a sure match out, however alike the words are.

use moonreel_common::ids::AnilistId;
use strsim::normalized_damerau_levenshtein;

use crate::normalize::{NormalTitle, normalise};

/// From here on a match is sure, if it is also ahead of the next one by [`LEAD`].
const MATCHED: f64 = 0.92;
const LEAD: f64 = 0.05;
const TENTATIVE: f64 = 0.75;

/// Two words this alike are one word spelled in two ways.
const SAME_WORD: f64 = 0.8;

/// One side has a word more, which is how a sequel without a number differs.
const EXTRA_WORD: f64 = 0.9;
/// The season, the year or a number in the name differs: another show.
const ANOTHER_SHOW: f64 = 0.7;
const ANOTHER_PART: f64 = 0.8;
/// "Part 2" here and "season 2" there: some name the one as the other.
const PART_FOR_SEASON: f64 = 0.85;
/// The source ends in signs that the candidate's title lacks: "K-ON!!" and "K-ON!".
const OTHER_SIGNS: f64 = 0.9;
/// A respelt word, while another candidate has it as the source writes it.
const RESPELT: f64 = 0.8;
/// The source names the year of a later season, which may be that of the first one.
const LATER_SEASON: f64 = 0.9;
/// The source says "season 1", "part 1" or a year, and the candidate does not.
const ONLY_IN_SOURCE: f64 = 0.94;
/// The other way round. Within [`LEAD`] of 1, so that a remake with its year and the first
/// show without one stay a near tie.
const ONLY_IN_CANDIDATE: f64 = 0.97;

/// A show AniList offers for a title.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub id: AnilistId,
    /// Romaji, English and synonyms. Sources give no Japanese titles.
    pub titles: Vec<String>,
    /// When it was first shown.
    pub year: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Match {
    Matched {
        id: AnilistId,
        confidence: f64,
    },
    /// Likely, and to be checked by the user.
    Tentative {
        id: AnilistId,
        confidence: f64,
    },
    Unmatched,
}

/// The show `title` means, out of what AniList answered for it. No candidates, as when AniList
/// cannot be reached, is no match.
pub fn find_match(title: &str, candidates: &[Candidate]) -> Match {
    let as_written = |title: &str| title.trim().to_lowercase();
    let written = as_written(title);
    let source = normalise(title);
    let shows: Vec<(&Candidate, Vec<NormalTitle>)> = candidates
        .iter()
        .map(|show| {
            (
                show,
                show.titles.iter().map(|title| normalise(title)).collect(),
            )
        })
        .collect();

    let mut scores: Vec<(AnilistId, f64, bool)> = shows
        .iter()
        .map(|(show, titles)| {
            let elsewhere = |word: &String| {
                shows.iter().any(|(other, titles)| {
                    other.id != show.id && titles.iter().any(|title| title.words.contains(word))
                })
            };
            let best = titles
                .iter()
                .map(|title| score(&source, title, show.year, &elsewhere))
                .fold(0.0, f64::max);
            let equal = show.titles.iter().any(|title| as_written(title) == written);
            (show.id, best, equal)
        })
        .collect();
    // In a tie the title that is spelled the same comes first. The sort is stable, so that
    // otherwise AniList's order stays, which is by relevance.
    scores.sort_by(|a, b| b.1.total_cmp(&a.1).then(b.2.cmp(&a.2)));

    let Some(&(id, best, _)) = scores.first() else {
        return Match::Unmatched;
    };
    let runner_up = scores
        .iter()
        .find(|(other, ..)| *other != id)
        .map_or(0.0, |(_, score, _)| *score);
    decide(id, best, runner_up)
}

/// The other way round: which of a source's results is the show. Only a sure one counts, and of
/// several the one that is spelled like a title of the show.
pub(crate) fn find_result(show: &Candidate, results: &[String]) -> Option<usize> {
    let titles: Vec<_> = show.titles.iter().map(|title| normalise(title)).collect();
    let mut sure: Vec<(usize, f64)> = results
        .iter()
        .enumerate()
        .map(|(at, result)| {
            let result = normalise(result);
            let best = titles
                .iter()
                .map(|title| score(&result, title, show.year, &|_| false))
                .fold(0.0, f64::max);
            (at, best)
        })
        .collect();
    let best = sure.iter().map(|(_, score)| *score).fold(0.0, f64::max);
    if best < MATCHED {
        return None;
    }
    // One that is close but not sure is as much of a doubt.
    sure.retain(|(_, score)| best - score < LEAD - 1e-9);
    if let [(at, _)] = sure[..] {
        return Some(at);
    }
    let is_spelled_the_same = |at: usize| {
        let result = results[at].trim().to_lowercase();
        let mut titles = show.titles.iter();
        titles.any(|title| title.trim().to_lowercase() == result)
    };
    let mut same = sure.iter().filter(|(at, _)| is_spelled_the_same(*at));
    let (at, _) = same.next()?;
    same.next().is_none().then_some(*at)
}

/// The table of docs/08.
fn decide(id: AnilistId, best: f64, runner_up: f64) -> Match {
    // 0.97 - 0.92 is a hair below 0.05 in binary.
    let ahead = best - runner_up >= LEAD - 1e-9;
    if best >= MATCHED && ahead {
        Match::Matched {
            id,
            confidence: best,
        }
    } else if best >= TENTATIVE {
        Match::Tentative {
            id,
            confidence: best,
        }
    } else {
        Match::Unmatched
    }
}

/// How well a title fits, from 0 to 1. `shown` is the year of its show, and `elsewhere` says
/// whether another candidate has a word.
fn score(
    source: &NormalTitle,
    title: &NormalTitle,
    shown: Option<u32>,
    elsewhere: &dyn Fn(&String) -> bool,
) -> f64 {
    let (alike, respelt) = words(&source.words, &title.words);
    let spelling = if respelt.into_iter().any(elsewhere) {
        RESPELT
    } else {
        1.0
    };
    alike
        * seasons(source, title)
            .min(years(source, title, shown))
            .min(signs(source, title))
            .min(spelling)
}

/// How alike two names are. 1 for equal ones, spaces aside; otherwise twice the letters the
/// words have in common by the letters of both. With it the words of `a` that `b` spells in
/// another way.
fn words<'a>(a: &'a [String], b: &[String]) -> (f64, Vec<&'a String>) {
    let mut respelt = Vec::new();
    if a.is_empty() || b.is_empty() {
        return (0.0, respelt);
    }
    // The numbers one by one: "1 1" is not "11".
    if numbers(a) == numbers(b) && a.concat() == b.concat() {
        return (1.0, respelt);
    }

    let mut left: Vec<&String> = b.iter().collect();
    let mut alone = Vec::new();
    let mut common = 0.0;
    // Equal words first, so that a word alike does not take the place of an equal one.
    for word in a {
        match left.iter().position(|other| *other == word) {
            Some(at) => {
                left.swap_remove(at);
                common += 2.0 * length(word);
            }
            None => alone.push(word),
        }
    }
    alone.retain(|&word| {
        let best = left
            .iter()
            .enumerate()
            .filter(|(_, other)| !has_digit(word) && !has_digit(other))
            .map(|(at, other)| (at, normalized_damerau_levenshtein(word, other)))
            .filter(|(_, alike)| *alike >= SAME_WORD)
            .max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((at, alike)) = best {
            common += alike * (length(word) + length(left.swap_remove(at)));
            respelt.push(word);
        }
        best.is_none()
    });

    let ratio = common / a.iter().chain(b).map(|word| length(word)).sum::<f64>();
    let mut extra = alone.into_iter().chain(left).peekable();
    let extra = if extra.peek().is_none() {
        1.0
    } else if extra.any(|word| has_digit(word)) {
        ANOTHER_SHOW
    } else {
        EXTRA_WORD
    };
    (ratio * extra, respelt)
}

fn length(word: &str) -> f64 {
    word.chars().count() as f64
}

fn has_digit(word: &str) -> bool {
    word.contains(|c: char| c.is_ascii_digit())
}

fn numbers(words: &[String]) -> Vec<&String> {
    let mut numbers: Vec<_> = words.iter().filter(|word| has_digit(word)).collect();
    numbers.sort();
    numbers
}

/// The first season and the first part mostly go without a number.
fn seasons(source: &NormalTitle, title: &NormalTitle) -> f64 {
    let first = |number: Option<u32>| number.unwrap_or(1);
    let swapped = |a: &NormalTitle, b: &NormalTitle| {
        a.part.is_some() && a.part == b.season && a.season.is_none() && b.part.is_none()
    };
    if swapped(source, title) || swapped(title, source) {
        PART_FOR_SEASON
    } else if first(source.season) != first(title.season) {
        ANOTHER_SHOW
    } else if first(source.part) != first(title.part) {
        ANOTHER_PART
    } else {
        one_sided(source.season, title.season).min(one_sided(source.part, title.part))
    }
}

/// `shown` stands in where the candidate's title has no year. AniList files a show that starts
/// in December under the next year, so one year apart proves nothing. A later season has a later
/// year than the one that names the show, as in "Fruits Basket (2019) Season 3".
fn years(source: &NormalTitle, title: &NormalTitle, shown: Option<u32>) -> f64 {
    let later_season = title.year.is_none() && source.season.is_some_and(|season| season > 1);
    match (source.year, title.year.or(shown)) {
        (Some(source), Some(year)) => match source.abs_diff(year) {
            0 => 1.0,
            1 => ONLY_IN_SOURCE,
            _ if later_season && year > source => LATER_SEASON,
            _ => ANOTHER_SHOW,
        },
        _ => one_sided(source.year, title.year),
    }
}

/// One way only: many leave the signs out, and few add any.
fn signs(source: &NormalTitle, title: &NormalTitle) -> f64 {
    if source.ending.is_empty() || source.ending == title.ending {
        1.0
    } else {
        OTHER_SIGNS
    }
}

fn one_sided(source: Option<u32>, candidate: Option<u32>) -> f64 {
    match (source, candidate) {
        (Some(_), None) => ONLY_IN_SOURCE,
        (None, Some(_)) => ONLY_IN_CANDIDATE,
        _ => 1.0,
    }
}

#[cfg(test)]
#[path = "matcher_test.rs"]
mod matcher_test;
