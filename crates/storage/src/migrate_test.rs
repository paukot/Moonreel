// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::{Path, PathBuf};

use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{ConnectOptions, SqliteConnection};
use tempfile::TempDir;

use crate::StorageError;
use crate::migrate::{MIGRATIONS, Migration, latest, run, version};

const PARENT_AND_CHILD: Migration = migration(
    1,
    "CREATE TABLE parent (id INTEGER PRIMARY KEY);
     CREATE TABLE child (parent_id INTEGER REFERENCES parent(id));
     INSERT INTO parent VALUES (1);
     INSERT INTO child VALUES (1);",
);

const fn migration(version: u32, sql: &'static str) -> Migration {
    Migration {
        version,
        sql,
        foreign_keys_off: false,
    }
}

struct Fixture {
    folder: TempDir,
    connection: SqliteConnection,
}

impl Fixture {
    async fn new() -> Self {
        let folder = TempDir::new().unwrap();
        let connection = SqliteConnectOptions::new()
            .filename(folder.path().join("test.db"))
            .create_if_missing(true)
            .foreign_keys(true)
            .connect()
            .await
            .unwrap();
        Self { folder, connection }
    }

    fn file(&self) -> PathBuf {
        self.folder.path().join("test.db")
    }

    async fn run(&mut self, migrations: &[Migration]) -> Result<(), StorageError> {
        let file = self.file();
        run(&mut self.connection, &file, migrations).await
    }

    async fn number(&mut self, sql: &'static str) -> i64 {
        sqlx::query_scalar(sql)
            .fetch_one(&mut self.connection)
            .await
            .unwrap()
    }

    fn backups(&self) -> Vec<String> {
        let mut names: Vec<_> = std::fs::read_dir(self.folder.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter(|name| name.contains(".bak-"))
            .collect();
        names.sort();
        names
    }
}

#[test]
fn the_list_matches_the_files() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("migrations");
    let mut files: Vec<_> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap())
        .collect();
    files.sort_by_key(|entry| entry.file_name());

    assert_eq!(files.len(), MIGRATIONS.len());
    for (index, (file, migration)) in files.iter().zip(MIGRATIONS).enumerate() {
        let name = file.file_name().into_string().unwrap();
        assert_eq!(migration.version as usize, index + 1);
        assert!(
            name.starts_with(&format!("{:04}_", migration.version)),
            "{name}"
        );
        assert_eq!(
            migration.sql,
            std::fs::read_to_string(file.path()).unwrap(),
            "{name}"
        );
    }
}

#[tokio::test]
async fn a_new_database_gets_every_migration_and_no_backup() {
    let mut db = Fixture::new().await;
    db.run(MIGRATIONS).await.unwrap();

    assert_eq!(
        version(&mut db.connection).await.unwrap(),
        latest(MIGRATIONS)
    );
    assert!(db.backups().is_empty());
}

#[tokio::test]
async fn an_existing_database_is_copied_first_and_two_copies_are_kept() {
    let steps = [
        PARENT_AND_CHILD,
        migration(2, "INSERT INTO parent VALUES (2);"),
        migration(3, "INSERT INTO parent VALUES (3);"),
        migration(4, "INSERT INTO parent VALUES (4);"),
    ];
    let mut db = Fixture::new().await;
    // Left by an attempt that crashed.
    std::fs::write(db.folder.path().join("test.db.bak-1.tmp"), "rubbish").unwrap();
    for count in 1..=steps.len() {
        db.run(&steps[..count]).await.unwrap();
    }

    assert_eq!(db.backups(), ["test.db.bak-2", "test.db.bak-3"]);
    let mut copy = SqliteConnectOptions::new()
        .filename(db.folder.path().join("test.db.bak-3"))
        .connect()
        .await
        .unwrap();
    assert_eq!(version(&mut copy).await.unwrap(), 3);
    let rows: i64 = sqlx::query_scalar("SELECT count(*) FROM parent")
        .fetch_one(&mut copy)
        .await
        .unwrap();
    assert_eq!(rows, 3);
}

#[tokio::test]
async fn a_failed_migration_changes_nothing_and_names_the_copy() {
    let mut db = Fixture::new().await;
    db.run(&[PARENT_AND_CHILD]).await.unwrap();

    let broken = migration(2, "DELETE FROM child; INSERT INTO nowhere VALUES (1);");
    let error = db.run(&[PARENT_AND_CHILD, broken]).await.unwrap_err();

    let StorageError::MigrationFailed {
        version: 2,
        backup: Some(backup),
        ..
    } = error
    else {
        panic!("{error:?}");
    };
    assert_eq!(backup, db.folder.path().join("test.db.bak-1"));
    assert_eq!(version(&mut db.connection).await.unwrap(), 1);
    assert_eq!(db.number("SELECT count(*) FROM child").await, 1);
}

#[tokio::test]
async fn a_marked_migration_rebuilds_a_table_and_foreign_keys_come_back() {
    let rebuild = Migration {
        version: 2,
        sql: "CREATE TABLE new_parent (id INTEGER PRIMARY KEY, name TEXT);
              INSERT INTO new_parent (id) SELECT id FROM parent;
              DROP TABLE parent;
              ALTER TABLE new_parent RENAME TO parent;",
        foreign_keys_off: true,
    };
    let mut db = Fixture::new().await;
    db.run(&[PARENT_AND_CHILD, rebuild]).await.unwrap();

    assert_eq!(db.number("SELECT count(*) FROM child").await, 1);
    assert_eq!(db.number("PRAGMA foreign_keys").await, 1);
}

#[tokio::test]
async fn a_marked_migration_that_orphans_a_row_is_undone() {
    let orphan = Migration {
        version: 2,
        sql: "DELETE FROM parent;",
        foreign_keys_off: true,
    };
    let mut db = Fixture::new().await;
    let error = db.run(&[PARENT_AND_CHILD, orphan]).await.unwrap_err();

    assert!(matches!(error, StorageError::MigrationFailed { .. }));
    assert_eq!(db.number("SELECT count(*) FROM parent").await, 1);
    assert_eq!(db.number("PRAGMA foreign_keys").await, 1);
}

#[tokio::test]
async fn unmatched_shows_are_added_beside_the_rows_of_the_first_version() {
    let mut db = Fixture::new().await;
    db.run(&MIGRATIONS[..1]).await.unwrap();
    sqlx::raw_sql(
        "INSERT INTO shows (anilist_id, title_romaji) VALUES (7, 'Show');
         INSERT INTO source_refs (anilist_id, provider, kind, token, updated_at)
           VALUES (7, 'made-up', 'bridge', 't', 1);
         INSERT INTO engine_packs VALUES
           ('p', '1', 'a', 'made-up', 1, 'b', 'bundled', 'active', 0, 'links', 1);",
    )
    .execute(&mut db.connection)
    .await
    .unwrap();

    db.run(&MIGRATIONS[..2]).await.unwrap();

    assert_eq!(version(&mut db.connection).await.unwrap(), 2);
    assert_eq!(db.backups(), ["test.db.bak-1"]);
    for (sql, count) in [
        ("SELECT count(*) FROM shows WHERE title_romaji = 'Show'", 1),
        ("SELECT count(*) FROM source_refs WHERE token = 't'", 1),
        (
            "SELECT count(*) FROM engine_packs WHERE state = 'active'",
            1,
        ),
        ("SELECT count(*) FROM unmatched_shows", 0),
    ] {
        assert_eq!(db.number(sql).await, count, "{sql}");
    }
}

#[tokio::test]
async fn images_and_the_large_cover_are_added_beside_the_rows_of_the_first_slice() {
    let mut db = Fixture::new().await;
    db.run(&MIGRATIONS[..2]).await.unwrap();
    sqlx::raw_sql(
        "INSERT INTO shows (anilist_id, title_romaji, cover_url, fetched_at)
           VALUES (7, 'Show', 'old', 5);
         INSERT INTO watch_progress (anilist_id, episode, episode_sort, updated_at)
           VALUES (7, '1', 1.0, 9);
         INSERT INTO unmatched_shows (provider, query, result_index, source_title, created_at)
           VALUES ('made-up', 'q', 1, 't', 1);",
    )
    .execute(&mut db.connection)
    .await
    .unwrap();

    db.run(&MIGRATIONS[..3]).await.unwrap();

    assert_eq!(version(&mut db.connection).await.unwrap(), 3);
    assert_eq!(db.backups(), ["test.db.bak-2"]);
    for (sql, count) in [
        (
            "SELECT count(*) FROM shows
             WHERE cover_url = 'old' AND cover_url_extra_large IS NULL AND fetched_at = 5",
            1,
        ),
        (
            "SELECT count(*) FROM watch_progress WHERE anilist_id = 7",
            1,
        ),
        ("SELECT count(*) FROM unmatched_shows", 1),
        ("SELECT count(*) FROM images", 0),
    ] {
        assert_eq!(db.number(sql).await, count, "{sql}");
    }
}
