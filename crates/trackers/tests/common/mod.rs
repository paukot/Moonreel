// SPDX-License-Identifier: GPL-3.0-or-later

//! A tracker and an AniList lookup that are held in memory, and a database to sync with.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::collections::HashMap;
use std::sync::Mutex;

use async_trait::async_trait;
use moonreel_common::ids::{AnilistId, EpisodeNumber, MalId};
use moonreel_storage::{
    Database, LibraryPatch, LibraryRules, LibraryStatus, ShowData, TrackerAccount,
    TrackerAccountStatus, TrackerKind, TrackerLink,
};
use moonreel_trackers::sync::status_key;
use moonreel_trackers::{
    Change, EntryPatch, LoginPayload, LoginStart, MalIdLookup, RemoteEntry, Tracker, TrackerError,
};
use tempfile::TempDir;

/// A tracker whose list is a vector. An update changes the list as a service would: a field
/// that was left out of the patch keeps its value.
pub struct FakeTracker {
    pub kind: TrackerKind,
    pub remote: Mutex<Vec<RemoteEntry>>,
    pub upserts: Mutex<Vec<(String, EntryPatch)>>,
    pub deletes: Mutex<Vec<(String, Option<String>)>>,
    /// How often one entry was read.
    pub reads: Mutex<u32>,
    pub upsert_error: Option<fn() -> TrackerError>,
    pub delete_error: Option<fn() -> TrackerError>,
}

impl FakeTracker {
    pub fn new(kind: TrackerKind, remote: Vec<RemoteEntry>) -> Self {
        Self {
            kind,
            remote: Mutex::new(remote),
            upserts: Mutex::default(),
            deletes: Mutex::default(),
            reads: Mutex::new(0),
            upsert_error: None,
            delete_error: None,
        }
    }

    pub fn upserts(&self) -> Vec<(String, EntryPatch)> {
        self.upserts.lock().unwrap().clone()
    }

    pub fn deletes(&self) -> Vec<(String, Option<String>)> {
        self.deletes.lock().unwrap().clone()
    }

    pub fn reads(&self) -> u32 {
        *self.reads.lock().unwrap()
    }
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
        Ok(self.remote.lock().unwrap().clone())
    }

    async fn fetch_entry(
        &self,
        _: &TrackerAccount,
        media_id: &str,
    ) -> Result<Option<RemoteEntry>, TrackerError> {
        *self.reads.lock().unwrap() += 1;
        let remote = self.remote.lock().unwrap();
        Ok(remote.iter().find(|e| e.media_id == media_id).cloned())
    }

    async fn upsert(
        &self,
        _: &TrackerAccount,
        media_id: &str,
        patch: &EntryPatch,
    ) -> Result<RemoteEntry, TrackerError> {
        if let Some(error) = self.upsert_error {
            return Err(error());
        }
        self.upserts
            .lock()
            .unwrap()
            .push((media_id.to_string(), patch.clone()));
        let mut remote = self.remote.lock().unwrap();
        let at = remote.iter().position(|e| e.media_id == media_id);
        let old = at.map(|at| remote[at].clone());
        let number = media_id.parse::<u32>().ok();
        let saved = RemoteEntry {
            media_id: media_id.to_string(),
            entry_id: old
                .as_ref()
                .and_then(|e| e.entry_id.clone())
                .or_else(|| Some("entry-1".into())),
            anilist_id: number
                .filter(|_| self.kind == TrackerKind::Anilist)
                .map(AnilistId),
            mal_id: number.filter(|_| self.kind == TrackerKind::Mal).map(MalId),
            status: patch.status,
            progress: patch.progress,
            score: match patch.score {
                Change::Set(score) => score,
                Change::Keep => old.as_ref().and_then(|e| e.score),
            },
            started_on: None,
            finished_on: None,
            rewatches: match patch.rewatches {
                Change::Set(count) => Some(count),
                Change::Keep => old.as_ref().map_or(Some(0), |e| e.rewatches),
            },
            rewatching: patch.rewatching,
            updated_at: Some(1_000),
        };
        match at {
            Some(at) => remote[at] = saved.clone(),
            None => remote.push(saved.clone()),
        }
        Ok(saved)
    }

    async fn delete(
        &self,
        _: &TrackerAccount,
        media_id: &str,
        entry_id: Option<&str>,
    ) -> Result<(), TrackerError> {
        if let Some(error) = self.delete_error {
            return Err(error());
        }
        self.deletes
            .lock()
            .unwrap()
            .push((media_id.to_string(), entry_id.map(str::to_string)));
        self.remote
            .lock()
            .unwrap()
            .retain(|e| e.media_id != media_id);
        Ok(())
    }
}

/// AniList as far as a sync asks it: the AniList IDs of some MyAnimeList IDs.
#[derive(Default)]
pub struct FakeLookup {
    pub known: HashMap<MalId, AnilistId>,
    pub asked: Mutex<Vec<Vec<MalId>>>,
    pub fails: bool,
}

impl FakeLookup {
    pub fn knowing(known: &[(u32, u32)]) -> Self {
        Self {
            known: known
                .iter()
                .map(|(mal, anilist)| (MalId(*mal), AnilistId(*anilist)))
                .collect(),
            ..Self::default()
        }
    }

    pub fn asked(&self) -> Vec<Vec<MalId>> {
        self.asked.lock().unwrap().clone()
    }
}

#[async_trait]
impl MalIdLookup for FakeLookup {
    async fn anilist_ids(
        &self,
        mal_ids: &[MalId],
    ) -> Result<HashMap<MalId, AnilistId>, TrackerError> {
        self.asked.lock().unwrap().push(mal_ids.to_vec());
        if self.fails {
            return Err(TrackerError::Network("AniList is away".into()));
        }
        Ok(mal_ids
            .iter()
            .filter_map(|mal_id| Some((*mal_id, *self.known.get(mal_id)?)))
            .collect())
    }
}

pub fn rules() -> LibraryRules {
    LibraryRules {
        auto_add: true,
        auto_complete: true,
    }
}

pub fn account(tracker: TrackerKind) -> TrackerAccount {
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

/// A database with an account for each of `trackers`.
pub async fn database(trackers: &[TrackerKind]) -> (TempDir, Database) {
    let folder = TempDir::new().unwrap();
    let db = Database::open(&folder.path().join("db.sqlite"))
        .await
        .unwrap();
    for tracker in trackers {
        db.tracker_account_upsert(&account(*tracker)).await.unwrap();
    }
    (folder, db)
}

/// Puts a show on the list here with its first `progress` episodes watched, at time `now`.
pub async fn keep(db: &Database, id: u32, status: LibraryStatus, progress: u32, now: i64) {
    let episodes: Vec<_> = (1..=progress)
        .map(|n| EpisodeNumber(n.to_string()))
        .collect();
    if !episodes.is_empty() {
        db.set_watched(AnilistId(id), &episodes, true, rules(), now)
            .await
            .unwrap();
    }
    change(
        db,
        id,
        LibraryPatch {
            status: Some(status),
            ..LibraryPatch::default()
        },
        now,
    )
    .await;
}

pub async fn change(db: &Database, id: u32, patch: LibraryPatch, now: i64) {
    db.change_library_entry(AnilistId(id), &patch, now)
        .await
        .unwrap();
}

/// What AniList said of a show, as far as a sync reads it.
pub async fn know_show(db: &Database, anilist_id: u32, mal_id: u32) {
    let show = ShowData {
        anilist_id: AnilistId(anilist_id),
        mal_id: Some(MalId(mal_id)),
        title_romaji: Some("Tou no Hi".into()),
        title_english: None,
        title_native: None,
        synonyms: Vec::new(),
        format: Some("TV".into()),
        status: Some("FINISHED".into()),
        episodes_total: Some(24),
        duration_min: Some(24),
        season: None,
        season_year: None,
        start_date: None,
        end_date: None,
        genres: Vec::new(),
        score: None,
        synopsis: None,
        cover_url: None,
        cover_url_extra_large: None,
        cover_color: None,
        banner_url: None,
        next_airing_episode: None,
        next_airing_at: None,
        relations: Vec::new(),
        extra: Default::default(),
    };
    db.put_listed_shows(&[show], 50).await.unwrap();
}

/// An entry on a tracker. On AniList the media ID is the AniList ID; on MyAnimeList it is not.
pub fn remote(
    tracker: TrackerKind,
    media_id: u32,
    status: LibraryStatus,
    progress: u32,
    score: Option<u8>,
) -> RemoteEntry {
    let on_anilist = tracker == TrackerKind::Anilist;
    RemoteEntry {
        media_id: media_id.to_string(),
        entry_id: on_anilist.then(|| format!("e{media_id}")),
        anilist_id: on_anilist.then_some(AnilistId(media_id)),
        mal_id: (!on_anilist).then_some(MalId(media_id)),
        status,
        progress,
        score,
        started_on: None,
        finished_on: None,
        rewatches: on_anilist.then_some(0),
        rewatching: false,
        updated_at: Some(500),
    }
}

/// The link a sync at `synced_at` left for `entry`.
pub async fn link(
    db: &Database,
    tracker: TrackerKind,
    id: u32,
    entry: &RemoteEntry,
    synced_at: i64,
) {
    db.tracker_link_upsert(&TrackerLink {
        tracker,
        anilist_id: AnilistId(id),
        remote_media_id: entry.media_id.clone(),
        remote_entry_id: entry.entry_id.clone(),
        remote_status: status_key(entry.status).to_string(),
        remote_progress: entry.progress,
        remote_score: entry.score,
        synced_local_updated_at: synced_at,
        local_removed: false,
    })
    .await
    .unwrap();
}

pub async fn link_of(db: &Database, tracker: TrackerKind, id: u32) -> Option<TrackerLink> {
    db.tracker_links_list(tracker)
        .await
        .unwrap()
        .into_iter()
        .find(|link| link.anilist_id == AnilistId(id))
}
