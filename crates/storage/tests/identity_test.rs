// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use moonreel_common::ids::{AnilistId, EpisodeNumber};
use moonreel_storage::{Database, LibraryStatus};
use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{ConnectOptions, SqliteConnection};
use tempfile::TempDir;

const WRONG: AnilistId = AnilistId(1);
const RIGHT: AnilistId = AnilistId(2);

async fn filled(sql: &'static str) -> (TempDir, Database, SqliteConnection) {
    let folder = TempDir::new().unwrap();
    let file = folder.path().join("test.db");
    let database = Database::open(&file).await.unwrap();
    let mut plain = SqliteConnectOptions::new()
        .filename(&file)
        .connect()
        .await
        .unwrap();
    sqlx::raw_sql(sql).execute(&mut plain).await.unwrap();
    (folder, database, plain)
}

async fn texts(plain: &mut SqliteConnection, sql: &'static str) -> Vec<String> {
    sqlx::query_scalar(sql).fetch_all(plain).await.unwrap()
}

#[tokio::test]
async fn everything_moves_to_an_id_that_has_nothing() {
    let (_folder, database, mut plain) = filled(
        "INSERT INTO watch_progress VALUES (1, '1', 1, 5, 10, 1, 100, 'sub', 100);
         INSERT INTO history_events (anilist_id, episode, started_at, backend)
           VALUES (1, '1', 1, 'mpv'), (1, '1', 2, 'mpv');
         INSERT INTO source_refs (anilist_id, provider, kind, query, result_index, needs_check,
                                  updated_at)
           VALUES (1, 'p', 'fallback', 'q', 3, 1, 9);
         INSERT INTO source_episodes VALUES (1, 'p', 'any', '[\"1\"]', 9);
         INSERT INTO library_entries (anilist_id, status, progress, notes, created_at, updated_at)
           VALUES (1, 'watching', 1, 'mine', 50, 60);
         INSERT INTO continue_hidden VALUES (1, 70);",
    )
    .await;

    database.rekey_show(WRONG, RIGHT, 200).await.unwrap();

    for (sql, count) in [
        (
            "SELECT count(*) || '' FROM watch_progress WHERE anilist_id = 2 AND watched",
            "1",
        ),
        (
            "SELECT count(*) || '' FROM history_events WHERE anilist_id = 2",
            "2",
        ),
        (
            "SELECT count(*) || '' FROM source_refs WHERE anilist_id = 2 AND needs_check",
            "1",
        ),
        (
            "SELECT count(*) || '' FROM source_episodes WHERE anilist_id = 2",
            "1",
        ),
        (
            "SELECT count(*) || '' FROM continue_hidden WHERE anilist_id = 2",
            "1",
        ),
    ] {
        assert_eq!(texts(&mut plain, sql).await, [count], "{sql}");
    }
    let entry = database.library_entry(RIGHT).await.unwrap().unwrap();
    assert_eq!((entry.progress, entry.notes.as_deref()), (1, Some("mine")));
    // A change made here, so a tracker hears of it.
    assert_eq!((entry.created_at, entry.updated_at), (50, 200));
}

/// Fails when a table gets an `anilist_id` and nobody thought of re-keying.
#[tokio::test]
async fn no_table_keeps_a_row_of_the_old_id() {
    let (_folder, database, mut plain) = filled("").await;
    let tables = texts(
        &mut plain,
        "SELECT m.name FROM sqlite_schema AS m, pragma_table_info(m.name) AS c
         WHERE m.type = 'table' AND c.name = 'anilist_id' AND m.name <> 'shows' ORDER BY m.name",
    )
    .await;
    for table in &tables {
        // Every column that must have a value gets the number 1.
        let columns = sqlx::query_scalar::<_, String>(
            "SELECT group_concat(name) FROM pragma_table_info(?)
             WHERE \"notnull\" OR pk OR name = 'anilist_id'",
        )
        .bind(table)
        .fetch_one(&mut plain)
        .await
        .unwrap();
        let ones = vec!["1"; columns.split(',').count()].join(",");
        let sql = format!("INSERT INTO {table} ({columns}) VALUES ({ones})");
        sqlx::query(sqlx::AssertSqlSafe(sql))
            .execute(&mut plain)
            .await
            .unwrap();
    }
    sqlx::query("UPDATE library_entries SET status = 'watching'")
        .execute(&mut plain)
        .await
        .unwrap();

    database.rekey_show(WRONG, RIGHT, 200).await.unwrap();

    for table in &tables {
        let sql = format!("SELECT anilist_id FROM {table}");
        let ids: Vec<u32> = sqlx::query_scalar(sqlx::AssertSqlSafe(sql))
            .fetch_all(&mut plain)
            .await
            .unwrap();
        assert_eq!(ids, [2], "{table}");
    }
}

#[tokio::test]
async fn the_newest_position_wins_and_no_mark_is_lost() {
    let (_folder, database, _plain) = filled(
        "INSERT INTO watch_progress VALUES
           -- Newest under the wrong ID, watched under the right one.
           (1, '1', 1, 50, NULL, 0, NULL, 'dub', 200), (2, '1', 1, 9, 100, 1, 100, 'sub', 100),
           -- The other way round.
           (1, '2', 2, 50, 100, 1, 110, 'sub', 110), (2, '2', 2, 9, NULL, 0, NULL, 'sub', 210),
           -- Watched under both.
           (1, '3', 3, 1, 100, 1, 120, 'sub', 120), (2, '3', 3, 2, 100, 1, 130, 'sub', 130),
           -- Under one only.
           (1, '4', 4, 40, 100, 0, NULL, 'sub', 140), (2, '5', 5, 60, 100, 0, NULL, 'sub', 150);",
    )
    .await;

    database.rekey_show(WRONG, RIGHT, 300).await.unwrap();

    assert!(database.show_progress(WRONG).await.unwrap().is_empty());
    for (number, seconds, duration, watched_at) in [
        ("1", 50.0, 100.0, Some(100)),
        ("2", 9.0, 100.0, Some(110)),
        ("3", 2.0, 100.0, Some(120)),
        ("4", 40.0, 100.0, None),
        ("5", 60.0, 100.0, None),
    ] {
        let episode = EpisodeNumber(number.into());
        let row = database.episode_progress(RIGHT, &episode).await.unwrap();
        let row = row.unwrap();
        assert_eq!(
            (row.seconds, row.duration),
            (seconds, Some(duration)),
            "{number}"
        );
        assert_eq!(
            (row.watched, row.watched_at),
            (watched_at.is_some(), watched_at)
        );
    }
}

#[tokio::test]
async fn two_entries_become_one_with_the_newest_status() {
    // Whichever side is the newest.
    for newest_is_wrong in [true, false] {
        let (_folder, database, mut plain) = filled(
            "INSERT INTO watch_progress VALUES
               (1, '1', 1, 0, NULL, 1, 1, NULL, 1), (2, '2', 2, 0, NULL, 1, 1, NULL, 1),
               (1, '3', 3, 0, NULL, 1, 1, NULL, 1);
             INSERT INTO library_entries VALUES
               (1, 'watching', 1, NULL, '2026-02-01', NULL, 0, 'one', 10, 100),
               (2, 'watching', 0, 80, '2026-01-01', '2026-03-01', 2, 'two', 20, 100);",
        )
        .await;
        let newest = if newest_is_wrong { WRONG } else { RIGHT };
        sqlx::query(
            "UPDATE library_entries SET status = 'paused', updated_at = 101 WHERE anilist_id = ?",
        )
        .bind(newest.0)
        .execute(&mut plain)
        .await
        .unwrap();

        database.rekey_show(WRONG, RIGHT, 300).await.unwrap();

        assert_eq!(database.library_entry(WRONG).await.unwrap(), None);
        let entry = database.library_entry(RIGHT).await.unwrap().unwrap();
        assert_eq!(entry.status, LibraryStatus::Paused);
        // Together the marks reach 3.
        assert_eq!(
            (entry.progress, entry.score, entry.rewatches),
            (3, Some(80), 2)
        );
        assert_eq!(entry.started_on.as_deref(), Some("2026-01-01"));
        assert_eq!(entry.finished_on.as_deref(), Some("2026-03-01"));
        let notes = if newest_is_wrong {
            "one\n\ntwo"
        } else {
            "two\n\none"
        };
        assert_eq!(entry.notes.as_deref(), Some(notes));
        assert_eq!((entry.created_at, entry.updated_at), (10, 300));
    }
}

#[tokio::test]
async fn one_address_per_provider_stays_with_its_lists() {
    let (_folder, database, mut plain) = filled(
        "INSERT INTO source_refs (anilist_id, provider, kind, token, manual, updated_at) VALUES
           (1, 'newer', 'bridge', 'wrong', 0, 9), (2, 'newer', 'bridge', 'right', 0, 5),
           (1, 'older', 'bridge', 'wrong', 0, 5), (2, 'older', 'bridge', 'right', 0, 9),
           (1, 'chosen', 'bridge', 'wrong', 0, 9), (2, 'chosen', 'bridge', 'right', 1, 5);
         INSERT INTO source_episodes VALUES
           (1, 'newer', 'any', 'wrong', 1), (2, 'newer', 'any', 'right', 2),
           (2, 'newer', 'sub', 'right', 2),
           (1, 'older', 'any', 'wrong', 9), (2, 'older', 'any', 'right', 2),
           (1, 'chosen', 'sub', 'wrong', 9),
           (1, 'bare', 'any', 'wrong', 9);",
    )
    .await;

    database.rekey_show(WRONG, RIGHT, 300).await.unwrap();

    let refs = "SELECT anilist_id || provider || ' ' || token FROM source_refs ORDER BY provider";
    assert_eq!(
        texts(&mut plain, refs).await,
        ["2chosen right", "2newer wrong", "2older right"]
    );
    let lists = "SELECT anilist_id || provider || ' ' || mode || ' ' || episodes
                 FROM source_episodes ORDER BY provider, mode";
    assert_eq!(
        texts(&mut plain, lists).await,
        ["2bare any wrong", "2newer any wrong", "2older any right"]
    );
}

#[tokio::test]
async fn a_show_moved_to_itself_keeps_everything() {
    let (_folder, database, _plain) = filled(
        "INSERT INTO watch_progress VALUES (1, '1', 1, 5, 10, 1, 100, 'sub', 100);
         INSERT INTO library_entries (anilist_id, status, created_at, updated_at)
           VALUES (1, 'watching', 50, 60);",
    )
    .await;

    database.rekey_show(WRONG, WRONG, 200).await.unwrap();

    assert_eq!(database.show_progress(WRONG).await.unwrap().len(), 1);
    let entry = database.library_entry(WRONG).await.unwrap().unwrap();
    assert_eq!(entry.updated_at, 60);
}
