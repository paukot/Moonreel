// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used)]

use moonreel_common::ids::{AnilistId, EpisodeNumber};
use moonreel_storage::{
    Database, LibraryPatch, LibraryRules, LibraryStatus, OutboxAction, PullState, SyncConflictKind,
    TrackerAccount, TrackerAccountStatus, TrackerKind, TrackerLink,
};
use tempfile::TempDir;

const TRACKER: TrackerKind = TrackerKind::Mal;
const SHOW: AnilistId = AnilistId(7);

async fn open() -> (TempDir, Database) {
    let folder = TempDir::new().unwrap();
    let database = Database::open(&folder.path().join("test.db"))
        .await
        .unwrap();
    let account = TrackerAccount {
        tracker: TRACKER,
        username: "tester".into(),
        user_id: "42".into(),
        client_id: None,
        status: TrackerAccountStatus::Connected,
        last_synced_at: None,
        created_at: 1,
        signed_in_until: None,
        score_format: None,
        avatar_url: None,
        title_language: None,
        unread: 0,
    };
    database.tracker_account_upsert(&account).await.unwrap();
    (folder, database)
}

#[tokio::test]
async fn a_later_change_takes_the_place_of_the_one_that_waits() {
    let (_folder, db) = open().await;
    let push = OutboxAction::Push;
    let first = db.outbox_put(TRACKER, SHOW, push, 10).await.unwrap();
    db.outbox_failed(TRACKER, SHOW, first, "tracker.network", Some(70))
        .await
        .unwrap();
    let second = db
        .outbox_put(TRACKER, SHOW, OutboxAction::Delete, 20)
        .await
        .unwrap();
    assert!(second > first);

    // What was on its way when the later one came settles nothing of it.
    db.outbox_done(TRACKER, SHOW, first).await.unwrap();
    db.outbox_failed(TRACKER, SHOW, first, "tracker.network", None)
        .await
        .unwrap();
    let row = db.outbox_row(TRACKER, SHOW).await.unwrap().unwrap();
    assert_eq!(
        (row.action, row.due_at, row.attempts, row.error),
        (OutboxAction::Delete, Some(20), 0, None)
    );

    db.outbox_done(TRACKER, SHOW, second).await.unwrap();
    assert_eq!(db.outbox_row(TRACKER, SHOW).await.unwrap(), None);
}

#[tokio::test]
async fn a_retry_takes_up_what_failed_and_leaves_what_is_held() {
    let (_folder, db) = open().await;
    for id in [1, 2, 3] {
        let id = AnilistId(id);
        db.outbox_put(TRACKER, id, OutboxAction::Push, 500)
            .await
            .unwrap();
    }
    for (id, due) in [(1, None), (2, Some(900))] {
        db.outbox_failed(TRACKER, AnilistId(id), 1, "tracker.rejected", due)
            .await
            .unwrap();
    }
    // What was given up comes last.
    let ids = |rows: Vec<moonreel_storage::OutboxRow>| -> Vec<_> {
        rows.into_iter()
            .map(|row| (row.anilist_id.0, row.due_at))
            .collect()
    };
    let rows = ids(db.outbox(TRACKER).await.unwrap());
    assert_eq!(rows, [(3, Some(500)), (2, Some(900)), (1, None)]);

    db.outbox_retry(TRACKER, 100).await.unwrap();

    let rows = ids(db.outbox(TRACKER).await.unwrap());
    assert_eq!(rows, [(1, Some(100)), (2, Some(100)), (3, Some(500))]);
}

#[tokio::test]
async fn an_account_that_goes_takes_what_was_kept_for_it_along() {
    let (_folder, db) = open().await;
    let state = PullState {
        pulled_through: Some(5),
        full_pull_at: Some(6),
    };
    db.set_pull_state(TRACKER, state).await.unwrap();
    assert_eq!(db.pull_state(TRACKER).await.unwrap(), state);
    db.outbox_put(TRACKER, SHOW, OutboxAction::Push, 10)
        .await
        .unwrap();

    db.tracker_account_delete(TRACKER).await.unwrap();

    assert!(db.outbox(TRACKER).await.unwrap().is_empty());
    assert_eq!(db.pull_state(TRACKER).await.unwrap(), PullState::default());
}

#[tokio::test]
async fn a_conflict_is_new_once() {
    let (_folder, db) = open().await;
    let kind = SyncConflictKind::RemoteDeleted;
    let found = async || {
        db.sync_conflict_upsert(TRACKER, SHOW, kind, "{}", None, 5)
            .await
            .unwrap()
    };
    assert!(found().await);
    assert!(!found().await);
    db.sync_conflict_settled(TRACKER, SHOW).await.unwrap();
    assert!(db.sync_conflicts_list().await.unwrap().is_empty());
    assert!(found().await);
}

#[tokio::test]
async fn lowered_progress_takes_the_marks_above_it_and_nothing_else() {
    let (_folder, db) = open().await;
    let rules = LibraryRules {
        auto_add: true,
        auto_complete: true,
    };
    let episodes = ["1", "2", "2.5", "3"].map(|number| EpisodeNumber(number.into()));
    db.set_watched(SHOW, &episodes, true, rules, 100)
        .await
        .unwrap();

    let count = async |id, progress| {
        let patch = LibraryPatch {
            progress: Some(progress),
            ..LibraryPatch::default()
        };
        db.change_library_entry(id, &patch, 200).await.unwrap()
    };
    assert!(!count(SHOW, 3).await);
    assert!(!count(AnilistId(8), 0).await);
    assert!(count(SHOW, 2).await);

    let entry = db.library_entry(SHOW).await.unwrap().unwrap();
    assert_eq!((entry.progress, entry.updated_at), (2, 200));
    let rows = db.show_progress(SHOW).await.unwrap();
    let mut marked: Vec<_> = rows
        .iter()
        .filter(|(_, row)| row.watched)
        .map(|(episode, _)| episode.0.as_str())
        .collect();
    marked.sort_unstable();
    assert_eq!((rows.len(), marked), (4, vec!["1", "2"]));
}

#[tokio::test]
async fn a_show_without_an_entry_there_is_named() {
    let (_folder, db) = open().await;
    for (id, at) in [(1, 10), (2, 20), (3, 30)] {
        let planning = LibraryStatus::Planning;
        db.set_library_status(AnilistId(id), planning, at)
            .await
            .unwrap();
    }
    for (id, local_removed) in [(1, false), (2, true)] {
        let link = TrackerLink {
            tracker: TRACKER,
            anilist_id: AnilistId(id),
            remote_media_id: id.to_string(),
            remote_entry_id: None,
            remote_status: "PLANNING".into(),
            remote_progress: 0,
            remote_score: None,
            remote_details: None,
            synced_local_updated_at: 5,
            local_removed,
        };
        db.tracker_link_upsert(&link).await.unwrap();
    }

    let missing = db.not_on_tracker(TRACKER).await.unwrap();
    assert_eq!(missing, [AnilistId(3), AnilistId(2)]);
    let other = db.not_on_tracker(TrackerKind::Anilist).await.unwrap();
    assert_eq!(other, []);
}
