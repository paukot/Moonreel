// SPDX-License-Identifier: GPL-3.0-or-later
//! "Delete all" from the command to the empty folders, on a temporary folder that stands for
//! the home folder.

use std::fs;
use std::path::Path;

use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode, QualityPref};
use moonreel_common::paths::AppPaths;
use moonreel_downloads::DownloadItem;
use moonreel_storage::settings::{SettingsDefaults, SubtitleHandling};
use moonreel_storage::{Database, NewDownload};
use serde_json::json;
use tauri::async_runtime::block_on;
use tempfile::TempDir;

use super::{ask_to_delete_everything, clear_metadata};
#[cfg(unix)]
use crate::engine::engine_test::Host;
use crate::folders::Folders;
use crate::logging::Logging;
use crate::state::AppState;

#[test]
fn delete_all_asks_once_and_keeps_what_is_the_users() {
    let root = TempDir::new().unwrap();
    let home = fs::canonicalize(root.path()).unwrap();
    let data = home.join(".local/share/dev.moonreel.client");
    let downloads = data.join("my-videos");
    let paths = AppPaths::new(
        data.clone(),
        home.join(".cache/dev.moonreel.client"),
        data.join("logs"),
        home.join("Videos"),
    );
    paths.create().unwrap();
    let folders = Folders {
        paths,
        home: Some(home.clone()),
        identifier: "dev.moonreel.client".into(),
    };
    let defaults = SettingsDefaults {
        downloads_folder: home.join("Videos/Moonreel").to_string_lossy().into_owned(),
        pre_release: true,
    };
    let logging = Logging::start(folders.paths.logs(), Some(&home));
    let database = folders.paths.database();
    let state = block_on(AppState::open(&database, defaults, "1.2.3".into(), logging));
    let store = state.settings_store().unwrap();
    // A download folder that a user has put among Moonreel's own files.
    let folder = json!(downloads.to_string_lossy());
    block_on(store.set("downloads.folder", &folder)).unwrap();
    fs::create_dir_all(&downloads).unwrap();
    fs::write(downloads.join("Episode 1.mkv"), "video").unwrap();
    // Without a catalog there is nothing that could be cleared.
    assert!(block_on(clear_metadata(&state)).is_err());

    block_on(ask_to_delete_everything(&state, &folders)).unwrap();
    assert!(block_on(ask_to_delete_everything(&state, &folders)).is_err());
    // Nothing goes while the app runs.
    assert!(database.exists());

    block_on(state.close());
    assert_eq!(folders.delete_all().at_exit(), Some(Vec::new()));

    assert!(!database.exists());
    assert!(!folders.paths.logs().exists());
    assert!(!home.join(".cache/dev.moonreel.client").exists());
    assert!(downloads.join("Episode 1.mkv").exists());
}

/// A database of a newer Moonreel is only read, so no queue can be told to cancel.
#[test]
fn delete_all_takes_the_job_folders_also_with_a_database_of_a_newer_version() {
    let root = TempDir::new().unwrap();
    let home = fs::canonicalize(root.path()).unwrap();
    let data = home.join(".local/share/dev.moonreel.client");
    let temporary = home.join("Videos/temporary");
    let paths = AppPaths::new(
        data.clone(),
        home.join(".cache/dev.moonreel.client"),
        data.join("logs"),
        home.join("Videos"),
    );
    paths.create().unwrap();
    let job = |episode: &str| NewDownload {
        anilist_id: AnilistId(7),
        title: "A show".into(),
        episode: EpisodeNumber(episode.into()),
        mode: Mode::Sub,
        quality: QualityPref::Best,
        subtitles: SubtitleHandling::Embed,
        temp_dir: temporary.to_string_lossy().into_owned(),
        target_path: String::new(),
    };
    let file = paths.database();
    block_on(async {
        let database = Database::open(&file).await.unwrap();
        database
            .add_downloads(&[job("1"), job("2"), job("3")], 100)
            .await
            .unwrap();
        database.close().await;
        newer_than_this_version(&file).await;
    });
    // Each folder says whose it is by the time its job was made.
    let folder = |job: u8, created_at: u8| {
        let folder = temporary.join(format!("moonreel-{job}"));
        fs::create_dir_all(&folder).unwrap();
        let record = json!({ "created_at": created_at, "of": "a newer version" });
        fs::write(folder.join("parts.json"), record.to_string()).unwrap();
        fs::write(folder.join("video.mp4.part"), "bytes").unwrap();
        folder
    };
    let own = folder(1, 100);
    let of_another_database = folder(2, 99);
    let held = folder(3, 100);
    let lock = fs::File::create(held.join("lock")).unwrap();
    lock.try_lock().unwrap();
    fs::write(temporary.join("holiday.jpg"), "picture").unwrap();
    let folders = Folders {
        paths,
        home: Some(home.clone()),
        identifier: "dev.moonreel.client".into(),
    };
    let logging = Logging::start(folders.paths.logs(), Some(&home));
    let defaults = SettingsDefaults {
        downloads_folder: home.join("Videos/Moonreel").to_string_lossy().into_owned(),
        pre_release: true,
    };
    let state = block_on(AppState::open(&file, defaults, "1.2.3".into(), logging));
    assert!(state.storage_error().is_some());

    block_on(ask_to_delete_everything(&state, &folders)).unwrap();

    assert!(!own.exists());
    assert!(of_another_database.join("video.mp4.part").exists());
    assert!(held.join("video.mp4.part").exists());
    assert!(temporary.join("holiday.jpg").exists());
    block_on(state.close());
}

async fn newer_than_this_version(file: &Path) {
    use sqlx::sqlite::SqliteConnectOptions;
    use sqlx::{ConnectOptions, Connection};

    let options = SqliteConnectOptions::new().filename(file);
    let mut connection = options.connect().await.unwrap();
    sqlx::raw_sql("PRAGMA user_version = 999")
        .execute(&mut connection)
        .await
        .unwrap();
    connection.close().await.unwrap();
}

#[cfg(unix)]
#[test]
fn downloads_stay_when_the_deletion_cannot_be_asked_for() {
    let host = Host::new();
    let state = host.start_with_services();
    let item = DownloadItem {
        anilist_id: AnilistId(7),
        episode: EpisodeNumber("2".into()),
        mode: Mode::Sub,
        quality: QualityPref::Best,
        subtitles: SubtitleHandling::Embed,
    };
    block_on(state.downloads().unwrap().enqueue(vec![item])).unwrap();
    // A data folder that is not named as Moonreel's is never emptied.
    let folders = Folders {
        paths: AppPaths::new(
            host.path("data"),
            host.path("cache"),
            host.path("logs"),
            host.path("videos"),
        ),
        home: Some(host.path("home")),
        identifier: "dev.moonreel.client".into(),
    };

    for _ in 0..2 {
        let refused = block_on(ask_to_delete_everything(&state, &folders)).unwrap_err();
        assert_eq!(refused.code, "storage.io");
    }

    let list = block_on(state.downloads().unwrap().list()).unwrap();
    assert_eq!(list.jobs.len(), 1);
    block_on(state.close());
}
