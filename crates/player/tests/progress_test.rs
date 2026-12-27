// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use std::fs;
use std::path::PathBuf;
use std::sync::Arc;

use moonreel_common::ids::{
    AnilistId, EpisodeNumber, Mode, QualityPref, SourceRef, SourceRefKind, SourceShow,
};
use moonreel_player::{PlayerError, Progress, SessionStore, Sitting};
use moonreel_storage::settings::{Backend, SettingsDefaults, SettingsStore, SubtitleHandling};
use moonreel_storage::{
    AnicliHistory, Database, FileSubtitles, HistoryScope, LibraryPatch, LibraryStatus, NewDownload,
    NewFile, Position,
};
use serde_json::json;
use tempfile::TempDir;

const SHOW: AnilistId = AnilistId(7);

async fn open(folder: &TempDir) -> Progress {
    let file = folder.path().join("test.db");
    let database = Database::open(&file).await.unwrap();
    let defaults = SettingsDefaults {
        downloads_folder: "videos".into(),
        pre_release: true,
    };
    let settings = SettingsStore::load(database.clone(), defaults).await;
    let settings = Arc::new(settings.unwrap());
    // Never the history of the one who runs the tests.
    let history = folder.path().join("ani-hsts");
    let history = AnicliHistory::new(history, database.clone(), settings.clone());
    Progress {
        database,
        settings,
        history: Arc::new(history),
    }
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
    assert_eq!(mark().await, Some(true));
    assert_eq!(mark().await, Some(false));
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
    assert_eq!(mark().await, Some(true));
    assert_eq!(store.database.library_entry(SHOW).await.unwrap(), None);

    // The episode was marked before, but the page has a new entry to show.
    auto_add(true).await.unwrap();
    assert_eq!(mark().await, Some(true));
    let entry = store.database.library_entry(SHOW).await.unwrap().unwrap();
    assert_eq!((entry.status, entry.progress), (LibraryStatus::Watching, 1));
    assert_eq!(mark().await, Some(false));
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
    assert_eq!(mark(true).await, Some(true));
    assert_eq!((entry().await, watched().await), (None, true));

    // Removed without it, which was cleared afterwards.
    database.remove_from_library(SHOW, false).await.unwrap();
    database
        .clear_history(HistoryScope::Progress)
        .await
        .unwrap();
    assert_eq!(mark(true).await, Some(true));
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
    assert_eq!(mark(true).await, Some(true));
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

#[tokio::test]
async fn a_mark_of_a_session_reaches_the_history_of_ani_cli() {
    let folder = TempDir::new().unwrap();
    let store = open(&folder).await;
    let on = json!(true);
    store
        .settings
        .set("library.anicli_writeback", &on)
        .await
        .unwrap();
    let show = SourceShow {
        source_ref: SourceRef {
            provider: "made-up".into(),
            kind: SourceRefKind::Bridge { token: "a".into() },
        },
        title: "Paper Harbour".into(),
        anilist_id: None,
        local_id: None,
        mal_id: None,
    };
    let address = &show.source_ref;
    let known = store.database.replace_source(SHOW, &show, Some(address), 1);
    assert!(known.await.unwrap());

    let episode = EpisodeNumber("3".into());
    store.mark_watched(SHOW, &episode, Mode::Sub, false).await;

    let history = std::fs::read_to_string(folder.path().join("ani-hsts")).unwrap();
    assert_eq!(history, "3\tal:7\tPaper Harbour\n");
}

fn number(text: &str) -> EpisodeNumber {
    EpisodeNumber(text.into())
}

/// Puts an episode into the index, with a video and subtitles beside it. Gives the video.
async fn download(folder: &TempDir, store: &Progress, episode: &str, mode: Mode) -> PathBuf {
    let stem = format!("{episode} {mode:?}");
    let video = folder.path().join(format!("{stem}.mp4"));
    let sidecar = format!("{stem}.en.vtt");
    fs::write(&video, "0123456789").unwrap();
    fs::write(folder.path().join(&sidecar), "WEBVTT").unwrap();
    let job = NewDownload {
        anilist_id: SHOW,
        title: "Show".into(),
        episode: number(episode),
        mode,
        quality: QualityPref::Best,
        subtitles: SubtitleHandling::Sidecar,
        temp_dir: String::new(),
        target_path: String::new(),
    };
    let database = &store.database;
    let row = database.add_downloads(&[job], 1).await.unwrap().remove(0);
    let file = NewFile {
        anilist_id: SHOW,
        title: "Show".into(),
        episode: number(episode),
        mode,
        path: video.to_string_lossy().into(),
        size_bytes: 10,
        quality: Some("1080p".into()),
        subtitles: FileSubtitles::Sidecar,
        sidecar: Some(sidecar),
        incomplete: None,
    };
    database.complete_download(&row, &file, 1).await.unwrap();
    video
}

#[tokio::test]
async fn a_downloaded_file_is_looked_for_on_the_disk() {
    let folder = TempDir::new().unwrap();
    let store = open(&folder).await;
    let video = download(&folder, &store, "1", Mode::Sub).await;
    let sidecar = folder.path().join("1 Sub.en.vtt");
    let one = number("1");
    let look = async |mode| store.local_file(SHOW, &one, mode).await;

    assert_eq!(look(Mode::Dub).await, Ok(None));
    let found = look(Mode::Sub).await.unwrap().unwrap();
    assert_eq!(found.path, video.to_string_lossy());
    assert_eq!(found.length, None);
    let expected = sidecar.to_string_lossy();
    assert_eq!(found.sidecar.as_deref(), Some(&*expected));
    assert_eq!(
        (found.quality.as_str(), found.has_subtitles),
        ("1080p", true)
    );

    // Gone: an error once, and then an episode that is not downloaded.
    let away = folder.path().join("away");
    fs::rename(&video, &away).unwrap();
    fs::remove_file(&sidecar).unwrap();
    assert_eq!(look(Mode::Sub).await, Err(PlayerError::FileMissing));
    assert_eq!(look(Mode::Sub).await, Ok(None));

    // Back, without its subtitles.
    fs::rename(&away, &video).unwrap();
    let found = look(Mode::Sub).await.unwrap().unwrap();
    assert!(found.is_back && !found.has_subtitles);
    assert_eq!(found.sidecar, None);
    assert!(!look(Mode::Sub).await.unwrap().unwrap().is_back);
}

#[tokio::test]
async fn the_episodes_around_a_file_are_known_without_the_source() {
    let folder = TempDir::new().unwrap();
    let store = open(&folder).await;
    for episode in ["1", "2", "2.5", "3", "5"] {
        download(&folder, &store, episode, Mode::Sub).await;
    }
    download(&folder, &store, "4", Mode::Dub).await;
    let two = number("2");
    let known = async || {
        let known = store.known_episodes(SHOW, &two, Mode::Sub).await;
        known.into_iter().map(|one| one.0).collect::<Vec<_>>()
    };
    assert_eq!(known().await, ["1", "2", "2.5", "3"]);

    // The source's own list says more, however old it is.
    let database = &store.database;
    let address = SourceRef {
        provider: "made-up".into(),
        kind: SourceRefKind::Bridge { token: "a".into() },
    };
    let show = SourceShow {
        source_ref: address.clone(),
        title: "Show".into(),
        anilist_id: Some(SHOW),
        local_id: None,
        mal_id: None,
    };
    database.remember_shows(&[show], 1).await.unwrap();
    let list = ["1", "2", "3", "4"].map(number);
    let put = database.put_source_episodes(SHOW, &address, Some(Mode::Sub), &list, 0);
    assert!(put.await.unwrap());
    assert_eq!(known().await, ["1", "2", "3", "4"]);
}
