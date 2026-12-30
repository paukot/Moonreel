// SPDX-License-Identifier: GPL-3.0-or-later

//! Offline tests for tracker status/score mappings, two-way reconciliation, and token storage.

use moonreel_common::ids::AnilistId;
use moonreel_storage::{LibraryStatus, SyncConflictKind, TrackerKind, TrackerLink};
use moonreel_trackers::RemoteEntry;
use moonreel_trackers::secrets::{FileTokenStore, StoredTokens, TokenStore};
use moonreel_trackers::sync::{
    LocalEntrySnapshot, SyncDecision, from_anilist_status, from_mal_status, reconcile_entry,
    score_from_mal, score_matches, score_to_mal, status_key, to_anilist_status, to_mal_status,
};

fn remote(status: LibraryStatus, progress: u32, score: Option<u8>) -> RemoteEntry {
    RemoteEntry {
        media_id: "1".into(),
        entry_id: Some("10".into()),
        anilist_id: Some(AnilistId(1)),
        mal_id: None,
        status,
        progress,
        score,
        started_on: None,
        finished_on: None,
        rewatches: Some(0),
        rewatching: false,
        updated_at: Some(200),
    }
}

fn local(
    status: LibraryStatus,
    progress: u32,
    score: Option<u8>,
    updated_at: i64,
) -> LocalEntrySnapshot {
    LocalEntrySnapshot {
        status,
        progress,
        score,
        rewatches: 0,
        updated_at,
    }
}

fn link(
    tracker: TrackerKind,
    status: LibraryStatus,
    progress: u32,
    score: Option<u8>,
    synced_local_updated_at: i64,
    local_removed: bool,
) -> TrackerLink {
    TrackerLink {
        tracker,
        anilist_id: AnilistId(1),
        remote_media_id: "1".into(),
        remote_entry_id: Some("10".into()),
        remote_status: status_key(status).into(),
        remote_progress: progress,
        remote_score: score,
        synced_local_updated_at,
        local_removed,
    }
}

#[test]
fn maps_statuses_and_scores_per_docs_08() {
    assert_eq!(to_anilist_status(LibraryStatus::Watching, false), "CURRENT");
    assert_eq!(
        to_anilist_status(LibraryStatus::Watching, true),
        "REPEATING"
    );
    assert_eq!(
        from_anilist_status("REPEATING"),
        (LibraryStatus::Watching, true)
    );
    assert_eq!(
        from_anilist_status("PAUSED"),
        (LibraryStatus::Paused, false)
    );

    assert_eq!(to_mal_status(LibraryStatus::Planning), "plan_to_watch");
    assert_eq!(from_mal_status("on_hold"), LibraryStatus::Paused);

    // MAL 0..=10 rounding and tolerance
    assert_eq!(score_to_mal(None), 0);
    assert_eq!(score_to_mal(Some(85)), 9);
    assert_eq!(score_to_mal(Some(84)), 8);
    assert_eq!(score_from_mal(0), None);
    assert_eq!(score_from_mal(8), Some(80));
    assert!(score_matches(TrackerKind::Mal, Some(84), Some(80)));
    assert!(!score_matches(TrackerKind::Anilist, Some(84), Some(80)));
}

#[test]
fn reconciles_every_row_of_the_two_way_sync_table() {
    // Only local -> push
    assert_eq!(
        reconcile_entry(
            TrackerKind::Anilist,
            Some(&local(LibraryStatus::Watching, 3, Some(80), 100)),
            None,
            None,
        ),
        SyncDecision::PushLocal
    );

    // Only remote -> apply remote
    assert_eq!(
        reconcile_entry(
            TrackerKind::Anilist,
            None,
            Some(&remote(LibraryStatus::Completed, 12, Some(90))),
            None,
        ),
        SyncDecision::ApplyRemote
    );

    // Local unchanged, remote unchanged -> noop
    let prev = link(
        TrackerKind::Anilist,
        LibraryStatus::Watching,
        3,
        Some(80),
        100,
        false,
    );
    assert_eq!(
        reconcile_entry(
            TrackerKind::Anilist,
            Some(&local(LibraryStatus::Watching, 3, Some(80), 100)),
            Some(&remote(LibraryStatus::Watching, 3, Some(80))),
            Some(&prev),
        ),
        SyncDecision::Noop
    );

    // Local changed, remote unchanged -> push local
    assert_eq!(
        reconcile_entry(
            TrackerKind::Anilist,
            Some(&local(LibraryStatus::Watching, 4, Some(80), 150)),
            Some(&remote(LibraryStatus::Watching, 3, Some(80))),
            Some(&prev),
        ),
        SyncDecision::PushLocal
    );

    // Local unchanged, remote changed -> apply remote
    assert_eq!(
        reconcile_entry(
            TrackerKind::Anilist,
            Some(&local(LibraryStatus::Watching, 3, Some(80), 100)),
            Some(&remote(LibraryStatus::Watching, 5, Some(80))),
            Some(&prev),
        ),
        SyncDecision::ApplyRemote
    );

    // Both changed safely (higher progress wins, one-sided score kept) -> merge
    assert_eq!(
        reconcile_entry(
            TrackerKind::Anilist,
            Some(&local(LibraryStatus::Watching, 4, Some(85), 150)),
            Some(&remote(LibraryStatus::Completed, 12, None)),
            Some(&prev),
        ),
        SyncDecision::MergeBoth {
            status: LibraryStatus::Completed,
            progress: 12,
            score: Some(85),
        }
    );

    // Equal progress + different status -> diverged conflict
    assert_eq!(
        reconcile_entry(
            TrackerKind::Anilist,
            Some(&local(LibraryStatus::Paused, 5, None, 150)),
            Some(&remote(LibraryStatus::Dropped, 5, None)),
            Some(&prev),
        ),
        SyncDecision::Conflict(SyncConflictKind::Diverged)
    );

    // Two different scores -> diverged conflict
    assert_eq!(
        reconcile_entry(
            TrackerKind::Anilist,
            Some(&local(LibraryStatus::Watching, 6, Some(70), 150)),
            Some(&remote(LibraryStatus::Watching, 8, Some(90))),
            Some(&prev),
        ),
        SyncDecision::Conflict(SyncConflictKind::Diverged)
    );

    // Entry gone remotely with existing link -> remote_deleted conflict
    assert_eq!(
        reconcile_entry(
            TrackerKind::Anilist,
            Some(&local(LibraryStatus::Watching, 3, Some(80), 100)),
            None,
            Some(&prev),
        ),
        SyncDecision::Conflict(SyncConflictKind::RemoteDeleted)
    );

    // local_removed = true and nothing here -> noop
    let removed_link = link(
        TrackerKind::Anilist,
        LibraryStatus::Watching,
        3,
        Some(80),
        100,
        true,
    );
    assert_eq!(
        reconcile_entry(
            TrackerKind::Anilist,
            None,
            Some(&remote(LibraryStatus::Completed, 12, Some(90))),
            Some(&removed_link),
        ),
        SyncDecision::Noop
    );
}

#[test]
fn t4_a_show_that_was_removed_and_added_again_is_merged_as_if_never_linked() {
    let removed_link = link(
        TrackerKind::Anilist,
        LibraryStatus::Watching,
        3,
        None,
        100,
        true,
    );
    let on_tracker = remote(LibraryStatus::Watching, 3, None);

    // Further on here: both sides take the progress of this side.
    assert_eq!(
        reconcile_entry(
            TrackerKind::Anilist,
            Some(&local(LibraryStatus::Watching, 5, None, 50)),
            Some(&on_tracker),
            Some(&removed_link),
        ),
        SyncDecision::MergeBoth {
            status: LibraryStatus::Watching,
            progress: 5,
            score: None,
        }
    );
    // Gone from the tracker meanwhile: it is put there again, not reported as a conflict.
    assert_eq!(
        reconcile_entry(
            TrackerKind::Anilist,
            Some(&local(LibraryStatus::Watching, 5, None, 50)),
            None,
            Some(&removed_link),
        ),
        SyncDecision::PushLocal
    );
}

#[test]
fn file_token_store_round_trips_and_deletes_securely() {
    let dir = tempfile::tempdir().expect("tempdir");
    let store = FileTokenStore::new(dir.path().join("tracker-tokens.json"));

    assert!(store.get(TrackerKind::Anilist).expect("get").is_none());

    let tokens = StoredTokens {
        access_token: "secret-token-value".into(),
        refresh_token: Some("refresh-value".into()),
        expires_at: Some(999_999),
        lasts_s: None,
    };
    assert!(!format!("{tokens:?}").contains("secret-token-value"));

    store.set(TrackerKind::Anilist, &tokens).expect("set");
    let loaded = store
        .get(TrackerKind::Anilist)
        .expect("get")
        .expect("present");
    assert_eq!(loaded.access_token, "secret-token-value");
    assert_eq!(loaded.refresh_token.as_deref(), Some("refresh-value"));

    store.delete(TrackerKind::Anilist).expect("delete");
    assert!(store.get(TrackerKind::Anilist).expect("get").is_none());
}
