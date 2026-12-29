// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::ids::{AnilistId, EpisodeNumber, SourceRef, SourceRefKind, SourceShow};
use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{ConnectOptions, SqliteConnection};
use tempfile::TempDir;

use crate::identity::rekey_show;
use crate::{Database, Guess, GuessOutcome, LibraryRules, LibraryStatus, StoredSource, Word};

const WRONG: AnilistId = AnilistId(1);
const RIGHT: AnilistId = AnilistId(2);
const RULES: LibraryRules = LibraryRules {
    auto_add: true,
    auto_complete: true,
};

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

async fn rekey(database: &Database, from: AnilistId, to: AnilistId, rules: LibraryRules, now: i64) {
    let mut transaction = database.writer().unwrap().begin().await.unwrap();
    rekey_show(&mut transaction, from, to, rules, now)
        .await
        .unwrap();
    transaction.commit().await.unwrap();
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
         INSERT INTO continue_hidden VALUES (1, 70);
         INSERT INTO downloads (anilist_id, title, episode, episode_sort, mode, quality_pref,
                                subtitles, state, temp_dir, order_index, created_at, updated_at)
           VALUES (1, 'T', '1', 1, 'sub', 'best', 'embed', 'paused', '/t', 1, 80, 80);",
    )
    .await;

    rekey(&database, WRONG, RIGHT, RULES, 200).await;

    for (sql, count) in [
        (
            "SELECT count(*) || '' FROM downloads WHERE anilist_id = 2 AND state = 'paused'",
            "1",
        ),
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

#[tokio::test]
async fn of_two_files_for_one_episode_the_better_one_stays_known() {
    // Each path tells what the file is: under which ID, and whether it has to win.
    let (_folder, database, mut plain) = filled(
        "INSERT INTO download_files (anilist_id, title, episode, episode_sort, mode, path,
                                     size_bytes, subtitles, found_seconds, missing, added_at)
         VALUES (1, 'T', '1', 1, 'sub', 'old 1 wins', 1, 'none', NULL, 0, 5),
                (2, 'T', '1', 1, 'sub', 'new 1', 1, 'none', NULL, 1, 9),
                (1, 'T', '2', 2, 'sub', 'old 2', 1, 'none', 60, 0, 9),
                (2, 'T', '2', 2, 'sub', 'new 2 wins', 1, 'none', NULL, 0, 5),
                (1, 'T', '3', 3, 'sub', 'old 3 wins', 1, 'none', NULL, 0, 9),
                (2, 'T', '3', 3, 'sub', 'new 3', 1, 'none', NULL, 0, 5),
                (1, 'T', '4', 4, 'sub', 'old 4 wins', 1, 'none', NULL, 0, 5),
                (2, 'T', '4', 4, 'dub', 'new 4 wins', 1, 'none', NULL, 0, 5);",
    )
    .await;

    rekey(&database, WRONG, RIGHT, RULES, 200).await;

    let sql = "SELECT anilist_id || ' ' || path FROM download_files ORDER BY path";
    assert_eq!(
        texts(&mut plain, sql).await,
        [
            "2 new 2 wins",
            "2 new 4 wins",
            "2 old 1 wins",
            "2 old 3 wins",
            "2 old 4 wins"
        ]
    );
}

/// Fails when a table gets an `anilist_id` and nobody thought of re-keying.
#[tokio::test]
async fn no_table_keeps_a_row_of_the_old_id() {
    let (_folder, database, mut plain) = filled(
        "INSERT INTO library_roots (id, path, label, enabled) VALUES (1, '/tmp/root', 'root', 1);",
    )
    .await;
    let mut tables = texts(
        &mut plain,
        "SELECT m.name FROM sqlite_schema AS m, pragma_table_info(m.name) AS c
         WHERE m.type = 'table' AND c.name = 'anilist_id'
           AND m.name NOT IN ('shows', 'episode_metadata', 'notified_episodes') ORDER BY m.name",
    )
    .await;
    // `local_files` references `local_groups`, so insert `local_groups` first.
    if let (Some(files_pos), Some(groups_pos)) = (
        tables.iter().position(|t| t == "local_files"),
        tables.iter().position(|t| t == "local_groups"),
    ) && files_pos < groups_pos
    {
        tables.swap(files_pos, groups_pos);
    }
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

    rekey(&database, WRONG, RIGHT, RULES, 200).await;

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

    rekey(&database, WRONG, RIGHT, RULES, 300).await;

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

        rekey(&database, WRONG, RIGHT, RULES, 300).await;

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

    rekey(&database, WRONG, RIGHT, RULES, 300).await;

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

    rekey(&database, WRONG, WRONG, RULES, 200).await;

    assert_eq!(database.show_progress(WRONG).await.unwrap().len(), 1);
    let entry = database.library_entry(WRONG).await.unwrap().unwrap();
    assert_eq!(entry.updated_at, 60);
}

#[tokio::test]
async fn a_show_the_user_completed_or_dropped_stays_so() {
    use LibraryStatus::{Completed, Dropped, Paused, Watching};
    // The wrong show has one episode, so a mark there can complete it by count.
    for (wrong, right, expected) in [
        (Watching, Dropped, Dropped),
        (Watching, Completed, Completed),
        (Completed, Dropped, Dropped),
        (Watching, Paused, Watching),
        // Set by hand and newer.
        (Dropped, Completed, Dropped),
    ] {
        let (_folder, database, mut plain) = filled(
            "INSERT INTO shows (anilist_id, status, episodes_total) VALUES
               (1, 'FINISHED', 1), (2, 'FINISHED', 12);
             INSERT INTO watch_progress VALUES (1, '1', 1, 0, NULL, 1, 100, NULL, 100);",
        )
        .await;
        for (id, status, progress, time) in [(WRONG, wrong, 1, 100), (RIGHT, right, 0, 50)] {
            sqlx::query(
                "INSERT INTO library_entries (anilist_id, status, progress, created_at, updated_at)
                 VALUES (?, ?, ?, 1, ?)",
            )
            .bind(id.0)
            .bind(status)
            .bind(progress)
            .bind(time)
            .execute(&mut plain)
            .await
            .unwrap();
        }

        rekey(&database, WRONG, RIGHT, RULES, 300).await;

        let entry = database.library_entry(RIGHT).await.unwrap().unwrap();
        assert_eq!(entry.status, expected, "{wrong:?} into {right:?}");
        assert_eq!(entry.progress, 1);
    }
}

#[tokio::test]
async fn a_moved_show_is_completed_by_its_own_episodes() {
    use LibraryStatus::{Completed, Watching};
    let day = Some("2026-02-01");
    // Two episodes are watched. The totals are of a finished show, None is one not known.
    for (wrong_total, right_total, status, progress, expected) in [
        // Completed by the count of the wrong show.
        (Some(2), Some(4), Completed, 2, (Watching, None)),
        (Some(2), Some(2), Completed, 2, (Completed, day)),
        (Some(2), None, Completed, 2, (Completed, day)),
        // Completed by the user, whatever the count says.
        (Some(9), Some(4), Completed, 2, (Completed, day)),
        (None, Some(4), Completed, 2, (Completed, day)),
        // Put back to `watching` by the user.
        (Some(2), Some(2), Watching, 2, (Watching, day)),
    ] {
        let (_folder, database, mut plain) = filled(
            "INSERT INTO watch_progress VALUES
               (1, '1', 1, 0, NULL, 1, 100, NULL, 100), (1, '2', 2, 0, NULL, 1, 100, NULL, 100);",
        )
        .await;
        for (id, total) in [(WRONG, wrong_total), (RIGHT, right_total)] {
            sqlx::query(
                "INSERT INTO shows (anilist_id, status, episodes_total) VALUES (?, 'FINISHED', ?)",
            )
            .bind(id.0)
            .bind(total)
            .execute(&mut plain)
            .await
            .unwrap();
        }
        sqlx::query("INSERT INTO library_entries VALUES (1, ?, ?, NULL, NULL, ?, 0, NULL, 1, 100)")
            .bind(status)
            .bind(progress)
            .bind(day)
            .execute(&mut plain)
            .await
            .unwrap();

        rekey(&database, WRONG, RIGHT, RULES, 300).await;

        let entry = database.library_entry(RIGHT).await.unwrap().unwrap();
        assert_eq!(
            (entry.status, entry.finished_on.as_deref()),
            expected,
            "{status:?} at {progress} of {wrong_total:?}, then of {right_total:?}"
        );
    }
}

#[tokio::test]
async fn a_move_that_reaches_the_last_episode_completes_the_show() {
    let off = LibraryRules {
        auto_complete: false,
        ..RULES
    };
    for (rules, expected) in [
        (RULES, LibraryStatus::Completed),
        (off, LibraryStatus::Watching),
    ] {
        let (_folder, database, mut plain) = filled(
            "INSERT INTO shows (anilist_id, status, episodes_total) VALUES
               (1, 'FINISHED', 4), (2, 'FINISHED', 2);
             INSERT INTO watch_progress VALUES
               (1, '1', 1, 0, NULL, 1, 100, NULL, 100),
               (1, '2', 2, 0, NULL, 1, 8640000, NULL, 8640000);
             INSERT INTO library_entries (anilist_id, status, progress, created_at, updated_at)
               VALUES (1, 'watching', 2, 1, 100);",
        )
        .await;

        rekey(&database, WRONG, RIGHT, rules, 86_400_000).await;

        let entry = database.library_entry(RIGHT).await.unwrap().unwrap();
        assert_eq!(entry.status, expected);
        // The day the last episode was watched, not the one of the move.
        let day = texts(&mut plain, "SELECT date(8640000, 'unixepoch', 'localtime')").await;
        let finished = (expected == LibraryStatus::Completed).then(|| day[0].clone());
        assert_eq!(entry.finished_on, finished);
    }
}

const OTHER: AnilistId = AnilistId(3);

fn result(index: u32, title: &str) -> SourceShow {
    SourceShow {
        source_ref: SourceRef {
            provider: "p".into(),
            kind: SourceRefKind::Fallback {
                query: "q".into(),
                index,
                title: title.into(),
            },
        },
        title: title.into(),
        anilist_id: None,
        local_id: None,
        mal_id: None,
    }
}

async fn guess(database: &Database, show: &SourceShow, now: i64) -> GuessOutcome {
    let guess = Guess {
        confidence: 0.97,
        needs_check: false,
    };
    let kept = database.remember_guess(WRONG, show, guess, now).await;
    kept.unwrap()
}

async fn choose(database: &Database, from: AnilistId, to: AnilistId, now: i64) -> bool {
    let moved = database.move_show(from, to, "p", Word::User, RULES, now);
    moved.await.unwrap()
}

async fn planned(database: &Database, id: AnilistId) -> bool {
    database.library_entry(id).await.unwrap().is_some()
}

const PLANNED: &str = "INSERT INTO library_entries (anilist_id, status, created_at, updated_at)";

async fn plan(plain: &mut SqliteConnection, id: AnilistId, at: i64) {
    let sql = format!("{PLANNED} VALUES ({}, 'planning', {at}, {at})", id.0);
    sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
        .execute(plain)
        .await
        .unwrap();
}

#[tokio::test]
async fn what_was_recorded_before_a_guess_stays() {
    for (at, moves) in [(20, true), (5, false)] {
        let (_folder, database, mut plain) = filled("").await;
        assert!(!choose(&database, WRONG, RIGHT, 1).await, "no address");
        assert_eq!(
            guess(&database, &result(1, "A"), 10).await,
            GuessOutcome::Kept
        );
        plan(&mut plain, WRONG, at).await;
        // Opening the result again is no new guess.
        assert_eq!(
            guess(&database, &result(1, "A"), 30).await,
            GuessOutcome::Kept
        );

        assert!(choose(&database, WRONG, RIGHT, 40).await);

        assert_eq!(planned(&database, RIGHT).await, moves, "recorded at {at}");
        assert_eq!(planned(&database, WRONG).await, !moves, "recorded at {at}");
        let address = database.source_of(RIGHT, "p").await.unwrap().unwrap();
        assert!(address.manual && address.leads_to(&result(1, "A").source_ref));
        assert_eq!(database.source_of(WRONG, "p").await.unwrap(), None);
    }
}

#[tokio::test]
async fn a_download_from_before_a_guess_stays_with_its_show() {
    for (at, moves) in [(20, true), (5, false)] {
        let (_folder, database, mut plain) = filled("").await;
        guess(&database, &result(1, "A"), 10).await;
        let sql = format!(
            "INSERT INTO downloads (anilist_id, title, episode, episode_sort, mode, quality_pref,
                                    subtitles, state, temp_dir, order_index, created_at, updated_at)
             VALUES (1, 'T', '1', 1, 'sub', 'best', 'embed', 'queued', '/t', 1, {at}, {at})"
        );
        sqlx::raw_sql(sqlx::AssertSqlSafe(sql))
            .execute(&mut plain)
            .await
            .unwrap();

        assert!(choose(&database, WRONG, RIGHT, 40).await);

        let show = database.downloads().await.unwrap()[0].anilist_id;
        assert_eq!(show, if moves { RIGHT } else { WRONG }, "added at {at}");
    }
}

#[tokio::test]
async fn rows_of_a_confirmed_id_stay() {
    let another =
        "INSERT INTO source_refs (anilist_id, provider, kind, token, verified, updated_at)
                   VALUES (1, 'another', 'bridge', 't', 1, 1)";
    let confirmed = "UPDATE source_refs SET verified = 1, confidence = NULL";
    for sql in [another, confirmed] {
        let (_folder, database, mut plain) = filled("").await;
        guess(&database, &result(1, "A"), 10).await;
        plan(&mut plain, WRONG, 20).await;
        sqlx::raw_sql(sql).execute(&mut plain).await.unwrap();

        assert!(choose(&database, WRONG, RIGHT, 40).await);

        assert!(planned(&database, WRONG).await, "{sql}");
        assert!(!planned(&database, RIGHT).await, "{sql}");
    }
}

/// The guess was made for one result. Another result with the same guess is a new guess.
#[tokio::test]
async fn a_guess_for_another_result_has_its_own_date_and_list() {
    let (_folder, database, mut plain) = filled("").await;
    guess(&database, &result(1, "A"), 10).await;
    let first = result(1, "A").source_ref;
    let list = [EpisodeNumber("1".into())];
    let stored = database.put_source_episodes(WRONG, &first, None, &list, 11);
    stored.await.unwrap();
    plan(&mut plain, WRONG, 20).await;

    assert_eq!(
        guess(&database, &result(2, "B"), 30).await,
        GuessOutcome::Replaced
    );

    let list = database.source_episodes(WRONG, "p", None).await.unwrap();
    assert_eq!(list, None, "it was the list of the first result");
    assert!(choose(&database, WRONG, RIGHT, 40).await);
    assert!(planned(&database, WRONG).await);
}

#[tokio::test]
async fn what_the_new_show_had_does_not_follow_a_later_change_of_mind() {
    let address = "INSERT INTO source_refs
                     (anilist_id, provider, kind, query, result_index, verified, updated_at)
                   VALUES (2, 'p', 'fallback', 'own', 1, 1, 20)";
    let watched = "INSERT INTO watch_progress VALUES (2, '7', 7, 5, 10, 1, 20, 'sub', 20)";
    for sql in [address, watched, ""] {
        let (_folder, database, mut plain) = filled("").await;
        guess(&database, &result(1, "A"), 10).await;
        if sql.is_empty() {
            plan(&mut plain, RIGHT, 20).await;
        } else {
            sqlx::raw_sql(sql).execute(&mut plain).await.unwrap();
        }

        assert!(choose(&database, WRONG, RIGHT, 30).await);
        if sql == address {
            // Only now: the address alone is reason enough.
            plan(&mut plain, RIGHT, 25).await;
        }
        assert!(choose(&database, RIGHT, OTHER, 40).await);

        assert!(!planned(&database, OTHER).await, "{sql}");
        assert!(database.show_progress(OTHER).await.unwrap().is_empty());
    }
}

/// What came with the address goes along through every change of mind, also a sitting that had
/// begun before the user made the choice.
#[tokio::test]
async fn a_sitting_that_went_on_through_the_choice_is_part_of_it() {
    let (_folder, database, mut plain) = filled("").await;
    let chosen = StoredSource::chosen(RIGHT, &result(1, "A"), 30);
    database.choose_source(RIGHT, &chosen).await.unwrap();
    sqlx::raw_sql(
        "INSERT INTO history_events (anilist_id, episode, started_at, ended_at, backend)
         VALUES (2, '1', 10, 50, 'mpv')",
    )
    .execute(&mut plain)
    .await
    .unwrap();

    assert!(choose(&database, RIGHT, OTHER, 60).await);

    let rows = "SELECT anilist_id || '' FROM history_events";
    assert_eq!(texts(&mut plain, rows).await, ["3"]);
}

#[tokio::test]
async fn the_source_corrects_only_a_guess_that_still_leads_there() {
    let named = SourceShow {
        anilist_id: Some(RIGHT),
        ..result(1, "A")
    };
    let correct = async |database: &Database| {
        let word = Word::Source(&named);
        let moved = database.move_show(WRONG, RIGHT, "p", word, RULES, 40);
        moved.await.unwrap()
    };
    let (_folder, database, mut plain) = filled("").await;
    guess(&database, &result(1, "A"), 10).await;
    // It was planned before the guess, so only the address moves.
    plan(&mut plain, WRONG, 5).await;
    assert!(correct(&database).await);
    assert!(planned(&database, WRONG).await);
    let right = database.source_of(RIGHT, "p").await.unwrap().unwrap();
    assert!(right.verified && !right.manual);
    assert_eq!(database.source_of(WRONG, "p").await.unwrap(), None);
    assert!(
        !correct(&database).await,
        "there is nothing left to correct"
    );

    // Another result was opened under the same guess.
    guess(&database, &result(2, "B"), 50).await;
    assert!(!correct(&database).await);
    let wrong = database.source_of(WRONG, "p").await.unwrap().unwrap();
    assert!(wrong.is_guess());
    // The user's word stands.
    let chosen = StoredSource::chosen(WRONG, &result(1, "A"), 60);
    database.choose_source(WRONG, &chosen).await.unwrap();
    assert!(!correct(&database).await);
}
