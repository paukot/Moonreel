// SPDX-License-Identifier: GPL-3.0-or-later

//! The matcher against `tests/data/title-pairs.tsv`, which explains its own form.

#![allow(clippy::expect_used, clippy::panic)]

use moonreel_catalog::{Candidate, Match, find_match};
use moonreel_common::ids::AnilistId;

const PAIRS: &str = include_str!("data/title-pairs.tsv");

struct Row {
    line: usize,
    source: &'static str,
    candidates: Vec<Candidate>,
    right: Option<AnilistId>,
    outcome: &'static str,
}

fn rows() -> Vec<Row> {
    PAIRS
        .lines()
        .enumerate()
        .filter(|(_, line)| !line.is_empty() && !line.starts_with('#'))
        .map(|(at, text)| row(at + 1, text))
        .collect()
}

fn row(line: usize, text: &'static str) -> Row {
    let columns: Vec<_> = text.split('\t').collect();
    let [source, shows, outcome] = columns[..] else {
        panic!("line {line} has {} columns", columns.len());
    };
    let mut right = None;
    let candidates = shows
        .split(" || ")
        .filter(|show| !show.is_empty())
        .zip(1..)
        .map(|(show, id)| {
            let id = AnilistId(id);
            let show = show.strip_prefix('*').map_or(show, |show| {
                right = Some(id);
                show
            });
            let (titles, year) = match show.rsplit_once(" @") {
                Some((titles, year)) => (titles, Some(year.parse().expect("a year"))),
                None => (show, None),
            };
            Candidate {
                id,
                titles: titles.split(" | ").map(str::to_owned).collect(),
                year,
            }
        })
        .collect();
    Row {
        line,
        source,
        candidates,
        right,
        outcome,
    }
}

fn parts(found: Match) -> (&'static str, Option<AnilistId>, f64) {
    match found {
        Match::Matched { id, confidence } => ("matched", Some(id), confidence),
        Match::Tentative { id, confidence } => ("tentative", Some(id), confidence),
        Match::Unmatched => ("unmatched", None, 0.0),
    }
}

#[test]
fn every_pair_gets_its_outcome() {
    let rows = rows();
    assert!(rows.len() >= 200, "{} rows", rows.len());
    let mut wrong = Vec::new();
    for row in rows {
        let (outcome, id, confidence) = parts(find_match(row.source, &row.candidates));
        if outcome != row.outcome || (row.right.is_some() && id != row.right) {
            wrong.push(format!(
                "line {}: {} is {outcome} {id:?} {confidence:.3}, not {} {:?}",
                row.line, row.source, row.outcome, row.right
            ));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

/// AniList's search may leave the right show out. What is left must not pass for it.
#[test]
fn without_the_right_show_nothing_is_sure() {
    let mut wrong = Vec::new();
    for mut row in rows() {
        let Some(right) = row.right else { continue };
        row.candidates.retain(|candidate| candidate.id != right);
        let (outcome, id, confidence) = parts(find_match(row.source, &row.candidates));
        if outcome == "matched" {
            wrong.push(format!(
                "line {}: {} {id:?} {confidence:.3}",
                row.line, row.source
            ));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}
