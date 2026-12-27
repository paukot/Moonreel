// SPDX-License-Identifier: GPL-3.0-or-later

// clippy.toml reaches only `#[test]` functions, not the helpers beside them.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::path::{Path, PathBuf};

use moonreel_storage::{Database, StorageError, newest_backup, restore_backup, start_fresh};
use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{ConnectOptions, Connection, SqliteConnection};
use tempfile::TempDir;

const NOT_A_DATABASE: &str = "rubbish rubbish rubbish rubbish ";

fn folder() -> (TempDir, PathBuf) {
    let folder = TempDir::new().unwrap();
    let file = folder.path().join("moonreel.db");
    (folder, file)
}

fn names(folder: &TempDir) -> Vec<String> {
    let mut names: Vec<_> = std::fs::read_dir(folder.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn write(folder: &TempDir, name: &str, content: &str) {
    std::fs::write(folder.path().join(name), content).unwrap();
}

fn read(folder: &TempDir, name: &str) -> String {
    std::fs::read_to_string(folder.path().join(name)).unwrap()
}

async fn plain_connection(file: &Path) -> SqliteConnection {
    SqliteConnectOptions::new()
        .filename(file)
        .create_if_missing(true)
        .connect()
        .await
        .unwrap()
}

#[test]
fn the_newest_backup_that_can_be_read_is_taken() {
    let (folder, file) = folder();
    for name in [
        "moonreel.db.bak-1",
        "moonreel.db.bak-3",
        // Made by a newer Moonreel.
        "moonreel.db.bak-999",
        // Cut off while it was written.
        "moonreel.db.bak-4.tmp",
        "other.db.bak-5",
    ] {
        write(&folder, name, name);
    }

    let found = newest_backup(&file).unwrap().unwrap();

    assert_eq!(found.file, folder.path().join("moonreel.db.bak-3"));
    assert!(found.made_at.is_some_and(|made_at| made_at > 0));
}

#[test]
fn there_is_no_backup_of_a_database_that_has_had_none() {
    let (folder, file) = folder();
    write(&folder, "moonreel.db", NOT_A_DATABASE);

    assert_eq!(newest_backup(&file).unwrap(), None);
    assert!(matches!(
        restore_backup(&file, 100),
        Err(StorageError::File(_))
    ));
    assert_eq!(names(&folder), ["moonreel.db"]);
}

#[tokio::test]
async fn a_restored_backup_opens_and_the_damaged_one_is_kept() {
    let (folder, file) = folder();
    let mut good = plain_connection(&folder.path().join("moonreel.db.bak-1")).await;
    sqlx::raw_sql(include_str!("../migrations/0001_first_slice.sql"))
        .execute(&mut good)
        .await
        .unwrap();
    sqlx::raw_sql("PRAGMA user_version = 1")
        .execute(&mut good)
        .await
        .unwrap();
    good.close().await.unwrap();
    write(&folder, "moonreel.db", NOT_A_DATABASE);
    write(&folder, "moonreel.db-wal", "old log");
    write(&folder, "moonreel.db-shm", "old index");
    assert!(matches!(
        Database::open(&file).await,
        Err(StorageError::Corrupt(_))
    ));
    // Opening a damaged file may have touched what lies beside it.
    write(&folder, "moonreel.db-wal", "old log");
    write(&folder, "moonreel.db-shm", "old index");

    restore_backup(&file, 100).unwrap();

    assert_eq!(read(&folder, "moonreel.db.damaged-100"), NOT_A_DATABASE);
    assert_eq!(read(&folder, "moonreel.db.damaged-100-wal"), "old log");
    assert_eq!(read(&folder, "moonreel.db.damaged-100-shm"), "old index");
    assert_eq!(
        names(&folder),
        [
            "moonreel.db",
            "moonreel.db.bak-1",
            "moonreel.db.damaged-100",
            "moonreel.db.damaged-100-shm",
            "moonreel.db.damaged-100-wal",
        ]
    );
    Database::open(&file).await.unwrap().close().await;
}

#[tokio::test]
async fn starting_fresh_keeps_the_damaged_one_and_the_backups() {
    let (folder, file) = folder();
    write(&folder, "moonreel.db", NOT_A_DATABASE);
    write(&folder, "moonreel.db-wal", "old log");
    write(&folder, "moonreel.db.bak-1", "a backup");
    write(&folder, "moonreel.db.restore.tmp", "half a backup");

    start_fresh(&file, 100).unwrap();

    assert_eq!(
        names(&folder),
        [
            "moonreel.db.bak-1",
            "moonreel.db.damaged-100",
            "moonreel.db.damaged-100-wal",
        ]
    );
    assert_eq!(read(&folder, "moonreel.db.damaged-100"), NOT_A_DATABASE);
    Database::open(&file).await.unwrap().close().await;
}

#[test]
fn nothing_goes_when_the_damaged_one_cannot_be_copied() {
    let (folder, file) = folder();
    write(&folder, "moonreel.db", NOT_A_DATABASE);
    write(&folder, "moonreel.db-wal", "old log");
    write(&folder, "moonreel.db.bak-1", "a backup");
    // A folder in the way of the copy stands for a disk that cannot be written.
    std::fs::create_dir(folder.path().join("moonreel.db.damaged-100")).unwrap();

    assert!(start_fresh(&file, 100).is_err());
    assert!(restore_backup(&file, 100).is_err());

    assert_eq!(read(&folder, "moonreel.db"), NOT_A_DATABASE);
    assert_eq!(read(&folder, "moonreel.db-wal"), "old log");
    // Nothing of the tries is left to fill the disk.
    assert_eq!(
        names(&folder),
        [
            "moonreel.db",
            "moonreel.db-wal",
            "moonreel.db.bak-1",
            "moonreel.db.damaged-100",
        ]
    );

    // Nor when the copy of the database was made before the one beside it failed.
    std::fs::create_dir(folder.path().join("moonreel.db.damaged-200-wal")).unwrap();
    assert!(restore_backup(&file, 200).is_err());
    assert_eq!(
        names(&folder),
        [
            "moonreel.db",
            "moonreel.db-wal",
            "moonreel.db.bak-1",
            "moonreel.db.damaged-100",
            "moonreel.db.damaged-200-wal",
        ]
    );
}
