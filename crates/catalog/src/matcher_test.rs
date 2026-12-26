// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::ids::AnilistId;

use super::{Candidate, Match, decide, find_match, score, words};
use crate::normalize::normalise;

const ID: AnilistId = AnilistId(1);

fn candidate(id: u32, titles: &[&str]) -> Candidate {
    Candidate {
        id: AnilistId(id),
        titles: titles.iter().map(|title| (*title).to_owned()).collect(),
        year: None,
    }
}

fn score_of(source: &str, title: &str) -> f64 {
    score(&normalise(source), &candidate(1, &[title]))
}

/// The table of docs/08, row by row, with both sides of each limit.
#[test]
fn the_decision_table() {
    let matched = |confidence| Match::Matched { id: ID, confidence };
    let tentative = |confidence| Match::Tentative { id: ID, confidence };
    for (best, runner_up, expected) in [
        // At least 0.92 and at least 0.05 ahead.
        (1.0, 0.0, matched(1.0)),
        (1.0, 0.95, matched(1.0)),
        (0.97, 0.92, matched(0.97)),
        (0.92, 0.87, matched(0.92)),
        // Between 0.75 and 0.92.
        (0.919, 0.0, tentative(0.919)),
        (0.75, 0.0, tentative(0.75)),
        (0.8, 0.8, tentative(0.8)),
        // A near tie.
        (1.0, 1.0, tentative(1.0)),
        (1.0, 0.951, tentative(1.0)),
        (0.92, 0.871, tentative(0.92)),
        // Below 0.75, a tie included.
        (0.749, 0.0, Match::Unmatched),
        (0.749, 0.749, Match::Unmatched),
        (0.0, 0.0, Match::Unmatched),
    ] {
        assert_eq!(decide(ID, best, runner_up), expected, "{best} {runner_up}");
    }
}

/// The last row's "AniList unreachable".
#[test]
fn no_candidates_are_no_match() {
    assert_eq!(find_match("Cowboy Bebop", &[]), Match::Unmatched);
    assert_eq!(
        find_match("Cowboy Bebop", &[candidate(1, &[])]),
        Match::Unmatched
    );
}

#[test]
fn an_entry_listed_twice_does_not_tie_with_itself() {
    let twice = [
        candidate(1, &["Cowboy Bebop"]),
        candidate(1, &["Cowboy Bebop"]),
    ];
    let confidence = 1.0;
    assert_eq!(
        find_match("Cowboy Bebop", &twice),
        Match::Matched { id: ID, confidence }
    );
}

#[test]
fn a_tie_names_the_first_that_anilist_gave() {
    let same = [candidate(2, &["Gintama'"]), candidate(1, &["Gintama"])];
    let (id, confidence) = (AnilistId(2), 1.0);
    assert_eq!(
        find_match("Gintama", &same),
        Match::Tentative { id, confidence }
    );
}

/// Whatever one of these does to the words, it cannot be a sure match.
#[test]
fn a_difference_that_means_another_show_stays_below_the_limits() {
    for (source, title, most) in [
        ("Title", "Title Season 2", 0.75),
        ("Title Season 3", "Title Season 2", 0.75),
        ("Title (2019)", "Title (2001)", 0.75),
        ("Title", "Title 0", 0.75),
        ("Title Season 3 Part 2", "Title Season 3", 0.92),
        ("Title Part 2", "Title Season 2", 0.92),
        (
            "A Rather Long Title With Many Words",
            "A Rather Long Title With Many Words Z",
            0.92,
        ),
        (
            "A Rather Long Title With Many Words Z",
            "A Rather Long Title With Many Words",
            0.92,
        ),
    ] {
        let found = score_of(source, title);
        assert!(found < most, "{source} / {title}: {found}");
    }
}

#[test]
fn what_the_source_alone_says_costs_more_than_a_near_tie() {
    for source in ["Title Season 1", "Title Part 1", "Title (2019)"] {
        assert_eq!(score_of(source, source), 1.0);
        assert_eq!(score_of(source, "Title"), 0.94, "{source}");
        assert_eq!(score_of("Title", source), 0.97, "{source}");
    }
}

#[test]
fn a_year_is_compared_with_the_show_where_the_title_has_none() {
    for (shown, expected) in [(2020, 1.0), (2021, 0.94), (2019, 0.94), (2022, 0.7)] {
        let show = Candidate {
            year: Some(shown),
            ..candidate(1, &["Title"])
        };
        assert_eq!(
            score(&normalise("Title (2020)"), &show),
            expected,
            "{shown}"
        );
        assert_eq!(score(&normalise("Title"), &show), 1.0, "{shown}");
    }
}

#[test]
fn word_order_and_small_spelling_differences_cost_little() {
    let words = |a, b| words(&normalise(a).words, &normalise(b).words);
    assert_eq!(words("Haruhi Suzumiya", "Suzumiya Haruhi"), 1.0);
    assert_eq!(words("Full Metal Alchemist", "Fullmetal Alchemist"), 1.0);
    assert!(words("Shingeki no Kyoujin", "Shingeki no Kyojin") > 0.92);
    // Short words are words of their own, not spellings.
    assert!(words("Title Kan", "Title San") < 0.75);
    assert_eq!(words("Title", "Other"), 0.0);
}
