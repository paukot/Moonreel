// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use std::time::Duration;

use moonreel_storage::Database;
use tempfile::TempDir;

use super::Health;
use crate::error::EngineError;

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
async fn three_failures_of_two_shows_raise_the_banner_and_a_success_lowers_it() {
    let (_folder, health) = health().await;
    let banner = health.banner();
    for show in ["a", "a", "a"] {
        health.apply_rule(show, Some(&broken()));
    }
    assert!(!*banner.borrow(), "one show");

    health.apply_rule("b", Some(&EngineError::NoValidSources));
    assert!(*banner.borrow());

    tokio::time::advance(Duration::from_secs(3600)).await;
    health.apply_rule("b", Some(&broken()));
    assert!(*banner.borrow(), "nothing has worked since");

    health.apply_rule("b", None);
    assert!(!*banner.borrow());
    health.apply_rule("c", Some(&broken()));
    assert!(!*banner.borrow(), "the count begins anew");
}

#[tokio::test]
async fn failures_must_be_close_together_and_point_at_the_source() {
    let (_folder, health) = health().await;
    let banner = health.banner();
    for show in ["a", "b", "c", "d"] {
        health.apply_rule(show, Some(&broken()));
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
        health.apply_rule("e", Some(error));
    }
    assert!(!*banner.borrow());

    health.apply_rule("e", Some(&broken()));
    health.apply_rule("e", Some(&EngineError::NoEpisodes));
    health.apply_rule("f", Some(&broken()));
    assert!(!*banner.borrow(), "no episodes is an answer");
}
