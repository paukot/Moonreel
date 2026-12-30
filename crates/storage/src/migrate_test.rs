// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::{Path, PathBuf};

use moonreel_common::ids::{AnilistId, EpisodeNumber};
use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{ConnectOptions, Connection, SqliteConnection};
use tempfile::TempDir;

use crate::migrate::{MIGRATIONS, Migration, latest, run, version};
use crate::{Database, StorageError};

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

#[tokio::test]
async fn a_database_from_before_the_library_opens_with_a_copy_and_all_its_rows() {
    const ROWS: [(&str, i64); 6] = [
        (
            "SELECT count(*) FROM watch_progress
             WHERE anilist_id = 7 AND (episode, position_s, watched) = ('1', 1300.5, 1)",
            1,
        ),
        ("SELECT count(*) FROM watch_progress", 2),
        (
            "SELECT count(*) FROM history_events WHERE seconds_watched = 42.5",
            1,
        ),
        ("SELECT count(*) FROM shows WHERE seen_at = 6", 1),
        ("SELECT count(*) FROM source_refs WHERE verified = 1", 1),
        ("SELECT count(*) FROM settings WHERE value = '35'", 1),
    ];
    let mut db = Fixture::new().await;
    db.run(&MIGRATIONS[..3]).await.unwrap();
    sqlx::raw_sql(
        "INSERT INTO shows (anilist_id, title_romaji, fetched_at, seen_at)
           VALUES (7, 'Show', 5, 6);
         INSERT INTO source_refs (anilist_id, provider, kind, token, verified, updated_at)
           VALUES (7, 'made-up', 'bridge', 't', 1, 1);
         INSERT INTO watch_progress VALUES
           (7, '1', 1, 1300.5, 1400, 1, 8, 'sub', 9), (7, '2', 2, 61.5, 1400, 0, NULL, 'sub', 10);
         INSERT INTO history_events (anilist_id, episode, started_at, seconds_watched, backend)
           VALUES (7, '1', 7, 42.5, 'mpv');
         INSERT INTO settings VALUES ('playback.volume', '35');",
    )
    .execute(&mut db.connection)
    .await
    .unwrap();

    // As the app does it, not through the runner.
    let database = Database::open(&db.file()).await.unwrap();

    assert_eq!(
        version(&mut db.connection).await.unwrap(),
        latest(MIGRATIONS)
    );
    assert_eq!(db.backups(), ["test.db.bak-3"]);
    let second = EpisodeNumber("2".into());
    let progress = database.episode_progress(AnilistId(7), &second).await;
    assert_eq!(progress.unwrap().unwrap().seconds, 61.5);
    let source = database.source_of(AnilistId(7), "made-up").await.unwrap();
    assert!(source.is_some_and(|source| !source.needs_check));
    for (sql, count) in ROWS {
        assert_eq!(db.number(sql).await, count, "{sql}");
    }
    assert_eq!(db.number("SELECT count(*) FROM library_entries").await, 0);
    database.close().await;

    let mut copy = SqliteConnectOptions::new()
        .filename(db.folder.path().join("test.db.bak-3"))
        .connect()
        .await
        .unwrap();
    assert_eq!(version(&mut copy).await.unwrap(), 3);
    for (sql, count) in ROWS {
        let found: i64 = sqlx::query_scalar(sql).fetch_one(&mut copy).await.unwrap();
        assert_eq!(found, count, "{sql}");
    }
    copy.close().await.unwrap();
}

#[tokio::test]
async fn a_sitting_from_before_the_version_was_kept_has_none() {
    let mut db = Fixture::new().await;
    db.run(&MIGRATIONS[..4]).await.unwrap();
    sqlx::raw_sql(
        "INSERT INTO history_events (anilist_id, episode, started_at, seconds_watched, backend)
           VALUES (7, '1', 7, 42.5, 'mpv');",
    )
    .execute(&mut db.connection)
    .await
    .unwrap();

    db.run(&MIGRATIONS[..5]).await.unwrap();

    assert_eq!(db.backups(), ["test.db.bak-4"]);
    let sql = "SELECT count(*) FROM history_events WHERE seconds_watched = 42.5 AND mode IS NULL";
    assert_eq!(db.number(sql).await, 1);
}

#[tokio::test]
async fn downloads_are_added_beside_the_rows_of_the_version_before() {
    let mut db = Fixture::new().await;
    db.run(&MIGRATIONS[..6]).await.unwrap();
    sqlx::raw_sql(
        "INSERT INTO shows (anilist_id, title_romaji) VALUES (7, 'Show');
         INSERT INTO source_refs (anilist_id, provider, kind, token, updated_at, imported)
           VALUES (7, 'made-up', 'bridge', 't', 1, 1);",
    )
    .execute(&mut db.connection)
    .await
    .unwrap();

    db.run(&MIGRATIONS[..7]).await.unwrap();

    assert_eq!(db.backups(), ["test.db.bak-6"]);
    for (sql, count) in [
        ("SELECT count(*) FROM shows WHERE title_romaji = 'Show'", 1),
        ("SELECT count(*) FROM source_refs WHERE imported", 1),
        ("SELECT count(*) FROM downloads", 0),
    ] {
        assert_eq!(db.number(sql).await, count, "{sql}");
    }
}

#[tokio::test]
async fn a_job_from_before_files_were_kept_is_read_with_the_new_columns_empty() {
    let mut db = Fixture::new().await;
    db.run(&MIGRATIONS[..7]).await.unwrap();
    sqlx::raw_sql(
        "INSERT INTO downloads (anilist_id, title, episode, episode_sort, mode, quality_pref,
                                subtitles, state, downloaded, temp_dir, order_index, created_at,
                                updated_at)
           VALUES (7, 'T', '1', 1, 'sub', 'best', 'embed', 'finishing', 1, '/t', 1, 80, 80);",
    )
    .execute(&mut db.connection)
    .await
    .unwrap();

    db.run(&MIGRATIONS[..8]).await.unwrap();

    assert_eq!(db.backups(), ["test.db.bak-7"]);
    for (sql, count) in [
        ("SELECT count(*) FROM downloads", 1),
        (
            "SELECT count(*) FROM downloads WHERE downloaded AND target_path = ''
               AND placing IS NULL AND conflict IS NULL AND NOT was_invalid AND NOT keeps_anyway",
            1,
        ),
        ("SELECT count(*) FROM download_files", 0),
    ] {
        assert_eq!(db.number(sql).await, count, "{sql}");
    }
}

#[tokio::test]
async fn the_active_pack_from_before_signed_packs_counts_as_activated() {
    let mut db = Fixture::new().await;
    db.run(&MIGRATIONS[..8]).await.unwrap();
    sqlx::raw_sql(
        "INSERT INTO engine_packs (id, ani_cli_version, ani_cli_sha256, provider, origin, state,
                                   installed_at)
           VALUES ('a', '1', 'x', 'made-up', 'bundled', 'active', 70),
                  ('b', '1', 'y', 'made-up', 'untested', 'installed', 60);",
    )
    .execute(&mut db.connection)
    .await
    .unwrap();

    db.run(&MIGRATIONS[..9]).await.unwrap();

    assert_eq!(db.backups(), ["test.db.bak-8"]);
    for (sql, count) in [
        ("SELECT activated_at FROM engine_packs WHERE id = 'a'", 70),
        (
            "SELECT count(*) FROM engine_packs WHERE id = 'b' AND activated_at IS NULL",
            1,
        ),
        (
            "SELECT count(*) FROM engine_packs WHERE test_result IS NOT NULL",
            0,
        ),
        ("SELECT count(*) FROM engine_manifest", 0),
    ] {
        assert_eq!(db.number(sql).await, count, "{sql}");
    }
}

#[tokio::test]
async fn what_the_engine_and_the_downloads_kept_goes_and_the_rest_stays() {
    let mut db = Fixture::new().await;
    db.run(&MIGRATIONS[..13]).await.unwrap();
    sqlx::raw_sql(
        "INSERT INTO shows (anilist_id, title_romaji) VALUES (7, 'Show');
         INSERT INTO source_refs (anilist_id, provider, kind, token, updated_at)
           VALUES (7, 'made-up', 'bridge', 't', 1);
         INSERT INTO watch_progress (anilist_id, episode, episode_sort, position_s, watched,
                                     updated_at)
           VALUES (7, '1', 1, 30, 1, 90);
         INSERT INTO settings (key, value) VALUES ('downloads.parallel', '3');
         INSERT INTO downloads (anilist_id, title, episode, episode_sort, mode, quality_pref,
                                subtitles, state, downloaded, temp_dir, order_index, created_at,
                                updated_at)
           VALUES (7, 'T', '1', 1, 'sub', 'best', 'embed', 'done', 1, '/t', 1, 80, 80);
         INSERT INTO download_files (anilist_id, title, episode, episode_sort, mode, path,
                                     size_bytes, subtitles, added_at)
           VALUES (7, 'T', '1', 1, 'sub', '/videos/T 1.mp4', 9, 'none', 81);
         INSERT INTO engine_packs (id, ani_cli_version, ani_cli_sha256, provider, origin, state,
                                   installed_at)
           VALUES ('a', '1', 'x', 'made-up', 'bundled', 'active', 70);
         INSERT INTO engine_health (at, op, pack_id, mode, outcome, duration_ms)
           VALUES (71, 'search', 'a', 'bridge', 'ok', 12);
         INSERT INTO engine_manifest (only_row, signed, sequence, signed_by, accepted_at)
           VALUES (1, x'00', 4, 'current', 72);",
    )
    .execute(&mut db.connection)
    .await
    .unwrap();

    db.run(&MIGRATIONS[..14]).await.unwrap();

    assert_eq!(db.backups(), ["test.db.bak-13"]);
    let left = "SELECT count(*) FROM sqlite_master
                WHERE name LIKE 'engine%' OR name LIKE 'download%'";
    for (sql, count) in [
        (left, 0),
        ("SELECT count(*) FROM shows WHERE title_romaji = 'Show'", 1),
        ("SELECT count(*) FROM source_refs WHERE anilist_id = 7", 1),
        ("SELECT count(*) FROM watch_progress WHERE watched", 1),
        // A setting that is retired stays, unread.
        (
            "SELECT count(*) FROM settings WHERE key = 'downloads.parallel'",
            1,
        ),
    ] {
        assert_eq!(db.number(sql).await, count, "{sql}");
    }
}

#[tokio::test]
async fn a_show_keeps_its_largest_cover_under_the_one_name() {
    let mut db = Fixture::new().await;
    db.run(&MIGRATIONS[..14]).await.unwrap();
    sqlx::raw_sql(
        "INSERT INTO images (key, url, file, bytes, fetched_at, last_used_at) VALUES
           ('cover:7:large', 'https://cdn/l', 'aa/l', 1, 5, 5),
           ('cover:7:extra_large', 'https://cdn/x', 'aa/x', 2, 5, 6),
           ('banner:7', 'https://cdn/b', 'aa/b', 3, 5, 7)",
    )
    .execute(&mut db.connection)
    .await
    .unwrap();

    db.run(&MIGRATIONS[..15]).await.unwrap();

    for (sql, count) in [
        ("SELECT count(*) FROM images", 2),
        (
            "SELECT count(*) FROM images WHERE key = 'cover:7' AND file = 'aa/x'",
            1,
        ),
        ("SELECT count(*) FROM images WHERE key = 'banner:7'", 1),
    ] {
        assert_eq!(db.number(sql).await, count, "{sql}");
    }
}

#[tokio::test]
async fn the_lists_of_home_move_out_of_the_settings_and_are_asked_for_anew() {
    let mut db = Fixture::new().await;
    db.run(&MIGRATIONS[..15]).await.unwrap();
    sqlx::raw_sql(
        r#"INSERT INTO settings (key, value) VALUES
           ('catalog.home_cache', '{"trending":null}'), ('appearance.theme', '"dark"')"#,
    )
    .execute(&mut db.connection)
    .await
    .unwrap();

    db.run(&MIGRATIONS[..16]).await.unwrap();

    for (sql, count) in [
        ("SELECT count(*) FROM catalog_answers", 0),
        ("SELECT count(*) FROM settings", 1),
        (
            "SELECT count(*) FROM settings WHERE key = 'appearance.theme'",
            1,
        ),
    ] {
        assert_eq!(db.number(sql).await, count, "{sql}");
    }
}

#[tokio::test]
async fn an_entry_gains_what_the_trackers_know_beside_what_it_says() {
    let mut db = Fixture::new().await;
    db.run(&MIGRATIONS[..20]).await.unwrap();
    sqlx::raw_sql(
        "INSERT INTO library_entries (anilist_id, status, progress, notes, created_at, updated_at)
           VALUES (7, 'completed', 12, 'Mine.', 10, 20);
         INSERT INTO tracker_accounts (tracker, username, user_id, status, created_at)
           VALUES ('anilist', 'm', '1', 'connected', 5);
         INSERT INTO tracker_links (tracker, anilist_id, remote_media_id, remote_status,
                                    remote_progress, synced_local_updated_at)
           VALUES ('anilist', 7, '7', 'COMPLETED', 12, 20);",
    )
    .execute(&mut db.connection)
    .await
    .unwrap();

    db.run(&MIGRATIONS[..21]).await.unwrap();

    assert_eq!(db.backups(), ["test.db.bak-20"]);
    for sql in [
        "SELECT count(*) FROM library_entries WHERE progress = 12 AND notes = 'Mine.'
           AND private = 0 AND hidden_from_status_lists = 0 AND priority = 0 AND tags = '[]'",
        "SELECT count(*) FROM tracker_links WHERE remote_details IS NULL",
        "SELECT count(*) FROM tracker_accounts WHERE score_format IS NULL",
    ] {
        assert_eq!(db.number(sql).await, 1, "{sql}");
    }
}

#[tokio::test]
async fn an_account_stays_signed_in_when_there_is_more_to_know_of_it() {
    let mut db = Fixture::new().await;
    db.run(&MIGRATIONS[..21]).await.unwrap();
    sqlx::raw_sql(
        "INSERT INTO tracker_accounts (tracker, username, user_id, status, created_at, score_format)
           VALUES ('anilist', 'm', '1', 'connected', 5, 'stars')",
    )
    .execute(&mut db.connection)
    .await
    .unwrap();

    db.run(&MIGRATIONS[..22]).await.unwrap();

    let sql =
        "SELECT count(*) FROM tracker_accounts WHERE username = 'm' AND score_format = 'stars'
       AND avatar_url IS NULL AND title_language IS NULL AND unread = 0";
    assert_eq!(db.number(sql).await, 1);
}
