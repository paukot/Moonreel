// SPDX-License-Identifier: GPL-3.0-or-later

//! A tracker and an AniList lookup that are held in memory, and a database to sync with.

#![allow(dead_code, clippy::unwrap_used, clippy::expect_used)]

use std::collections::HashMap;
use std::sync::Mutex;
use std::sync::mpsc::{Sender, channel};

use async_trait::async_trait;
use moonreel_common::ids::{AnilistId, EpisodeNumber, MalId};
use moonreel_storage::{
    Database, EntryDetails, LibraryPatch, LibraryRules, LibraryStatus, ShowData, TrackerAccount,
    TrackerAccountStatus, TrackerKind, TrackerLink,
};
use moonreel_trackers::orchestrator::{Pull, Settled, Step, Syncing, mark_removed_here};
use moonreel_trackers::secrets::{StoredTokens, TokenStore};
use moonreel_trackers::sync::status_key;
use moonreel_trackers::{
    Change, Client, ConflictChoice, EntryPatch, ListOptions, LoginDetails, LoginStart, MalIdLookup,
    RemoteEntry, RemoteList, SyncReport, Tracker, TrackerError,
};
use tempfile::TempDir;

/// The tokens of a test, which no file holds.
#[derive(Default)]
pub struct MemoryTokenStore(Mutex<HashMap<TrackerKind, StoredTokens>>);

impl TokenStore for MemoryTokenStore {
    fn get(&self, tracker: TrackerKind) -> Result<Option<StoredTokens>, TrackerError> {
        Ok(self.0.lock().unwrap().get(&tracker).cloned())
    }

    fn set(&self, tracker: TrackerKind, tokens: &StoredTokens) -> Result<(), TrackerError> {
        self.0.lock().unwrap().insert(tracker, tokens.clone());
        Ok(())
    }

    fn delete(&self, tracker: TrackerKind) -> Result<(), TrackerError> {
        self.0.lock().unwrap().remove(&tracker);
        Ok(())
    }
}

/// A tracker whose list is a vector. An update changes the list as a service would: a field
/// that was left out of the patch keeps its value.
pub struct FakeTracker {
    pub kind: TrackerKind,
    pub remote: Mutex<Vec<RemoteEntry>>,
    pub upserts: Mutex<Vec<(String, EntryPatch)>>,
    pub deletes: Mutex<Vec<(String, Option<String>)>>,
    /// What a list tells about the account.
    pub options: Mutex<Option<ListOptions>>,
    /// How often one entry was read.
    pub reads: Mutex<u32>,
    /// Each reading of the list: None for the whole of it, else since when.
    pub pulls: Mutex<Vec<Option<i64>>>,
    /// What every request fails with.
    pub away: Mutex<Option<fn() -> TrackerError>>,
    /// Whether reading the list never ends.
    pub hangs: bool,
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
            options: Mutex::default(),
            reads: Mutex::new(0),
            pulls: Mutex::default(),
            away: Mutex::default(),
            hangs: false,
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

    pub fn pulls(&self) -> Vec<Option<i64>> {
        self.pulls.lock().unwrap().clone()
    }

    pub fn set_away(&self, error: Option<fn() -> TrackerError>) {
        *self.away.lock().unwrap() = error;
    }

    fn list(&self, entries: Vec<RemoteEntry>) -> RemoteList {
        RemoteList {
            entries,
            options: self.options.lock().unwrap().clone(),
        }
    }

    fn is_there(&self) -> Result<(), TrackerError> {
        match *self.away.lock().unwrap() {
            Some(error) => Err(error()),
            None => Ok(()),
        }
    }

    async fn pull(&self, since: Option<i64>) -> Result<(), TrackerError> {
        self.pulls.lock().unwrap().push(since);
        if self.hangs {
            std::future::pending::<()>().await;
        }
        self.is_there()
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

    /// The address names the client.
    fn begin_login(&self, client: Client<'_>, _: Option<&str>) -> Result<LoginStart, TrackerError> {
        Ok(LoginStart {
            tracker: self.kind,
            authorize_url: client.id.to_owned(),
            paste_url: client.paste_id.map(str::to_owned),
            details: LoginDetails::default(),
        })
    }

    async fn finish_login(
        &self,
        credential: String,
        _: &LoginDetails,
    ) -> Result<TrackerAccount, TrackerError> {
        // The token says who it is.
        Ok(TrackerAccount {
            user_id: credential,
            last_synced_at: None,
            ..account(self.kind)
        })
    }

    async fn fetch_list(&self, _: &TrackerAccount) -> Result<RemoteList, TrackerError> {
        self.pull(None).await?;
        Ok(self.list(self.remote.lock().unwrap().clone()))
    }

    async fn fetch_changes(
        &self,
        _: &TrackerAccount,
        since: i64,
    ) -> Result<RemoteList, TrackerError> {
        self.pull(Some(since)).await?;
        let remote = self.remote.lock().unwrap();
        let changed = remote.iter().filter(|e| e.updated_at >= Some(since));
        Ok(self.list(changed.cloned().collect()))
    }

    async fn fetch_entry(
        &self,
        _: &TrackerAccount,
        media_id: &str,
    ) -> Result<Option<RemoteEntry>, TrackerError> {
        *self.reads.lock().unwrap() += 1;
        self.is_there()?;
        let remote = self.remote.lock().unwrap();
        Ok(remote.iter().find(|e| e.media_id == media_id).cloned())
    }

    async fn upsert(
        &self,
        _: &TrackerAccount,
        media_id: &str,
        patch: &EntryPatch,
    ) -> Result<RemoteEntry, TrackerError> {
        self.is_there()?;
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
            details: {
                let old = old.map_or_else(nothing_said, |old| old.details);
                let new = patch.details.clone();
                EntryDetails {
                    started_on: new.started_on.or(old.started_on),
                    finished_on: new.finished_on.or(old.finished_on),
                    rewatches: new.rewatches.or(old.rewatches),
                    notes: new.notes.or(old.notes),
                    private: new.private.or(old.private),
                    hidden_from_status_lists: new
                        .hidden_from_status_lists
                        .or(old.hidden_from_status_lists),
                    priority: new.priority.or(old.priority),
                    tags: new.tags.or(old.tags),
                    collections: new.collections.or(old.collections),
                    advanced_scores: old.advanced_scores,
                }
            },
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
        self.is_there()?;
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

    async fn add_custom_lists(
        &self,
        _: &TrackerAccount,
        names: &[String],
    ) -> Result<Vec<String>, TrackerError> {
        let mut options = self.options.lock().unwrap();
        let options = options.as_mut().ok_or(TrackerError::NotOnService)?;
        options.custom_lists.extend(names.iter().cloned());
        Ok(options.custom_lists.clone())
    }

    async fn delete_custom_list(&self, _: &TrackerAccount, name: &str) -> Result<(), TrackerError> {
        self.is_there()?;
        let mut options = self.options.lock().unwrap();
        let options = options.as_mut().ok_or(TrackerError::NotOnService)?;
        options.custom_lists.retain(|list| list != name);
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

/// Keeps a paused clock where it is: with this blocking task about, Tokio does not take the wait
/// for the database, or for a socket, for an idle moment.
pub struct StillClock {
    _release: Sender<()>,
}

impl StillClock {
    pub fn new() -> Self {
        let (release, held) = channel();
        tokio::task::spawn_blocking(move || held.recv());
        Self { _release: release }
    }
}

/// When the syncs below happen.
pub const NOW: i64 = 1_000;

/// One account's sync at `now`, and what it told.
pub struct Desk<'a> {
    pub db: &'a Database,
    pub client: &'a dyn Tracker,
    pub lookup: &'a FakeLookup,
    pub sync_scores: bool,
    pub sync_notes: bool,
    pub now: i64,
    pub told: Mutex<Vec<Step>>,
}

impl<'a> Desk<'a> {
    pub fn new(db: &'a Database, client: &'a dyn Tracker, lookup: &'a FakeLookup) -> Self {
        Self {
            db,
            client,
            lookup,
            sync_scores: true,
            sync_notes: true,
            now: NOW,
            told: Mutex::default(),
        }
    }

    async fn with<T>(&self, how: impl AsyncFnOnce(Syncing<'_>) -> T) -> T {
        let account = account(self.client.id());
        how(Syncing {
            db: self.db,
            client: self.client,
            account: &account,
            lookup: self.lookup,
            sync_scores: self.sync_scores,
            sync_notes: self.sync_notes,
            now: &|| self.now,
            tell: &|step| self.told.lock().unwrap().push(step),
        })
        .await
    }

    pub async fn sync(&self, pull: Pull) -> Result<SyncReport, TrackerError> {
        self.with(async |syncing| syncing.run(pull).await).await
    }

    pub async fn push(&self, id: u32) -> Result<Settled, TrackerError> {
        self.with(async |syncing| syncing.settle_alone(AnilistId(id)).await)
            .await
    }

    pub async fn delete(&self, id: u32) -> Result<(), TrackerError> {
        self.with(async |syncing| syncing.delete(AnilistId(id)).await)
            .await
    }

    /// Settles the one conflict there is.
    pub async fn resolve(&self, choice: ConflictChoice) -> Result<Option<AnilistId>, TrackerError> {
        let conflict = self.db.sync_conflicts_list().await?.remove(0);
        self.with(async |syncing| syncing.resolve(&conflict, choice).await)
            .await
    }

    /// The shows whose marks were taken away.
    pub fn lowered(&self) -> Vec<u32> {
        let told = self.told.lock().unwrap();
        let ids = told.iter().filter_map(|step| match step {
            Step::Lowered(id) => Some(id.0),
            _ => None,
        });
        ids.collect()
    }
}

/// A sync of the whole list.
pub async fn sync_all(db: &Database, client: &dyn Tracker, sync_scores: bool) -> SyncReport {
    let lookup = FakeLookup::default();
    let desk = Desk {
        sync_scores,
        ..Desk::new(db, client, &lookup)
    };
    desk.sync(Pull::Whole).await.unwrap()
}

/// What a change of one show does once its time has come.
pub async fn push(db: &Database, client: &dyn Tracker, id: u32) -> Settled {
    let lookup = FakeLookup::default();
    Desk::new(db, client, &lookup).push(id).await.unwrap()
}

pub async fn removed(db: &Database, id: u32) {
    mark_removed_here(db, AnilistId(id)).await.unwrap();
}

pub fn rules() -> LibraryRules {
    LibraryRules {
        auto_add: true,
        auto_complete: true,
    }
}

/// One whose first sync the user has let run.
pub fn account(tracker: TrackerKind) -> TrackerAccount {
    TrackerAccount {
        tracker,
        username: "tester".into(),
        user_id: "42".into(),
        client_id: None,
        status: TrackerAccountStatus::Connected,
        last_synced_at: Some(100),
        created_at: 100,
        signed_in_until: None,
        score_format: None,
        avatar_url: None,
        title_language: None,
        unread: 0,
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
        details: EntryDetails {
            rewatches: on_anilist.then_some(0),
            ..EntryDetails::default()
        },
        updated_at: Some(500),
    }
}

/// The details of an entry that a tracker says all about and that holds none.
pub fn nothing_said() -> EntryDetails {
    EntryDetails {
        started_on: Some(String::new()),
        finished_on: Some(String::new()),
        rewatches: Some(0),
        notes: Some(String::new()),
        private: Some(false),
        hidden_from_status_lists: Some(false),
        priority: Some(0),
        tags: Some(Vec::new()),
        collections: Some(Vec::new()),
        advanced_scores: None,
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
        remote_details: Some(entry.details.clone()),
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
