// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode};
use moonreel_player::{Progress, SessionStore, Sitting};
use moonreel_storage::settings::{Backend, SettingsDefaults, SettingsStore};
use moonreel_storage::{Database, HistoryScope, LibraryPatch, LibraryStatus, Marked, Position};
use tempfile::TempDir;

const SHOW: AnilistId = AnilistId(7);

async fn open(folder: &TempDir) -> Progress {
    let file = folder.path().join("test.db");
    let database = Database::open(&file).await.unwrap();
    let defaults = SettingsDefaults { pre_release: true };
    let settings = SettingsStore::load(database.clone(), defaults).await;
    let settings = Arc::new(settings.unwrap());
    Progress { database, settings }
}

fn changed(marked: Option<Marked>) -> Option<bool> {
    marked.map(|marked| marked.changed)
}

#[tokio::test]
async fn what_a_session_writes_is_there_after_a_restart() {
    let folder = TempDir::new().unwrap();
    let store = open(&folder).await;
    let episode = EpisodeNumber("2.5".into());
    let position = Position {
        seconds: 61.5,
        duration: Some(100.0),
        mode: Mode::Sub,
    };
    let sitting = Sitting {
        anilist_id: SHOW,
        episode: episode.clone(),
        started_at: 1,
        seconds_watched: 12.0,
        backend: Backend::Mpv,
        // Not the version of the position, which a later sitting may have changed.
        mode: Mode::Dub,
        was_local: true,
    };
    assert!(store.save_position(SHOW, &episode, position).await);
    let mark = || store.mark_watched(SHOW, &episode, Mode::Sub, false);
    assert_eq!(changed(mark().await), Some(true));
    assert_eq!(changed(mark().await), Some(false));
    assert!(store.end_sitting(sitting).await);
    store.remember_volume(35).await;
    store.remember_speed(1.5).await;
    store.database.close().await;

    let store = open(&folder).await;
    let progress = store.progress(SHOW, &episode).await.unwrap();
    assert_eq!((progress.seconds, progress.watched), (61.5, true));
    let settings = store.settings();
    assert_eq!((settings.volume, settings.speed), (35, 1.5));
    let history = store.database.history_page(None, 10).await.unwrap();
    assert_eq!(history[0].mode, Some(Mode::Dub));
    let exported = store.database.export_library(1).await.unwrap();
    assert!(exported.history[0].was_local);
}

#[tokio::test]
async fn a_watched_episode_follows_the_library_settings() {
    let folder = TempDir::new().unwrap();
    let store = open(&folder).await;
    let episode = EpisodeNumber("1".into());
    let settings = &store.settings;
    let auto_add = async |on: bool| settings.set("library.auto_add", &on.into()).await;
    let mark = || store.mark_watched(SHOW, &episode, Mode::Sub, false);

    auto_add(false).await.unwrap();
    assert_eq!(changed(mark().await), Some(true));
    assert_eq!(store.database.library_entry(SHOW).await.unwrap(), None);

    // The episode was marked before, but the page has a new entry to show.
    auto_add(true).await.unwrap();
    assert_eq!(changed(mark().await), Some(true));
    let entry = store.database.library_entry(SHOW).await.unwrap().unwrap();
    assert_eq!((entry.status, entry.progress), (LibraryStatus::Watching, 1));
    assert_eq!(changed(mark().await), Some(false));
}

#[tokio::test]
async fn a_forgotten_mark_written_again_adds_nothing_to_the_watchlist() {
    let folder = TempDir::new().unwrap();
    let store = open(&folder).await;
    let database = &store.database;
    let episode = EpisodeNumber("1".into());
    let mark = |forgotten| store.mark_watched(SHOW, &episode, Mode::Sub, forgotten);
    let watched = async || store.progress(SHOW, &episode).await.unwrap().watched;
    let entry = async || database.library_entry(SHOW).await.unwrap();

    // Removed with what was watched.
    mark(false).await.unwrap();
    database.remove_from_library(SHOW, true).await.unwrap();
    assert_eq!(changed(mark(true).await), Some(true));
    assert_eq!((entry().await, watched().await), (None, true));

    // Removed without it, which was cleared afterwards.
    database.remove_from_library(SHOW, false).await.unwrap();
    database
        .clear_history(HistoryScope::Progress)
        .await
        .unwrap();
    assert_eq!(changed(mark(true).await), Some(true));
    assert_eq!((entry().await, watched().await), (None, true));

    // An entry that is there is kept in step.
    database
        .clear_history(HistoryScope::Progress)
        .await
        .unwrap();
    let planned = LibraryPatch {
        status: Some(LibraryStatus::Planning),
        ..Default::default()
    };
    database
        .change_library_entry(SHOW, &planned, 2)
        .await
        .unwrap();
    assert_eq!(changed(mark(true).await), Some(true));
    let entry = entry().await.unwrap();
    assert_eq!((entry.status, entry.progress), (LibraryStatus::Watching, 1));
}

#[tokio::test]
async fn a_database_that_is_gone_costs_nothing_but_the_record() {
    let folder = TempDir::new().unwrap();
    let store = open(&folder).await;
    store.database.close().await;
    let episode = EpisodeNumber("1".into());
    let position = Position {
        seconds: 5.0,
        duration: None,
        mode: Mode::Sub,
    };
    assert!(!store.save_position(SHOW, &episode, position).await);
    assert_eq!(
        store.mark_watched(SHOW, &episode, Mode::Sub, false).await,
        None
    );
    assert_eq!(store.progress(SHOW, &episode).await, None);
}
