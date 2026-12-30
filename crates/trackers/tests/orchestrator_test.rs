// SPDX-License-Identifier: GPL-3.0-or-later

#![allow(clippy::unwrap_used, clippy::expect_used)]

//! A full sync, the push after watching, a removal and a conflict, against a tracker held in
//! memory. The tests named `t1` to `t10` each hold one way a sync used to lose something.

mod common;

use moonreel_common::ids::{AnilistId, MalId};
use moonreel_storage::{
    LibraryPatch, LibraryStatus, OutboxAction, PullState, SyncConflictKind, TrackerAccount,
    TrackerAccountStatus, TrackerKind,
};
use moonreel_trackers::orchestrator::{Pull, Settled, Step, mark_removed_here};
use moonreel_trackers::{
    Change, Client, ConflictChoice, EntryPatch, LoginDetails, LoginStart, RemoteEntry, RemoteList,
    Tracker, TrackerError,
};

use common::{
    Desk, FakeLookup, FakeTracker, NOW, change, database, keep, know_show, link, link_of, push,
    remote, removed, sync_all,
};

const ANILIST: TrackerKind = TrackerKind::Anilist;
const MAL: TrackerKind = TrackerKind::Mal;

#[tokio::test]
async fn apply_remote_preserves_paused_status_when_progress_is_positive() {
    let (_folder, db) = database(&[ANILIST]).await;
    let client = FakeTracker::new(
        ANILIST,
        vec![remote(ANILIST, 9001, LibraryStatus::Paused, 4, Some(80))],
    );

    let report = sync_all(&db, &client, true).await;
    assert_eq!(report.pulled, 1);

    let entry = db.library_entry(AnilistId(9001)).await.unwrap().unwrap();
    assert_eq!(entry.status, LibraryStatus::Paused);
    assert_eq!(entry.progress, 4);
    assert_eq!(entry.score, Some(80));
}

#[tokio::test]
async fn mal_sync_never_pushes_anilist_id_when_mal_id_is_unknown() {
    let (_folder, db) = database(&[MAL]).await;
    keep(&db, 154_587, LibraryStatus::Watching, 1, 200).await;
    let client = FakeTracker::new(MAL, vec![]);

    let report = sync_all(&db, &client, true).await;

    assert_eq!(report.pushed, 0);
    assert!(client.upserts().is_empty());
}

#[tokio::test]
async fn sync_marks_account_needs_auth_when_upsert_returns_auth_expired() {
    let (_folder, db) = database(&[ANILIST]).await;
    keep(&db, 77, LibraryStatus::Watching, 0, 200).await;
    let mut client = FakeTracker::new(ANILIST, vec![]);
    client.upsert_error = Some(|| TrackerError::AuthExpired("401".into()));

    let lookup = FakeLookup::default();
    let desk = Desk::new(&db, &client, &lookup);
    let err = desk.sync(Pull::Whole).await.unwrap_err();
    assert!(matches!(err, TrackerError::AuthExpired(_)));

    let stored = db.tracker_account_get(ANILIST).await.unwrap().unwrap();
    assert_eq!(stored.status, TrackerAccountStatus::NeedsAuth);
}

#[tokio::test]
async fn t1_myanimelist_entries_are_matched_by_the_database_then_by_anilist() {
    let (_folder, db) = database(&[MAL]).await;
    know_show(&db, 10, 110).await;
    let client = FakeTracker::new(
        MAL,
        vec![
            remote(MAL, 110, LibraryStatus::Watching, 3, None),
            remote(MAL, 120, LibraryStatus::Completed, 12, Some(90)),
            remote(MAL, 130, LibraryStatus::Planning, 0, None),
        ],
    );
    let lookup = FakeLookup::knowing(&[(120, 20)]);

    let report = Desk::new(&db, &client, &lookup)
        .sync(Pull::Whole)
        .await
        .unwrap();

    assert_eq!((report.pulled, report.unmatched), (2, 1));
    assert_eq!(lookup.asked(), [[MalId(120), MalId(130)]]);
    let first = db.library_entry(AnilistId(10)).await.unwrap().unwrap();
    assert_eq!((first.status, first.progress), (LibraryStatus::Watching, 3));
    let second = db.library_entry(AnilistId(20)).await.unwrap().unwrap();
    assert_eq!(
        (second.status, second.progress, second.score),
        (LibraryStatus::Completed, 12, Some(90))
    );
    assert_eq!(link_of(&db, MAL, 20).await.unwrap().remote_media_id, "120");
    assert!(client.upserts().is_empty());
}

#[tokio::test]
async fn t1_a_linked_myanimelist_entry_is_matched_without_asking() {
    let (_folder, db) = database(&[MAL]).await;
    let entry = remote(MAL, 110, LibraryStatus::Watching, 3, None);
    keep(&db, 10, LibraryStatus::Watching, 3, 200).await;
    link(&db, MAL, 10, &entry, 200).await;
    let client = FakeTracker::new(MAL, vec![entry]);
    let lookup = FakeLookup::default();

    let report = Desk::new(&db, &client, &lookup)
        .sync(Pull::Whole)
        .await
        .unwrap();

    assert_eq!((report.conflicts, report.unmatched), (0, 0));
    assert!(lookup.asked().is_empty());
    assert!(client.upserts().is_empty());
}

#[tokio::test]
async fn t1_a_lookup_that_fails_leaves_the_entries_alone() {
    let (_folder, db) = database(&[MAL]).await;
    let client = FakeTracker::new(
        MAL,
        vec![remote(MAL, 120, LibraryStatus::Completed, 12, None)],
    );
    let lookup = FakeLookup {
        fails: true,
        ..FakeLookup::default()
    };

    let report = Desk::new(&db, &client, &lookup)
        .sync(Pull::Whole)
        .await
        .unwrap();

    assert_eq!((report.pulled, report.unmatched), (0, 1));
    assert!(client.upserts().is_empty());
    assert!(db.tracker_links_list(MAL).await.unwrap().is_empty());
    // They are read again with the next sync.
    assert_eq!(db.pull_state(MAL).await.unwrap(), PullState::default());
}

#[tokio::test]
async fn t2_a_push_keeps_the_rewatches_and_the_rewatching_of_the_tracker() {
    let (_folder, db) = database(&[ANILIST]).await;
    let mut entry = remote(ANILIST, 5, LibraryStatus::Watching, 3, None);
    entry.details.rewatches = Some(2);
    keep(&db, 5, LibraryStatus::Watching, 4, 200).await;
    // As a sync left it that did not know of rewatching.
    link(&db, ANILIST, 5, &entry, 100).await;
    let mut before = link_of(&db, ANILIST, 5).await.unwrap();
    before.remote_details = None;
    db.tracker_link_upsert(&before).await.unwrap();
    entry.status = LibraryStatus::Rewatching;
    let client = FakeTracker::new(ANILIST, vec![entry]);

    let report = sync_all(&db, &client, true).await;

    assert_eq!(report.merged, 1);
    let (_, patch) = &client.upserts()[0];
    assert_eq!(patch.progress, 4);
    assert_eq!(patch.details.rewatches, None);
    assert_eq!(patch.status, LibraryStatus::Rewatching);
    let here = db.library_entry(AnilistId(5)).await.unwrap().unwrap();
    assert_eq!((here.status, here.rewatches), (patch.status, 2));
}

#[tokio::test]
async fn t2_a_higher_count_of_rewatches_goes_either_way() {
    let (_folder, db) = database(&[ANILIST]).await;
    // Rewatched three times here and once there, and further on here.
    let mut lower = remote(ANILIST, 5, LibraryStatus::Watching, 3, None);
    lower.details.rewatches = Some(1);
    keep(&db, 5, LibraryStatus::Watching, 4, 200).await;
    let more = LibraryPatch {
        rewatches: Some(3),
        ..LibraryPatch::default()
    };
    change(&db, 5, more, 200).await;
    link(&db, ANILIST, 5, &lower, 100).await;
    // Rewatched four times there and never here, and only there.
    let mut higher = remote(ANILIST, 6, LibraryStatus::Completed, 12, None);
    higher.details.rewatches = Some(4);
    let client = FakeTracker::new(ANILIST, vec![lower, higher]);

    sync_all(&db, &client, true).await;

    let upserts = client.upserts();
    assert_eq!(upserts.len(), 1);
    assert_eq!(upserts[0].1.details.rewatches, Some(3));
    let pulled = db.library_entry(AnilistId(6)).await.unwrap().unwrap();
    assert_eq!(pulled.rewatches, 4);
}

#[tokio::test]
async fn t2_a_count_myanimelist_did_not_tell_is_left_alone() {
    let (_folder, db) = database(&[MAL]).await;
    know_show(&db, 10, 110).await;
    let entry = remote(MAL, 110, LibraryStatus::Watching, 3, None);
    keep(&db, 10, LibraryStatus::Watching, 4, 200).await;
    let more = LibraryPatch {
        rewatches: Some(1),
        ..LibraryPatch::default()
    };
    change(&db, 10, more, 200).await;
    link(&db, MAL, 10, &entry, 100).await;
    let client = FakeTracker::new(MAL, vec![entry]);

    sync_all(&db, &client, true).await;

    let (media_id, patch) = &client.upserts()[0];
    assert_eq!(media_id, "110");
    assert_eq!(patch.details.rewatches, None);
}

#[tokio::test]
async fn t3_a_score_that_is_not_synced_is_left_out_of_every_push() {
    let (_folder, db) = database(&[ANILIST]).await;
    // Pushed by the sync: further on here, scored only there.
    let scored = remote(ANILIST, 5, LibraryStatus::Watching, 3, Some(90));
    keep(&db, 5, LibraryStatus::Watching, 4, 200).await;
    link(&db, ANILIST, 5, &scored, 100).await;
    // Merged by the sync: never linked, further on here.
    let unlinked = remote(ANILIST, 6, LibraryStatus::Watching, 1, Some(70));
    keep(&db, 6, LibraryStatus::Watching, 2, 200).await;
    // Pushed after watching.
    let watched = remote(ANILIST, 7, LibraryStatus::Watching, 1, Some(60));
    keep(&db, 7, LibraryStatus::Watching, 2, 200).await;
    link(&db, ANILIST, 7, &watched, 100).await;
    let client = FakeTracker::new(ANILIST, vec![scored, unlinked, watched]);

    let lookup = FakeLookup::default();
    let desk = Desk {
        sync_scores: false,
        ..Desk::new(&db, &client, &lookup)
    };
    desk.push(7).await.unwrap();
    sync_all(&db, &client, false).await;

    let upserts = client.upserts();
    assert_eq!(upserts.len(), 3);
    for (media_id, patch) in &upserts {
        assert_eq!(patch.score, Change::Keep, "show {media_id}");
    }
    let scores: Vec<_> = client
        .remote
        .lock()
        .unwrap()
        .iter()
        .map(|e| e.score)
        .collect();
    assert_eq!(scores, [Some(90), Some(70), Some(60)]);
}

#[tokio::test]
async fn t3_keeping_the_entry_here_leaves_a_score_that_is_not_synced() {
    let (_folder, db) = database(&[ANILIST]).await;
    // The same progress and another status: a conflict.
    let entry = remote(ANILIST, 5, LibraryStatus::Paused, 3, Some(90));
    keep(&db, 5, LibraryStatus::Dropped, 3, 200).await;
    let client = FakeTracker::new(ANILIST, vec![entry]);
    let report = sync_all(&db, &client, false).await;
    assert_eq!(report.conflicts, 1);

    let lookup = FakeLookup::default();
    let desk = Desk {
        sync_scores: false,
        ..Desk::new(&db, &client, &lookup)
    };
    desk.resolve(ConflictChoice::Local).await.unwrap();

    let (_, patch) = &client.upserts()[0];
    assert_eq!(
        (patch.status, patch.score),
        (LibraryStatus::Dropped, Change::Keep)
    );
}

#[tokio::test]
async fn t4_a_removed_show_stays_away_and_its_entry_stays_on_the_tracker() {
    let (_folder, db) = database(&[ANILIST]).await;
    let entry = remote(ANILIST, 7, LibraryStatus::Watching, 3, Some(80));
    keep(&db, 7, LibraryStatus::Watching, 3, 200).await;
    link(&db, ANILIST, 7, &entry, 200).await;
    let client = FakeTracker::new(ANILIST, vec![entry]);

    db.remove_from_library(AnilistId(7), false).await.unwrap();
    removed(&db, 7).await;
    let report = sync_all(&db, &client, true).await;

    assert_eq!((report.pulled, report.conflicts), (0, 0));
    assert_eq!(db.library_entry(AnilistId(7)).await.unwrap(), None);
    assert!(client.deletes().is_empty());
    assert!(client.upserts().is_empty());
    assert_eq!(client.remote.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn t4_a_removed_show_that_was_never_synced_stays_away_too() {
    let (_folder, db) = database(&[ANILIST, MAL]).await;
    know_show(&db, 7, 107).await;
    keep(&db, 7, LibraryStatus::Watching, 3, 200).await;
    let anilist = FakeTracker::new(
        ANILIST,
        vec![remote(ANILIST, 7, LibraryStatus::Watching, 3, None)],
    );
    let mal = FakeTracker::new(
        MAL,
        vec![remote(MAL, 107, LibraryStatus::Watching, 3, None)],
    );

    db.remove_from_library(AnilistId(7), false).await.unwrap();
    for (client, kind) in [(&anilist, ANILIST), (&mal, MAL)] {
        removed(&db, 7).await;
        let report = sync_all(&db, client, true).await;
        assert_eq!((report.pulled, report.unmatched), (0, 0), "{kind:?}");
    }

    assert_eq!(db.library_entry(AnilistId(7)).await.unwrap(), None);
}

#[tokio::test]
async fn t4_removing_also_on_the_tracker_deletes_the_entry_and_the_link() {
    let (_folder, db) = database(&[ANILIST]).await;
    let linked = remote(ANILIST, 7, LibraryStatus::Watching, 3, None);
    link(&db, ANILIST, 7, &linked, 200).await;
    // Never synced, so the ID of its entry has to be read first.
    let unlinked = remote(ANILIST, 8, LibraryStatus::Planning, 0, None);
    let client = FakeTracker::new(ANILIST, vec![linked, unlinked]);

    for id in [7, 8, 9] {
        removed(&db, id).await;
        let lookup = FakeLookup::default();
        Desk::new(&db, &client, &lookup).delete(id).await.unwrap();
    }

    assert_eq!(
        client.deletes(),
        [
            ("7".to_string(), Some("e7".to_string())),
            ("8".to_string(), Some("e8".to_string())),
        ]
    );
    assert!(db.tracker_links_list(ANILIST).await.unwrap().is_empty());
}

#[tokio::test]
async fn t4_a_deletion_that_fails_still_keeps_the_show_away() {
    let (_folder, db) = database(&[ANILIST]).await;
    let entry = remote(ANILIST, 7, LibraryStatus::Watching, 3, None);
    link(&db, ANILIST, 7, &entry, 200).await;
    let mut client = FakeTracker::new(ANILIST, vec![entry]);
    client.delete_error = Some(|| TrackerError::Network("away".into()));

    removed(&db, 7).await;
    let failed = Desk::new(&db, &client, &FakeLookup::default())
        .delete(7)
        .await;
    let report = sync_all(&db, &client, true).await;

    assert!(matches!(failed, Err(TrackerError::Network(_))));
    assert_eq!(report.pulled, 0);
    assert_eq!(db.library_entry(AnilistId(7)).await.unwrap(), None);
}

#[tokio::test]
async fn t4_adding_the_show_again_ends_the_removal() {
    let (_folder, db) = database(&[ANILIST]).await;
    let entry = remote(ANILIST, 7, LibraryStatus::Watching, 3, None);
    link(&db, ANILIST, 7, &entry, 200).await;
    let client = FakeTracker::new(ANILIST, vec![entry]);
    removed(&db, 7).await;
    assert!(link_of(&db, ANILIST, 7).await.unwrap().local_removed);

    keep(&db, 7, LibraryStatus::Watching, 5, 300).await;
    let report = sync_all(&db, &client, true).await;

    assert_eq!(report.pushed, 1);
    assert_eq!(client.upserts()[0].1.progress, 5);
    assert!(!link_of(&db, ANILIST, 7).await.unwrap().local_removed);
}

#[tokio::test]
async fn t5_keeping_the_trackers_removal_removes_the_show_here() {
    let (_folder, db) = database(&[ANILIST, MAL]).await;
    know_show(&db, 7, 107).await;
    keep(&db, 7, LibraryStatus::Watching, 3, 200).await;
    let gone = remote(ANILIST, 7, LibraryStatus::Watching, 3, None);
    link(&db, ANILIST, 7, &gone, 200).await;
    let on_mal = remote(MAL, 107, LibraryStatus::Watching, 3, None);
    link(&db, MAL, 7, &on_mal, 200).await;
    let anilist = FakeTracker::new(ANILIST, vec![]);
    let mal = FakeTracker::new(MAL, vec![on_mal]);
    let report = sync_all(&db, &anilist, true).await;
    assert_eq!(report.conflicts, 1);
    let conflict = db.sync_conflicts_list().await.unwrap().remove(0);
    assert_eq!(conflict.kind, SyncConflictKind::RemoteDeleted);

    let lookup = FakeLookup::default();
    let desk = Desk::new(&db, &anilist, &lookup);
    let changed = desk.resolve(ConflictChoice::Remote).await.unwrap();

    assert_eq!(changed, Some(AnilistId(7)));
    assert_eq!(db.library_entry(AnilistId(7)).await.unwrap(), None);
    assert!(db.sync_conflicts_list().await.unwrap().is_empty());
    assert_eq!(link_of(&db, ANILIST, 7).await, None);
    // Neither tracker brings it back, and the entry on the other one is left alone.
    for (client, kind) in [(&anilist, ANILIST), (&mal, MAL)] {
        let report = sync_all(&db, client, true).await;
        assert_eq!((report.pulled, report.conflicts), (0, 0), "{kind:?}");
        assert!(client.upserts().is_empty());
        assert!(client.deletes().is_empty());
    }
    assert_eq!(db.library_entry(AnilistId(7)).await.unwrap(), None);
}

#[tokio::test]
async fn t10_a_push_without_anything_new_sends_no_request() {
    let (_folder, db) = database(&[ANILIST]).await;
    let entry = remote(ANILIST, 5, LibraryStatus::Watching, 3, None);
    keep(&db, 5, LibraryStatus::Watching, 3, 200).await;
    link(&db, ANILIST, 5, &entry, 200).await;
    let client = FakeTracker::new(ANILIST, vec![entry]);

    push(&db, &client, 5).await;

    assert_eq!(client.reads(), 0);
    assert!(client.upserts().is_empty());
}

#[tokio::test]
async fn t10_new_progress_is_pushed_after_the_entry_was_read() {
    let (_folder, db) = database(&[ANILIST]).await;
    let entry = remote(ANILIST, 5, LibraryStatus::Watching, 3, Some(80));
    keep(&db, 5, LibraryStatus::Watching, 3, 200).await;
    let scored = LibraryPatch {
        score: Some(Some(80)),
        ..LibraryPatch::default()
    };
    change(&db, 5, scored, 200).await;
    link(&db, ANILIST, 5, &entry, 200).await;
    let client = FakeTracker::new(ANILIST, vec![entry]);
    keep(&db, 5, LibraryStatus::Watching, 4, 300).await;

    push(&db, &client, 5).await;

    assert_eq!(client.reads(), 1);
    let upserts = client.upserts();
    assert_eq!(upserts.len(), 1);
    assert_eq!(upserts[0].1.progress, 4);
    let synced = link_of(&db, ANILIST, 5).await.unwrap();
    assert_eq!(
        (synced.remote_progress, synced.synced_local_updated_at),
        (4, 300)
    );
    // The same call again has nothing to say.
    push(&db, &client, 5).await;
    assert_eq!(client.reads(), 1);
}

#[tokio::test]
async fn t10_progress_on_the_tracker_that_went_further_comes_here() {
    let (_folder, db) = database(&[ANILIST]).await;
    let synced = remote(ANILIST, 5, LibraryStatus::Watching, 3, None);
    keep(&db, 5, LibraryStatus::Watching, 3, 200).await;
    link(&db, ANILIST, 5, &synced, 200).await;
    // Watched further elsewhere since, and one episode more here.
    let ahead = remote(ANILIST, 5, LibraryStatus::Watching, 8, None);
    let client = FakeTracker::new(ANILIST, vec![ahead]);
    keep(&db, 5, LibraryStatus::Watching, 4, 300).await;

    push(&db, &client, 5).await;

    assert_eq!(client.reads(), 1);
    assert!(client.upserts().is_empty());
    assert_eq!(client.remote.lock().unwrap()[0].progress, 8);
    let entry = db.library_entry(AnilistId(5)).await.unwrap().unwrap();
    assert_eq!(entry.progress, 8);
}

#[tokio::test]
async fn t10_a_score_given_on_the_tracker_survives_the_push_and_comes_here() {
    let (_folder, db) = database(&[ANILIST]).await;
    let synced = remote(ANILIST, 5, LibraryStatus::Watching, 3, None);
    keep(&db, 5, LibraryStatus::Watching, 3, 200).await;
    link(&db, ANILIST, 5, &synced, 200).await;
    let scored = remote(ANILIST, 5, LibraryStatus::Watching, 3, Some(90));
    let client = FakeTracker::new(ANILIST, vec![scored]);
    keep(&db, 5, LibraryStatus::Watching, 4, 300).await;

    push(&db, &client, 5).await;

    let (_, patch) = &client.upserts()[0];
    assert_eq!(patch.progress, 4);
    assert_eq!(client.remote.lock().unwrap()[0].score, Some(90));
    let entry = db.library_entry(AnilistId(5)).await.unwrap().unwrap();
    assert_eq!((entry.progress, entry.score), (4, Some(90)));
}

#[tokio::test]
async fn t10_an_entry_that_is_the_same_on_both_sides_is_only_linked() {
    let (_folder, db) = database(&[ANILIST]).await;
    keep(&db, 5, LibraryStatus::Watching, 3, 200).await;
    let client = FakeTracker::new(
        ANILIST,
        vec![remote(ANILIST, 5, LibraryStatus::Watching, 3, None)],
    );

    push(&db, &client, 5).await;
    push(&db, &client, 5).await;

    assert_eq!(client.reads(), 1);
    assert!(client.upserts().is_empty());
    assert_eq!(link_of(&db, ANILIST, 5).await.unwrap().remote_progress, 3);
}

#[tokio::test]
async fn progress_that_fell_on_the_tracker_falls_here_and_leaves_the_positions() {
    let (_folder, db) = database(&[ANILIST]).await;
    let synced = remote(ANILIST, 5, LibraryStatus::Watching, 4, None);
    keep(&db, 5, LibraryStatus::Watching, 4, 200).await;
    link(&db, ANILIST, 5, &synced, 200).await;
    let fallen = remote(ANILIST, 5, LibraryStatus::Watching, 2, None);
    let client = FakeTracker::new(ANILIST, vec![fallen]);
    let lookup = FakeLookup::default();
    let desk = Desk::new(&db, &client, &lookup);

    let report = desk.sync(Pull::Whole).await.unwrap();

    assert_eq!((report.pulled, report.pushed), (1, 0));
    let entry = db.library_entry(AnilistId(5)).await.unwrap().unwrap();
    assert_eq!((entry.status, entry.progress), (LibraryStatus::Watching, 2));
    let marks = db.show_progress(AnilistId(5)).await.unwrap();
    let watched = marks.iter().filter(|(_, row)| row.watched).count();
    assert_eq!((marks.len(), watched), (4, 2));
    assert_eq!(desk.lowered(), [5]);
    // And there it stays.
    let report = desk.sync(Pull::Whole).await.unwrap();
    assert_eq!((report.pulled, report.pushed), (0, 0));
    assert_eq!(desk.lowered(), [5]);
}

#[tokio::test]
async fn the_changes_are_enough_until_the_whole_list_is_a_day_old() {
    let (_folder, db) = database(&[ANILIST]).await;
    let client = FakeTracker::new(
        ANILIST,
        vec![remote(ANILIST, 5, LibraryStatus::Watching, 1, None)],
    );
    let lookup = FakeLookup::default();
    let mut desk = Desk::new(&db, &client, &lookup);

    // The first one knows nothing yet, whatever it is asked for.
    desk.sync(Pull::Changes).await.unwrap();
    let state = PullState {
        pulled_through: Some(500),
        full_pull_at: Some(NOW),
    };
    assert_eq!(db.pull_state(ANILIST).await.unwrap(), state);
    // A show that is not among the changes is not taken for deleted.
    let mut newer = remote(ANILIST, 6, LibraryStatus::Planning, 0, None);
    newer.updated_at = Some(700);
    *client.remote.lock().unwrap() = vec![newer];
    desk.now = NOW + 60;
    let report = desk.sync(Pull::Changes).await.unwrap();
    assert_eq!((report.pulled, report.conflicts), (1, 0));
    let state = PullState {
        pulled_through: Some(700),
        full_pull_at: Some(NOW),
    };
    assert_eq!(db.pull_state(ANILIST).await.unwrap(), state);
    // A day later it is.
    desk.now = NOW + 24 * 60 * 60;
    let report = desk.sync(Pull::Changes).await.unwrap();
    assert_eq!((report.pulled, report.conflicts), (0, 1));
    // And the user who asks gets it all.
    desk.sync(Pull::Whole).await.unwrap();

    assert_eq!(client.pulls(), [None, Some(500), None, None]);
}

#[tokio::test]
async fn a_change_here_goes_out_with_a_sync_of_the_changes() {
    let (_folder, db) = database(&[ANILIST]).await;
    let client = FakeTracker::new(ANILIST, vec![]);
    let lookup = FakeLookup::default();
    let desk = Desk::new(&db, &client, &lookup);
    desk.sync(Pull::Whole).await.unwrap();
    keep(&db, 5, LibraryStatus::Watching, 2, NOW + 1).await;

    let report = desk.sync(Pull::Changes).await.unwrap();

    assert_eq!(report.pushed, 1);
    assert_eq!(client.upserts()[0].1.progress, 2);
}

#[tokio::test]
async fn a_show_that_fails_waits_for_another_try_and_the_others_go_on() {
    let (_folder, db) = database(&[ANILIST]).await;
    keep(&db, 5, LibraryStatus::Watching, 2, 200).await;
    let mut client = FakeTracker::new(
        ANILIST,
        vec![remote(ANILIST, 6, LibraryStatus::Planning, 0, None)],
    );
    client.upsert_error = Some(|| TrackerError::Rejected("no".into()));

    let report = sync_all(&db, &client, true).await;

    assert_eq!((report.pushed, report.pulled), (0, 1));
    let rows = db.outbox(ANILIST).await.unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].error.as_deref(), Some("tracker.rejected"));
    assert_eq!((rows[0].attempts, rows[0].due_at), (1, Some(NOW + 60)));
    // The next sync that gets it through settles it.
    client.upsert_error = None;
    let report = sync_all(&db, &client, true).await;
    assert_eq!(report.pushed, 1);
    assert!(db.outbox(ANILIST).await.unwrap().is_empty());
}

#[tokio::test]
async fn three_failures_in_a_row_end_a_sync() {
    let (_folder, db) = database(&[ANILIST]).await;
    for id in 1..=5 {
        keep(&db, id, LibraryStatus::Watching, 2, 200).await;
    }
    let mut client = FakeTracker::new(ANILIST, vec![]);
    client.upsert_error = Some(|| TrackerError::Network("away".into()));
    let lookup = FakeLookup::default();

    let result = Desk::new(&db, &client, &lookup).sync(Pull::Whole).await;

    assert!(matches!(result, Err(TrackerError::Network(_))));
    assert_eq!(db.outbox(ANILIST).await.unwrap().len(), 3);
    let account = db.tracker_account_get(ANILIST).await.unwrap().unwrap();
    assert_eq!(account.last_synced_at, Some(100));
}

#[tokio::test]
async fn a_conflict_is_told_once_and_goes_when_both_sides_agree() {
    let (_folder, db) = database(&[ANILIST]).await;
    keep(&db, 5, LibraryStatus::Dropped, 3, 200).await;
    let entry = remote(ANILIST, 5, LibraryStatus::Paused, 3, None);
    let client = FakeTracker::new(ANILIST, vec![entry]);
    let lookup = FakeLookup::default();
    let desk = Desk::new(&db, &client, &lookup);

    for _ in 0..2 {
        assert_eq!(desk.sync(Pull::Whole).await.unwrap().conflicts, 1);
    }
    let told = desk.told.lock().unwrap().clone();
    let conflicts = told.iter().filter(|step| matches!(step, Step::Conflict(_)));
    assert_eq!(conflicts.count(), 1);
    // Nothing of it is pushed over the user's head.
    assert_eq!(push(&db, &client, 5).await, Settled::Nothing);

    client.remote.lock().unwrap()[0].status = LibraryStatus::Dropped;
    desk.sync(Pull::Whole).await.unwrap();
    assert!(db.sync_conflicts_list().await.unwrap().is_empty());
}

#[tokio::test]
async fn a_show_whose_deletion_waits_is_left_alone() {
    let (_folder, db) = database(&[ANILIST]).await;
    let entry = remote(ANILIST, 7, LibraryStatus::Watching, 3, None);
    let client = FakeTracker::new(ANILIST, vec![entry]);
    db.outbox_put(ANILIST, AnilistId(7), OutboxAction::Delete, NOW + 10)
        .await
        .unwrap();

    let report = sync_all(&db, &client, true).await;

    assert_eq!(report.pulled, 0);
    assert_eq!(db.outbox(ANILIST).await.unwrap().len(), 1);
}

/// Does what the user would while the first show is sent.
struct Meanwhile<'a> {
    tracker: &'a FakeTracker,
    db: &'a moonreel_storage::Database,
}

#[async_trait::async_trait]
impl Tracker for Meanwhile<'_> {
    fn id(&self) -> TrackerKind {
        self.tracker.id()
    }
    fn begin_login(
        &self,
        client: Client<'_>,
        at: Option<&str>,
    ) -> Result<LoginStart, TrackerError> {
        self.tracker.begin_login(client, at)
    }
    async fn finish_login(
        &self,
        credential: String,
        details: &LoginDetails,
    ) -> Result<TrackerAccount, TrackerError> {
        self.tracker.finish_login(credential, details).await
    }
    async fn fetch_list(&self, account: &TrackerAccount) -> Result<RemoteList, TrackerError> {
        self.tracker.fetch_list(account).await
    }
    async fn fetch_changes(
        &self,
        account: &TrackerAccount,
        since: i64,
    ) -> Result<RemoteList, TrackerError> {
        self.tracker.fetch_changes(account, since).await
    }
    async fn fetch_entry(
        &self,
        account: &TrackerAccount,
        media_id: &str,
    ) -> Result<Option<RemoteEntry>, TrackerError> {
        self.tracker.fetch_entry(account, media_id).await
    }
    async fn upsert(
        &self,
        account: &TrackerAccount,
        media_id: &str,
        patch: &EntryPatch,
    ) -> Result<RemoteEntry, TrackerError> {
        for id in [7, 8] {
            let id = AnilistId(id);
            self.db.remove_from_library(id, false).await?;
            mark_removed_here(self.db, id).await?;
        }
        self.tracker.upsert(account, media_id, patch).await
    }
    async fn delete(
        &self,
        account: &TrackerAccount,
        media_id: &str,
        entry_id: Option<&str>,
    ) -> Result<(), TrackerError> {
        self.tracker.delete(account, media_id, entry_id).await
    }
    async fn add_custom_lists(
        &self,
        account: &TrackerAccount,
        names: &[String],
    ) -> Result<Vec<String>, TrackerError> {
        self.tracker.add_custom_lists(account, names).await
    }
    async fn delete_custom_list(
        &self,
        account: &TrackerAccount,
        name: &str,
    ) -> Result<(), TrackerError> {
        self.tracker.delete_custom_list(account, name).await
    }
}

#[tokio::test]
async fn a_show_that_is_removed_during_a_sync_stays_away() {
    let (_folder, db) = database(&[ANILIST]).await;
    let there = [7, 8].map(|id| remote(ANILIST, id, LibraryStatus::Watching, 1, None));
    for (id, entry) in [7, 8].into_iter().zip(&there) {
        keep(&db, id, LibraryStatus::Watching, 1, 200).await;
        link(&db, ANILIST, id, entry, 200).await;
    }
    // This one is sent, and both leave the list meanwhile.
    keep(&db, 7, LibraryStatus::Watching, 2, 300).await;
    let tracker = FakeTracker::new(ANILIST, there.to_vec());
    let client = Meanwhile {
        tracker: &tracker,
        db: &db,
    };

    sync_all(&db, &client, true).await;
    sync_all(&db, &client, true).await;

    for id in [7, 8] {
        assert_eq!(db.library_entry(AnilistId(id)).await.unwrap(), None);
        assert!(link_of(&db, ANILIST, id).await.unwrap().local_removed);
    }
}
