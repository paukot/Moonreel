// SPDX-License-Identifier: GPL-3.0-or-later

#![allow(clippy::unwrap_used, clippy::expect_used)]

//! Regression tests for `moonreel_trackers::orchestrator` (MAL ID safety, Paused/Planning
//! preservation, and auth-error propagation).

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use moonreel_common::ids::{AnilistId, EpisodeNumber};
use moonreel_storage::{
    Database, LibraryPatch, LibraryRules, LibraryStatus, TrackerAccount, TrackerAccountStatus,
    TrackerKind,
};
use moonreel_trackers::orchestrator::sync_tracker;
use moonreel_trackers::{EntryPatch, LoginPayload, LoginStart, RemoteEntry, Tracker, TrackerError};
use tempfile::TempDir;

struct FakeTracker {
    kind: TrackerKind,
    remote: Vec<RemoteEntry>,
    upserts: Arc<Mutex<Vec<(String, EntryPatch)>>>,
    upsert_error: Option<fn() -> TrackerError>,
}

#[async_trait]
impl Tracker for FakeTracker {
    fn id(&self) -> TrackerKind {
        self.kind
    }

    fn begin_login(&self, _: Option<&str>) -> Result<LoginStart, TrackerError> {
        unreachable!()
    }

    async fn finish_login(
        &self,
        _: LoginPayload,
        _: Option<&str>,
    ) -> Result<TrackerAccount, TrackerError> {
        unreachable!()
    }

    async fn fetch_list(&self, _: &TrackerAccount) -> Result<Vec<RemoteEntry>, TrackerError> {
        Ok(self.remote.clone())
    }

    async fn upsert(
        &self,
        _: &TrackerAccount,
        media_id: &str,
        patch: &EntryPatch,
    ) -> Result<RemoteEntry, TrackerError> {
        if let Some(err_fn) = self.upsert_error {
            return Err(err_fn());
        }
        self.upserts
            .lock()
            .unwrap()
            .push((media_id.to_string(), patch.clone()));
        Ok(RemoteEntry {
            media_id: media_id.to_string(),
            entry_id: Some("entry-1".into()),
            anilist_id: media_id.parse::<u32>().ok().map(AnilistId),
            mal_id: None,
            status: patch.status,
            progress: patch.progress,
            score: patch.score,
            started_on: None,
            finished_on: None,
            rewatches: patch.rewatches,
            rewatching: patch.rewatching,
            updated_at: Some(1_000),
        })
    }

    async fn delete(
        &self,
        _: &TrackerAccount,
        _: &str,
        _: Option<&str>,
    ) -> Result<(), TrackerError> {
        Ok(())
    }
}

fn rules() -> LibraryRules {
    LibraryRules {
        auto_add: true,
        auto_complete: true,
    }
}

fn account(tracker: TrackerKind) -> TrackerAccount {
    TrackerAccount {
        tracker,
        username: "tester".into(),
        user_id: "42".into(),
        client_id: None,
        status: TrackerAccountStatus::Connected,
        last_synced_at: None,
        created_at: 100,
    }
}

#[tokio::test]
async fn apply_remote_preserves_paused_status_when_progress_is_positive() {
    let tmp = TempDir::new().unwrap();
    let db = Database::open(&tmp.path().join("db.sqlite")).await.unwrap();
    db.tracker_account_upsert(&account(TrackerKind::Anilist))
        .await
        .unwrap();

    let client = FakeTracker {
        kind: TrackerKind::Anilist,
        remote: vec![RemoteEntry {
            media_id: "9001".into(),
            entry_id: Some("e1".into()),
            anilist_id: Some(AnilistId(9001)),
            mal_id: None,
            status: LibraryStatus::Paused,
            progress: 4,
            score: Some(80),
            started_on: None,
            finished_on: None,
            rewatches: 0,
            rewatching: false,
            updated_at: Some(500),
        }],
        upserts: Arc::default(),
        upsert_error: None,
    };

    let report = sync_tracker(&db, &client, TrackerKind::Anilist, rules(), true)
        .await
        .unwrap();
    assert_eq!(report.pulled, 1);

    let entry = db.library_entry(AnilistId(9001)).await.unwrap().unwrap();
    assert_eq!(entry.status, LibraryStatus::Paused);
    assert_eq!(entry.progress, 4);
    assert_eq!(entry.score, Some(80));
}

#[tokio::test]
async fn mal_sync_never_pushes_anilist_id_when_mal_id_is_unknown() {
    let tmp = TempDir::new().unwrap();
    let db = Database::open(&tmp.path().join("db.sqlite")).await.unwrap();
    db.tracker_account_upsert(&account(TrackerKind::Mal))
        .await
        .unwrap();

    let rules = rules();
    db.change_library_entry(
        AnilistId(154587),
        &LibraryPatch {
            status: Some(LibraryStatus::Watching),
            ..LibraryPatch::default()
        },
        200,
    )
    .await
    .unwrap();
    db.set_watched(
        AnilistId(154587),
        &[EpisodeNumber("1".into())],
        true,
        rules,
        200,
    )
    .await
    .unwrap();

    let upserts = Arc::default();
    let client = FakeTracker {
        kind: TrackerKind::Mal,
        remote: vec![],
        upserts: Arc::clone(&upserts),
        upsert_error: None,
    };

    let report = sync_tracker(&db, &client, TrackerKind::Mal, rules, true)
        .await
        .unwrap();
    assert_eq!(report.pushed, 0);
    assert!(upserts.lock().unwrap().is_empty());
}

#[tokio::test]
async fn sync_marks_account_needs_auth_when_upsert_returns_auth_expired() {
    let tmp = TempDir::new().unwrap();
    let db = Database::open(&tmp.path().join("db.sqlite")).await.unwrap();
    db.tracker_account_upsert(&account(TrackerKind::Anilist))
        .await
        .unwrap();

    db.change_library_entry(
        AnilistId(77),
        &LibraryPatch {
            status: Some(LibraryStatus::Watching),
            ..LibraryPatch::default()
        },
        200,
    )
    .await
    .unwrap();

    let client = FakeTracker {
        kind: TrackerKind::Anilist,
        remote: vec![],
        upserts: Arc::default(),
        upsert_error: Some(|| TrackerError::AuthExpired("401".into())),
    };

    let err = sync_tracker(&db, &client, TrackerKind::Anilist, rules(), true)
        .await
        .unwrap_err();
    assert!(matches!(err, TrackerError::AuthExpired(_)));

    let stored = db
        .tracker_account_get(TrackerKind::Anilist)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.status, TrackerAccountStatus::NeedsAuth);
}
