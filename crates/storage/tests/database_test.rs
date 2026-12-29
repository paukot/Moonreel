// SPDX-License-Identifier: GPL-3.0-or-later

// clippy.toml reaches only `#[test]` functions, not the helpers beside them.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::path::{Path, PathBuf};

use moonreel_common::error::CommandError;
use moonreel_storage::settings::{SettingsDefaults, SettingsStore};
use moonreel_storage::{Database, StorageError};
use serde_json::json;
use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{ConnectOptions, Connection, SqliteConnection};
use tempfile::TempDir;

fn folder() -> (TempDir, PathBuf) {
    let folder = TempDir::new().unwrap();
    let file = folder.path().join("moonreel.db");
    (folder, file)
}

async fn plain_connection(file: &Path) -> SqliteConnection {
    SqliteConnectOptions::new()
        .filename(file)
        .connect()
        .await
        .unwrap()
}

fn names(folder: &TempDir) -> Vec<String> {
    let mut names: Vec<_> = std::fs::read_dir(folder.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

#[tokio::test]
async fn a_new_database_has_every_table() {
    let (_folder, file) = folder();
    Database::open(&file).await.unwrap().close().await;

    let mut connection = plain_connection(&file).await;
    let tables: Vec<String> = sqlx::query_scalar(
        "SELECT name FROM sqlite_schema
         WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name",
    )
    .fetch_all(&mut connection)
    .await
    .unwrap();
    assert_eq!(
        tables,
        [
            "continue_hidden",
            "download_files",
            "downloads",
            "engine_health",
            "engine_manifest",
            "engine_packs",
            "episode_metadata",
            "history_events",
            "images",
            "library_entries",
            "library_roots",
            "local_files",
            "local_groups",
            "notified_episodes",
            "recent_searches",
            "settings",
            "shows",
            "skip_times",
            "source_episodes",
            "source_refs",
            "sync_conflicts",
            "tracker_accounts",
            "tracker_links",
            "unmatched_shows",
            "watch_progress"
        ]
    );
    let journal: String = sqlx::query_scalar("PRAGMA journal_mode")
        .fetch_one(&mut connection)
        .await
        .unwrap();
    assert_eq!(journal, "wal");
}

#[tokio::test]
async fn opening_again_changes_nothing() {
    let (folder, file) = folder();
    Database::open(&file).await.unwrap().close().await;
    let before = std::fs::read(&file).unwrap();

    Database::open(&file).await.unwrap().close().await;

    assert!(std::fs::read(&file).unwrap() == before);
    assert_eq!(names(&folder), ["moonreel.db"]);
}

#[tokio::test]
async fn a_newer_database_is_read_and_never_written() {
    let (folder, file) = folder();
    Database::open(&file).await.unwrap().close().await;
    let mut connection = plain_connection(&file).await;
    sqlx::raw_sql(
        "INSERT INTO settings VALUES ('ui.theme', '\"light\"');
         PRAGMA user_version = 999;",
    )
    .execute(&mut connection)
    .await
    .unwrap();
    connection.close().await.unwrap();
    let before = std::fs::read(&file).unwrap();

    let database = Database::open(&file).await.unwrap();
    assert!(matches!(
        database.write_error(),
        Some(StorageError::NewerSchema { found: 999, .. })
    ));
    let defaults = SettingsDefaults {
        downloads_folder: "/videos/Moonreel".into(),
        pre_release: false,
    };
    let settings = SettingsStore::load(database.clone(), defaults)
        .await
        .unwrap();
    assert_eq!(
        serde_json::to_value(&*settings.current()).unwrap()["ui.theme"],
        "light"
    );
    let refused = settings.set("ui.theme", &json!("dark")).await.unwrap_err();
    assert_eq!(CommandError::from(refused).code, "storage.newer_schema");
    database.close().await;

    assert!(std::fs::read(&file).unwrap() == before);
    assert!(!names(&folder).iter().any(|name| name.contains(".bak-")));
}

#[tokio::test]
async fn a_damaged_file_is_named_as_such_and_kept() {
    let (_folder, file) = folder();
    let rubbish = "not a database ".repeat(100);
    std::fs::write(&file, &rubbish).unwrap();

    let error = Database::open(&file).await.unwrap_err();

    assert_eq!(CommandError::from(error).code, "storage.corrupt");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), rubbish);
}

#[tokio::test]
async fn a_folder_that_is_not_there_is_an_io_error() {
    let (folder, _) = folder();
    let error = Database::open(&folder.path().join("missing/moonreel.db"))
        .await
        .unwrap_err();
    let error = CommandError::from(error);
    assert_eq!(error.code, "storage.io");
    assert!(error.retryable);
}
