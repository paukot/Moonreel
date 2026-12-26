// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode};
use moonreel_storage::{Database, EpisodeProgress, HistoryEvent, LibraryRules, Position};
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
    assert!(marked.unwrap());
    let again = database
        .mark_watched(SHOW, &episode, Mode::Sub, RULES, 30)
        .await;
    assert!(!again.unwrap());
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

    assert!(marked.unwrap());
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
