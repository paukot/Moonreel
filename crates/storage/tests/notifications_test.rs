// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use moonreel_common::ids::AnilistId;
use moonreel_storage::{Database, Notice, TrackerAccount, TrackerAccountStatus, TrackerKind};
use sqlx::sqlite::SqliteConnectOptions;
use sqlx::{ConnectOptions, SqliteConnection};
use tempfile::TempDir;

const DAY: i64 = 24 * 60 * 60;

async fn open(folder: &TempDir) -> (Database, SqliteConnection) {
    let file = folder.path().join("test.db");
    let database = Database::open(&file).await.unwrap();
    let plain = SqliteConnectOptions::new().filename(file);
    (database, plain.connect().await.unwrap())
}

async fn said(database: &Database) -> Vec<(Notice, Option<u32>)> {
    let all = database.notifications().await.unwrap();
    all.into_iter()
        .map(|one| (one.notice, one.anilist_id.map(|id| id.0)))
        .collect()
}

#[tokio::test]
async fn an_episode_is_told_of_once_and_read_once() {
    let folder = TempDir::new().unwrap();
    let (database, _) = open(&folder).await;
    let aired = |episode| Notice::Aired { episode };
    let show = Some(AnilistId(7));

    assert!(database.notify(&aired(3), show, 10).await.unwrap());
    assert!(!database.notify(&aired(3), show, 20).await.unwrap());
    assert!(database.notify(&aired(4), show, 30).await.unwrap());
    assert_eq!(
        said(&database).await,
        [(aired(4), Some(7)), (aired(3), Some(7))]
    );

    let first = database.notifications().await.unwrap()[1].id;
    assert!(database.read_notifications(Some(first), 40).await.unwrap());
    assert_eq!(database.unread_notifications().await.unwrap(), 1);
    assert!(database.read_notifications(None, 50).await.unwrap());
    assert!(!database.read_notifications(None, 60).await.unwrap());
    assert_eq!(database.unread_notifications().await.unwrap(), 0);
    // One that was read is not told of again.
    assert!(!database.notify(&aired(3), show, 70).await.unwrap());
}

#[tokio::test]
async fn old_ones_go_and_flagged_shows_are_left_out() {
    let folder = TempDir::new().unwrap();
    let (database, mut plain) = open(&folder).await;
    let notice = Notice::Aired { episode: 1 };
    let later = 91 * DAY;
    database
        .notify(&notice, Some(AnilistId(1)), 1)
        .await
        .unwrap();
    database
        .notify(&notice, Some(AnilistId(2)), later)
        .await
        .unwrap();
    database
        .notify(&notice, Some(AnilistId(3)), later)
        .await
        .unwrap();
    sqlx::raw_sql("INSERT INTO shows (anilist_id, is_adult, fetched_at) VALUES (3, 1, 1)")
        .execute(&mut plain)
        .await
        .unwrap();

    assert_eq!(said(&database).await, [(notice, Some(2))]);
    assert_eq!(database.unread_notifications().await.unwrap(), 1);
}

async fn put_files(plain: &mut SqliteConnection, show: Option<u32>, at: i64, count: u32) {
    for number in 0..count {
        sqlx::query(
            "INSERT INTO local_files (group_id, anilist_id, path, size_bytes, mtime_unix, added_at)
             VALUES (1, ?1, ?2, 1, 1, ?3)",
        )
        .bind(show)
        .bind(format!("/{show:?}/{at}/{number}.mkv"))
        .bind(at)
        .execute(&mut *plain)
        .await
        .unwrap();
    }
}

#[tokio::test]
async fn new_files_are_told_of_by_show_until_there_are_many() {
    let folder = TempDir::new().unwrap();
    let (database, mut plain) = open(&folder).await;
    sqlx::raw_sql(
        "INSERT INTO library_roots (id, path, label, enabled) VALUES (1, '/', 'All', 1);
         INSERT INTO local_groups
           (id, root_id, rel_path, parsed_title, inferred_kind, updated_at)
         VALUES (1, 1, 'a', 'a', 'series', 1);",
    )
    .execute(&mut plain)
    .await
    .unwrap();
    let new = |count| Notice::NewFiles { count };

    // The first scan finds all there is.
    put_files(&mut plain, Some(1), 100, 3).await;
    assert!(!database.notify_new_files(100, 101).await.unwrap());

    put_files(&mut plain, Some(1), 200, 2).await;
    put_files(&mut plain, None, 200, 1).await;
    assert!(database.notify_new_files(200, 201).await.unwrap());
    assert_eq!(said(&database).await, [(new(2), Some(1)), (new(1), None)]);

    for show in 1..=6 {
        put_files(&mut plain, Some(show), 300, 2).await;
    }
    assert!(database.notify_new_files(300, 301).await.unwrap());
    assert_eq!(said(&database).await[0], (new(12), None));
}

#[tokio::test]
async fn trackers_are_told_of_while_something_is_wrong() {
    let folder = TempDir::new().unwrap();
    let (database, mut plain) = open(&folder).await;
    sqlx::raw_sql(
        "INSERT INTO tracker_accounts (tracker, username, user_id, status, created_at)
         VALUES ('mal', 'm', '1', 'needs_auth', 1);
         INSERT INTO sync_conflicts (tracker, anilist_id, kind, local_json, created_at)
         VALUES ('mal', 7, 'diverged', '{}', 1);",
    )
    .execute(&mut plain)
    .await
    .unwrap();
    let tracker = TrackerKind::Mal;

    assert!(database.notify_of_trackers(10).await.unwrap());
    assert!(!database.notify_of_trackers(20).await.unwrap());
    assert_eq!(
        said(&database).await,
        [
            (Notice::SyncConflict { tracker }, Some(7)),
            (Notice::SignInEnded { tracker }, None),
        ]
    );

    let connected = TrackerAccountStatus::Connected;
    database
        .tracker_account_set_status(tracker, connected)
        .await
        .unwrap();
    let conflict = database.sync_conflicts_list().await.unwrap()[0].id;
    database.sync_conflict_delete(conflict).await.unwrap();
    assert!(database.notify_of_trackers(30).await.unwrap());
    assert_eq!(said(&database).await, []);
}

#[tokio::test]
async fn only_the_version_that_is_offered_is_told_of() {
    let folder = TempDir::new().unwrap();
    let (database, _) = open(&folder).await;
    let version = |version: &str| Notice::AppUpdate {
        version: version.into(),
    };
    database.notify(&version("1.1.0"), None, 1).await.unwrap();
    database.notify(&version("1.2.0"), None, 2).await.unwrap();

    assert!(database.forget_updates_but(Some("1.2.0")).await.unwrap());
    assert_eq!(said(&database).await, [(version("1.2.0"), None)]);
    assert!(database.forget_updates_but(None).await.unwrap());
    assert_eq!(said(&database).await, []);
}

#[tokio::test]
async fn a_sign_in_that_runs_out_is_told_of_two_weeks_before() {
    let folder = TempDir::new().unwrap();
    let (database, _) = open(&folder).await;
    let tracker = TrackerKind::Anilist;
    let mut account = TrackerAccount {
        tracker,
        username: "m".into(),
        user_id: "1".into(),
        client_id: None,
        status: TrackerAccountStatus::Connected,
        last_synced_at: Some(5),
        created_at: 1,
        signed_in_until: Some(365 * DAY),
        score_format: None,
        avatar_url: None,
        title_language: None,
        unread: 0,
    };
    database.tracker_account_upsert(&account).await.unwrap();

    assert!(!database.notify_of_trackers(351 * DAY).await.unwrap());
    assert!(database.notify_of_trackers(351 * DAY + 1).await.unwrap());
    assert!(!database.notify_of_trackers(352 * DAY).await.unwrap());
    let at = 365 * DAY;
    let ends = Notice::SignInEnds { tracker, at };
    assert_eq!(said(&database).await, [(ends, None)]);

    // Signed in again, which keeps when it was synced.
    account.signed_in_until = Some(700 * DAY);
    account.last_synced_at = None;
    database.tracker_account_upsert(&account).await.unwrap();
    assert!(database.notify_of_trackers(352 * DAY).await.unwrap());
    assert_eq!(said(&database).await, []);
    let stored = database.tracker_account_get(tracker).await.unwrap();
    assert_eq!(stored.unwrap().last_synced_at, Some(5));
}
