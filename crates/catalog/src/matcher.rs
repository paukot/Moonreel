// SPDX-License-Identifier: GPL-3.0-or-later

//! Which AniList show a source's title means (docs/08-metadata-and-trackers.md, Matching a
//! source result to AniList). Pure: whoever calls it brings the candidates.
//!
//! A wrong match files progress under another show, so every doubt lowers the score. A factor
//! below [`MATCHED`] rules a sure match out, however alike the words are.

use std::cmp::Ordering;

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
    let title = normalise(title);
    let mut scores: Vec<(AnilistId, f64)> = candidates
        .iter()
        .map(|candidate| (candidate.id, score(&title, candidate)))
        .collect();
    // Stable: among equals AniList's order stays, which is by relevance.
    scores.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(Ordering::Equal));

    let Some(&(id, best)) = scores.first() else {
        return Match::Unmatched;
    };
    let runner_up = scores
        .iter()
        .find(|(other, _)| *other != id)
        .map_or(0.0, |(_, score)| *score);
    decide(id, best, runner_up)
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

/// How well the candidate's best title fits, from 0 to 1.
fn score(source: &NormalTitle, candidate: &Candidate) -> f64 {
    candidate
        .titles
        .iter()
        .map(|title| {
            let title = normalise(title);
            let doubt = seasons(source, &title).min(years(source, &title, candidate.year));
            words(&source.words, &title.words) * doubt
        })
        .fold(0.0, f64::max)
}

/// How alike two names are. 1 for equal ones, spaces aside; otherwise twice the letters the
/// words have in common by the letters of both.
fn words(a: &[String], b: &[String]) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    if numbers(a) == numbers(b) && a.concat() == b.concat() {
        return 1.0;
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
    alone.retain(|word| {
        let best = left
            .iter()
            .enumerate()
            .filter(|(_, other)| !has_digit(word) && !has_digit(other))
            .map(|(at, other)| (at, normalized_damerau_levenshtein(word, other)))
            .filter(|(_, alike)| *alike >= SAME_WORD)
            .max_by(|a, b| a.1.total_cmp(&b.1));
        if let Some((at, alike)) = best {
            common += alike * (length(word) + length(left.swap_remove(at)));
        }
        best.is_none()
    });

    let ratio = common / a.iter().chain(b).map(|word| length(word)).sum::<f64>();
    let mut extra = alone.into_iter().chain(left).peekable();
    if extra.peek().is_none() {
        ratio
    } else if extra.any(|word| has_digit(word)) {
        ratio * ANOTHER_SHOW
    } else {
        ratio * EXTRA_WORD
    }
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
/// in December under the next year, so one year apart proves nothing.
fn years(source: &NormalTitle, title: &NormalTitle, shown: Option<u32>) -> f64 {
    match (source.year, title.year.or(shown)) {
        (Some(source), Some(year)) => match source.abs_diff(year) {
            0 => 1.0,
            1 => ONLY_IN_SOURCE,
            _ => ANOTHER_SHOW,
        },
        _ => one_sided(source.year, title.year),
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
