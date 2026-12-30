// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode};
use moonreel_storage::{
    Database, EpisodeProgress, HistoryCursor, HistoryEvent, LibraryRules, Position,
};
use sqlx::ConnectOptions;
use sqlx::sqlite::SqliteConnectOptions;
use tempfile::TempDir;

const SHOW: AnilistId = AnilistId(7);
const RULES: LibraryRules = LibraryRules {
    auto_add: false,
    auto_complete: false,
};

async fn open(folder: &TempDir) -> Database {
    let file = folder.path().join("test.db");
    Database::open(&file).await.unwrap()
}

fn at(seconds: f64, duration: Option<f64>) -> Position {
    Position {
        seconds,
        duration,
        mode: Mode::Dub,
    }
}

#[tokio::test]
async fn a_position_replaces_the_last_one_and_keeps_the_watched_mark() {
    let folder = TempDir::new().unwrap();
    let database = open(&folder).await;
    let episode = EpisodeNumber("12.5".into());
    assert_eq!(
        database.episode_progress(SHOW, &episode).await.unwrap(),
        None
    );

    let long = at(1300.5, Some(1400.0));
    database
        .put_position(SHOW, &episode, long, 10)
        .await
        .unwrap();
    let marked = database
        .mark_watched(SHOW, &episode, Mode::Dub, RULES, 20)
        .await;
    assert!(marked.unwrap().changed);
    let again = database
        .mark_watched(SHOW, &episode, Mode::Sub, RULES, 30)
        .await;
    assert!(!again.unwrap().changed);
    let start = at(3.0, None);
    database
        .put_position(SHOW, &episode, start, 40)
        .await
        .unwrap();

    let progress = database.episode_progress(SHOW, &episode).await.unwrap();
    let expected = EpisodeProgress {
        seconds: 3.0,
        duration: Some(1400.0),
        watched: true,
        watched_at: Some(20),
    };
    assert_eq!(progress, Some(expected));
    let other = EpisodeNumber("12".into());
    assert_eq!(database.episode_progress(SHOW, &other).await.unwrap(), None);
}

#[tokio::test]
async fn an_episode_can_be_watched_before_it_has_a_position() {
    let folder = TempDir::new().unwrap();
    let database = open(&folder).await;
    let episode = EpisodeNumber("1".into());

    let marked = database
        .mark_watched(SHOW, &episode, Mode::Sub, RULES, 20)
        .await;

    assert!(marked.unwrap().changed);
    let progress = database.episode_progress(SHOW, &episode).await.unwrap();
    assert!(progress.is_some_and(|row| row.watched && row.seconds == 0.0));
}

#[tokio::test]
async fn each_sitting_is_a_row() {
    let folder = TempDir::new().unwrap();
    let database = open(&folder).await;
    let event = HistoryEvent {
        anilist_id: SHOW,
        episode: EpisodeNumber("1".into()),
        started_at: 100,
        ended_at: 160,
        seconds_watched: 42.5,
        backend: "mpv".into(),
        was_local: false,
        mode: None,
    };
    database.add_history_event(&event).await.unwrap();
    database.add_history_event(&event).await.unwrap();

    let mut plain = SqliteConnectOptions::new()
        .filename(folder.path().join("test.db"))
        .connect()
        .await
        .unwrap();
    let rows: Vec<(u32, String, i64, i64, f64, String, bool)> = sqlx::query_as(
        "SELECT anilist_id, episode, started_at, ended_at, seconds_watched, backend, was_local
         FROM history_events",
    )
    .fetch_all(&mut plain)
    .await
    .unwrap();
    let row = (7, "1".into(), 100, 160, 42.5, "mpv".into(), false);
    assert_eq!(rows, [row.clone(), row]);
}

/// A sitting of episode `number` that began at `started_at`.
async fn sat(database: &Database, number: &str, started_at: i64) {
    let event = HistoryEvent {
        anilist_id: SHOW,
        episode: EpisodeNumber(number.into()),
        started_at,
        ended_at: started_at + 60,
        seconds_watched: 42.5,
        backend: "mpv".into(),
        was_local: false,
        mode: None,
    };
    database.add_history_event(&event).await.unwrap();
}

/// One page of two: the episodes on it, and where the next one goes on.
async fn page(database: &Database, before: Option<HistoryCursor>) -> (Vec<String>, Option<i64>) {
    let rows = database.history_page(before, 2).await.unwrap();
    let numbers = rows.iter().map(|row| row.episode.0.clone()).collect();
    (numbers, rows.last().map(|row| row.id))
}

#[tokio::test]
async fn pages_of_the_history_neither_skip_nor_repeat() {
    let folder = TempDir::new().unwrap();
    let database = open(&folder).await;
    // Three of them share one time.
    for (number, at) in [("1", 100), ("2", 200), ("3", 200), ("4", 200), ("5", 300)] {
        sat(&database, number, at).await;
    }

    let first = database.history_page(None, 2).await.unwrap();
    let numbers: Vec<&str> = first.iter().map(|row| row.episode.0.as_str()).collect();
    assert_eq!(numbers, ["5", "4"]);
    let cursor = first[1].cursor();

    // A new sitting arrives and a listed one goes while the list is open.
    sat(&database, "6", 400).await;
    let gone = database.remove_history_event(first[0].id).await.unwrap();
    assert_eq!(gone, Some(SHOW));

    let second = database.history_page(Some(cursor), 2).await.unwrap();
    let numbers: Vec<&str> = second.iter().map(|row| row.episode.0.as_str()).collect();
    assert_eq!(numbers, ["3", "2"]);
    let (third, last) = page(&database, Some(second[1].cursor())).await;
    assert_eq!(third, ["1"]);
    assert!(last.is_some());

    // One that is gone already is nothing to remove.
    let again = database.remove_history_event(first[0].id).await.unwrap();
    assert_eq!(again, None);
}

#[tokio::test]
async fn a_row_from_before_the_version_was_kept_names_that_of_its_episode() {
    let folder = TempDir::new().unwrap();
    let database = open(&folder).await;
    let number = EpisodeNumber("1".into());
    database
        .put_position(SHOW, &number, at(30.0, None), 10)
        .await
        .unwrap();
    sat(&database, "1", 100).await;
    sat(&database, "2", 200).await;

    let rows = database.history_page(None, 10).await.unwrap();

    let found: Vec<(&str, Option<Mode>, i64, f64)> = rows
        .iter()
        .map(|row| {
            (
                row.episode.0.as_str(),
                row.mode,
                row.started_at,
                row.seconds_watched,
            )
        })
        .collect();
    assert_eq!(
        found,
        [("2", None, 200, 42.5), ("1", Some(Mode::Dub), 100, 42.5)]
    );
}

#[tokio::test]
async fn a_sitting_keeps_its_own_version() {
    let folder = TempDir::new().unwrap();
    let database = open(&folder).await;
    let number = EpisodeNumber("1".into());
    for (started_at, mode) in [(100, Mode::Dub), (200, Mode::Sub)] {
        let event = HistoryEvent {
            anilist_id: SHOW,
            episode: number.clone(),
            started_at,
            ended_at: started_at + 60,
            seconds_watched: 42.5,
            backend: "mpv".into(),
            was_local: false,
            mode: Some(mode),
        };
        database.add_history_event(&event).await.unwrap();
        let position = Position {
            mode,
            ..at(30.0, None)
        };
        database
            .put_position(SHOW, &number, position, started_at)
            .await
            .unwrap();
    }
    let modes = async || {
        let rows = database.history_page(None, 10).await.unwrap();
        rows.iter().map(|row| row.mode).collect::<Vec<_>>()
    };
    assert_eq!(modes().await, [Some(Mode::Sub), Some(Mode::Dub)]);

    // The history is kept when the progress is forgotten, and each row still says its version.
    database.remove_from_library(SHOW, true).await.unwrap();
    assert_eq!(modes().await, [Some(Mode::Sub), Some(Mode::Dub)]);
}
