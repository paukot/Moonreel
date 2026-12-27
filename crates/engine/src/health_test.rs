// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use std::time::Duration;

use moonreel_storage::Database;
use tempfile::TempDir;

use super::Health;
use crate::error::EngineError;
use crate::types::Operation::{Episodes, Resolve, Search};

/// The clock stops once the database is open: its own waiting needs the real one.
async fn health() -> (TempDir, Health) {
    let folder = TempDir::new().unwrap();
    let file = folder.path().join("test.db");
    let health = Health::new(Database::open(&file).await.unwrap());
    tokio::time::pause();
    (folder, health)
}

fn broken() -> EngineError {
    EngineError::ParseFailed {
        detail: String::new(),
    }
}

#[tokio::test]
async fn a_source_that_is_down_does_not_count() {
    let (_folder, health) = health().await;
    let banner = health.banner();
    let answers = |status: &str| {
        for show in ["a", "b", "a"] {
            let error = EngineError::HttpStatus {
                status: status.into(),
                detail: String::new(),
            };
            health.apply_rule(Episodes, show, Some(&error));
        }
        *banner.borrow()
    };

    for status in ["500", "503", "408", "429"] {
        assert!(!answers(status), "{status}");
    }
    assert!(answers("404"));
}

#[tokio::test]
async fn three_failures_of_two_shows_raise_the_banner_and_a_success_lowers_it() {
    let (_folder, health) = health().await;
    let banner = health.banner();
    for show in ["a", "a", "a"] {
        health.apply_rule(Episodes, show, Some(&broken()));
    }
    assert!(!*banner.borrow(), "one show");

    health.apply_rule(Episodes, "b", Some(&EngineError::NoValidSources));
    assert!(*banner.borrow());

    tokio::time::advance(Duration::from_secs(3600)).await;
    health.apply_rule(Episodes, "b", Some(&broken()));
    assert!(*banner.borrow(), "nothing has worked since");

    health.apply_rule(Episodes, "b", None);
    assert!(!*banner.borrow());
    health.apply_rule(Episodes, "c", Some(&broken()));
    assert!(!*banner.borrow(), "the count begins anew");
}

#[tokio::test]
async fn failures_must_be_close_together_and_point_at_the_source() {
    let (_folder, health) = health().await;
    let banner = health.banner();
    for show in ["a", "b", "c", "d"] {
        health.apply_rule(Episodes, show, Some(&broken()));
        tokio::time::advance(Duration::from_secs(301)).await;
    }
    assert!(!*banner.borrow(), "never three within ten minutes");

    let other = [
        EngineError::ResultShifted,
        EngineError::EpisodeNotReleased,
        EngineError::Network {
            detail: String::new(),
        },
        EngineError::CloudflareBlocked {
            detail: String::new(),
        },
    ];
    for error in other.iter().chain(&other) {
        health.apply_rule(Episodes, "e", Some(error));
    }
    assert!(!*banner.borrow());

    health.apply_rule(Episodes, "e", Some(&broken()));
    health.apply_rule(Episodes, "e", Some(&EngineError::NoEpisodes));
    health.apply_rule(Episodes, "f", Some(&broken()));
    assert!(!*banner.borrow(), "no episodes is an answer");
}

#[tokio::test]
async fn a_success_clears_the_failures_of_the_steps_up_to_its_own() {
    let failed = |operation, show| (operation, show, Some(broken()));
    let worked = |operation, show| (operation, show, None);
    let cases = [
        // Only the links are broken, and the user looks for the next show in between.
        (
            true,
            vec![
                failed(Resolve, "a"),
                worked(Search, "x"),
                failed(Resolve, "b"),
                worked(Episodes, "x"),
                failed(Resolve, "b"),
            ],
        ),
        (
            false,
            vec![
                failed(Search, "a"),
                failed(Episodes, "b"),
                worked(Resolve, "a"),
                failed(Resolve, "b"),
            ],
        ),
        (
            false,
            vec![
                failed(Search, "a"),
                failed(Search, "b"),
                failed(Search, "b"),
                worked(Search, "c"),
            ],
        ),
        (
            true,
            vec![
                failed(Resolve, "a"),
                failed(Resolve, "b"),
                failed(Resolve, "b"),
                worked(Search, "c"),
                (Episodes, "c", Some(EngineError::NoEpisodes)),
            ],
        ),
        (
            false,
            vec![
                failed(Search, "a"),
                failed(Resolve, "b"),
                failed(Resolve, "b"),
                worked(Resolve, "c"),
            ],
        ),
    ];
    let mut wrong = Vec::new();
    for (at, (due, operations)) in cases.into_iter().enumerate() {
        let (_folder, health) = health().await;
        for (operation, show, error) in operations {
            health.apply_rule(operation, show, error.as_ref());
        }
        if *health.banner().borrow() != due {
            wrong.push(at);
        }
        tokio::time::resume();
    }
    assert_eq!(wrong, [0; 0]);
}
