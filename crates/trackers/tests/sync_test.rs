// SPDX-License-Identifier: GPL-3.0-or-later

//! Offline tests for tracker status/score mappings, two-way reconciliation, and token storage.

use moonreel_common::ids::AnilistId;
use moonreel_storage::{EntryDetails, LibraryStatus, SyncConflictKind, TrackerKind, TrackerLink};
use moonreel_trackers::RemoteEntry;
use moonreel_trackers::secrets::{FileTokenStore, StoredTokens, TokenStore};
use moonreel_trackers::sync::{
    Agreed, LocalEntrySnapshot, SyncDecision, from_anilist_status, from_mal_status,
    reconcile_entry, score_from_mal, score_matches, score_to_mal, status_key, to_anilist_status,
    to_mal_status,
};

/// What an entry of AniList says without anything special.
fn said() -> EntryDetails {
    EntryDetails {
        started_on: Some(String::new()),
        finished_on: Some(String::new()),
        rewatches: Some(0),
        notes: Some(String::new()),
        private: Some(false),
        hidden_from_status_lists: Some(false),
        priority: Some(0),
        tags: None,
        collections: Some(Vec::new()),
        advanced_scores: None,
    }
}

fn agreed(status: LibraryStatus, progress: u32, score: Option<u8>) -> Agreed {
    Agreed {
        status,
        progress,
        score,
        details: said(),
    }
}

fn remote(status: LibraryStatus, progress: u32, score: Option<u8>) -> RemoteEntry {
    RemoteEntry {
        media_id: "1".into(),
        entry_id: Some("10".into()),
        anilist_id: Some(AnilistId(1)),
        mal_id: None,
        status,
        progress,
        score,
        details: said(),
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
        details: said(),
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
        remote_details: Some(said()),
        synced_local_updated_at,
        local_removed,
    }
}

#[test]
fn maps_statuses_and_scores_per_docs_08() {
    assert_eq!(to_anilist_status(LibraryStatus::Watching), "CURRENT");
    assert_eq!(to_anilist_status(LibraryStatus::Rewatching), "REPEATING");
    assert_eq!(from_anilist_status("REPEATING"), LibraryStatus::Rewatching);
    assert_eq!(from_anilist_status("PAUSED"), LibraryStatus::Paused);

    assert_eq!(to_mal_status(LibraryStatus::Planning), "plan_to_watch");
    assert_eq!(from_mal_status("on_hold", false), LibraryStatus::Paused);
    // MyAnimeList keeps the flag beside either of the two.
    assert_eq!(
        from_mal_status("completed", true),
        LibraryStatus::Rewatching
    );
    assert_eq!(from_mal_status("watching", true), LibraryStatus::Rewatching);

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
            true,
        ),
        SyncDecision::PushLocal(agreed(LibraryStatus::Watching, 3, Some(80)))
    );

    // Only remote -> apply remote
    assert_eq!(
        reconcile_entry(
            TrackerKind::Anilist,
            None,
            Some(&remote(LibraryStatus::Completed, 12, Some(90))),
            None,
            true,
        ),
        SyncDecision::ApplyRemote(agreed(LibraryStatus::Completed, 12, Some(90)))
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
            true,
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
            true,
        ),
        SyncDecision::PushLocal(agreed(LibraryStatus::Watching, 4, Some(80)))
    );

    // Local unchanged, remote changed -> apply remote
    assert_eq!(
        reconcile_entry(
            TrackerKind::Anilist,
            Some(&local(LibraryStatus::Watching, 3, Some(80), 100)),
            Some(&remote(LibraryStatus::Watching, 5, Some(80))),
            Some(&prev),
            true,
        ),
        SyncDecision::ApplyRemote(agreed(LibraryStatus::Watching, 5, Some(80)))
    );

    // Both changed safely (higher progress wins, one-sided score kept) -> merge
    assert_eq!(
        reconcile_entry(
            TrackerKind::Anilist,
            Some(&local(LibraryStatus::Watching, 4, Some(85), 150)),
            Some(&remote(LibraryStatus::Completed, 12, None)),
            Some(&prev),
            true,
        ),
        SyncDecision::MergeBoth(agreed(LibraryStatus::Completed, 12, Some(85)))
    );

    // Equal progress + different status -> diverged conflict
    assert_eq!(
        reconcile_entry(
            TrackerKind::Anilist,
            Some(&local(LibraryStatus::Paused, 5, None, 150)),
            Some(&remote(LibraryStatus::Dropped, 5, None)),
            Some(&prev),
            true,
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
            true,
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
            true,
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
            true,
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

    // Further on here: the tracker takes the progress of this side.
    assert_eq!(
        reconcile_entry(
            TrackerKind::Anilist,
            Some(&local(LibraryStatus::Watching, 5, None, 50)),
            Some(&on_tracker),
            Some(&removed_link),
            true,
        ),
        SyncDecision::PushLocal(agreed(LibraryStatus::Watching, 5, None))
    );
    // Gone from the tracker meanwhile: it is put there again, not reported as a conflict.
    assert_eq!(
        reconcile_entry(
            TrackerKind::Anilist,
            Some(&local(LibraryStatus::Watching, 5, None, 50)),
            None,
            Some(&removed_link),
            true,
        ),
        SyncDecision::PushLocal(agreed(LibraryStatus::Watching, 5, None))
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
