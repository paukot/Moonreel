// SPDX-License-Identifier: GPL-3.0-or-later

//! Brings the watchlist here and the list on one tracker in step, show by show
//! (docs/08-metadata-and-trackers.md, Sync). When that happens is up to the service.

use std::collections::{BTreeSet, HashMap};

use moonreel_common::error::CommandError;
use moonreel_common::ids::{AnilistId, MalId};
use moonreel_common::redact::mark_show;
use moonreel_storage::{
    Database, LibraryEntry, LibraryPatch, LibraryStatus, OutboxAction, OutboxRow, PullState,
    SyncConflictRow, TrackerAccount, TrackerAccountStatus, TrackerKind, TrackerLink,
};

use crate::outbox::retry_at;
use crate::sync::{
    Agreed, LocalEntrySnapshot, SyncDecision, reconcile_entry_with_options, status_key,
};
use crate::{
    ConflictChoice, EntryPatch, ListComparison, ListOptions, MalIdLookup, RemoteEntry, RemoteList,
    SyncReport, Tracker, TrackerError,
};

/// How old the last reading of the whole list may be before a sync reads all of it again: only
/// that shows what was deleted on the tracker.
const WHOLE_LIST_EVERY_S: i64 = 24 * 60 * 60;
/// So many shows that fail one after another end a sync: it is not the shows then.
const FAILURES_IN_A_ROW: u32 = 3;

/// How much of the tracker's list a sync reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pull {
    Whole,
    /// What was changed there since the last sync, where that is enough.
    Changes,
}

/// What a sync tells while it runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// So many of the shows were compared.
    Progress { done: u32, total: u32 },
    /// A show needs the user, who has not been told of it before.
    Conflict(AnilistId),
    /// Watched marks of the show were taken away.
    Lowered(AnilistId),
}

/// What one look at a show came to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Settled {
    Nothing,
    Pushed,
    Pulled,
    Merged,
    Conflict,
}

impl Settled {
    /// Whether the watchlist here is another one now.
    pub fn changed_here(self) -> bool {
        matches!(self, Self::Pulled | Self::Merged)
    }
}

/// One connected account, and what a sync with it needs.
pub struct Syncing<'a> {
    pub db: &'a Database,
    pub client: &'a dyn Tracker,
    pub account: &'a TrackerAccount,
    /// Asked for the AniList IDs of the entries that MyAnimeList names and the database does not
    /// know.
    pub lookup: &'a dyn MalIdLookup,
    pub sync_scores: bool,
    pub sync_notes: bool,
    pub now: &'a (dyn Fn() -> i64 + Send + Sync),
    pub tell: &'a (dyn Fn(Step) + Send + Sync),
}

impl Syncing<'_> {
    /// A sync of everything.
    pub async fn run(&self, pull: Pull) -> Result<SyncReport, TrackerError> {
        let result = self.compare_all(pull).await;
        if let Err(error) = &result {
            self.note_auth_failure(error).await;
        }
        result
    }

    async fn compare_all(&self, pull: Pull) -> Result<SyncReport, TrackerError> {
        let tracker = self.account.tracker;
        let began = (self.now)();
        let before = self.db.pull_state(tracker).await?;
        let since = before.pulled_through.filter(|_| {
            pull == Pull::Changes
                && before
                    .full_pull_at
                    .is_some_and(|at| began - at < WHOLE_LIST_EVERY_S)
        });
        let listed = match since {
            Some(since) => self.client.fetch_changes(self.account, since).await?,
            None => self.client.fetch_list(self.account).await?,
        };
        let listed = self.take_options(listed).await?;
        let newest = listed.iter().filter_map(|entry| entry.updated_at).max();

        let links = self.db.tracker_links_list(tracker).await?;
        let links: HashMap<AnilistId, TrackerLink> = links
            .into_iter()
            .map(|link| (link.anilist_id, link))
            .collect();
        let here = self.entries_here().await?;
        let outbox = self.db.outbox(tracker).await?;
        let outbox: HashMap<AnilistId, OutboxRow> = outbox
            .into_iter()
            .map(|row| (row.anilist_id, row))
            .collect();
        let Matched {
            entries: remote,
            unmatched,
            all_asked,
        } = by_anilist_id(self.db, self.lookup, &links, listed).await?;

        let mut ids: BTreeSet<AnilistId> = remote.keys().copied().collect();
        if since.is_none() {
            ids.extend(here.keys());
            ids.extend(links.keys());
        } else {
            for id in here.keys() {
                // What waits for another try has a time of its own.
                if !outbox.contains_key(id) && has_news(self.db, tracker, *id).await? {
                    ids.insert(*id);
                }
            }
        }

        let mut report = SyncReport {
            tracker: Some(tracker),
            unmatched,
            ..SyncReport::default()
        };
        let total = u32::try_from(ids.len()).unwrap_or(u32::MAX);
        let mut in_a_row = 0;
        for (done, id) in (0..).zip(ids) {
            (self.tell)(Step::Progress { done, total });
            let row = outbox.get(&id);
            if row.is_some_and(|row| row.action == OutboxAction::Delete) {
                continue;
            }
            // An entry that is not listed is flagged, or came just now and is pushed by itself.
            if !here.contains_key(&id) && self.db.library_entry(id).await?.is_some() {
                continue;
            }
            let settled = match remote.get(&id) {
                None if since.is_some() => self.settle_alone(id).await,
                entry => self.settle(id, entry).await,
            };
            match settled {
                Ok(settled) => {
                    in_a_row = 0;
                    match settled {
                        Settled::Nothing => {}
                        Settled::Pushed => report.pushed += 1,
                        Settled::Pulled => report.pulled += 1,
                        Settled::Merged => report.merged += 1,
                        Settled::Conflict => report.conflicts += 1,
                    }
                    if let Some(row) = row {
                        self.db.outbox_done(tracker, id, row.version).await?;
                    }
                }
                Err(error) if ends_a_sync(&error) => return Err(error),
                Err(error) => {
                    self.failed(id, row, &error).await?;
                    in_a_row += 1;
                    if in_a_row == FAILURES_IN_A_ROW {
                        return Err(error);
                    }
                }
            }
        }

        let state = PullState {
            pulled_through: newest.or(before.pulled_through).or(Some(0)),
            full_pull_at: if since.is_none() {
                Some(began)
            } else {
                before.full_pull_at
            },
        };
        // An entry that could not be named is to be read again.
        if all_asked {
            self.db.set_pull_state(tracker, state).await?;
        }
        self.db
            .tracker_account_mark_synced(tracker, (self.now)())
            .await?;
        Ok(report)
    }

    /// Reads both lists and says how they differ. Nothing is changed.
    pub async fn compare(&self) -> Result<ListComparison, TrackerError> {
        let result = self.compare_lists().await;
        if let Err(error) = &result {
            self.note_auth_failure(error).await;
        }
        result
    }

    async fn compare_lists(&self) -> Result<ListComparison, TrackerError> {
        let tracker = self.account.tracker;
        let listed = self.client.fetch_list(self.account).await?.entries;
        let Matched {
            entries: remote,
            unmatched,
            ..
        } = by_anilist_id(self.db, self.lookup, &HashMap::new(), listed).await?;
        let mut comparison = ListComparison {
            unmatched,
            ..ListComparison::default()
        };
        let here = self.entries_here().await?;
        let there = remote.keys().filter(|id| !here.contains_key(id)).count();
        comparison.only_there = u32::try_from(there).unwrap_or(u32::MAX);
        for id in here.keys() {
            let Some(remote) = remote.get(id) else {
                comparison.only_here += 1;
                continue;
            };
            let entry = self.db.library_entry(*id).await?;
            let local = entry.as_ref().map(|entry| self.snapshot(entry));
            let remote = &self.told(remote);
            let (local, scores) = (local.as_ref(), self.sync_scores);
            match reconcile_entry_with_options(tracker, local, Some(remote), None, scores) {
                SyncDecision::Noop => comparison.equal += 1,
                _ => comparison.different += 1,
            }
        }
        Ok(comparison)
    }

    /// Keeps what a list says about the account beside its entries.
    async fn take_options(&self, list: RemoteList) -> Result<Vec<RemoteEntry>, TrackerError> {
        if let Some(ListOptions { look, custom_lists }) = list.options {
            let tracker = self.account.tracker;
            self.db.tracker_account_describe(tracker, &look).await?;
            let now = (self.now)();
            self.db.collections_on_anilist(&custom_lists, now).await?;
        }
        Ok(list.entries)
    }

    fn snapshot(&self, entry: &LibraryEntry) -> LocalEntrySnapshot {
        LocalEntrySnapshot::of(entry, self.account.tracker, self.sync_notes)
    }

    /// The entry of the tracker without what is not synced.
    fn told(&self, remote: &RemoteEntry) -> RemoteEntry {
        let mut told = remote.clone();
        if !self.sync_notes {
            told.details.notes = None;
        }
        told
    }

    /// When each entry of the watchlist was changed. Flagged shows are not among them.
    async fn entries_here(&self) -> Result<HashMap<AnilistId, i64>, TrackerError> {
        let mut here = HashMap::new();
        for status in LibraryStatus::ALL {
            let rows = self.db.library_list(status).await?;
            let rows = rows.entries.into_iter();
            here.extend(rows.map(|row| (row.anilist_id, row.entry.updated_at)));
        }
        Ok(here)
    }

    /// Notes that a show failed, and when it is tried again.
    pub(crate) async fn failed(
        &self,
        id: AnilistId,
        row: Option<&OutboxRow>,
        error: &TrackerError,
    ) -> Result<(), TrackerError> {
        let tracker = self.account.tracker;
        tracing::warn!(?tracker, show = %mark_show(id), %error, "a show was not synced");
        let now = (self.now)();
        let (version, attempts) = match row {
            Some(row) => (row.version, row.attempts),
            None => {
                let action = OutboxAction::Push;
                (self.db.outbox_put(tracker, id, action, now).await?, 0)
            }
        };
        let code = CommandError::from(error).code;
        self.db
            .outbox_failed(tracker, id, version, &code, retry_at(attempts + 1, now))
            .await?;
        Ok(())
    }

    /// Brings one show in step, whose entry on the tracker is read first. Without anything new
    /// here nobody is asked.
    pub async fn settle_alone(&self, id: AnilistId) -> Result<Settled, TrackerError> {
        let tracker = self.account.tracker;
        if !has_news(self.db, tracker, id).await? {
            return Ok(Settled::Nothing);
        }
        let link = self.db.tracker_link(tracker, id).await?;
        let Some(media_id) = media_id_of(self.db, tracker, id, link.as_ref(), None).await else {
            return Ok(Settled::Nothing);
        };
        let remote = self.client.fetch_entry(self.account, &media_id).await?;
        self.settle(id, remote.as_ref()).await
    }

    /// Does for one show what the table of docs/08 says.
    async fn settle(
        &self,
        id: AnilistId,
        remote: Option<&RemoteEntry>,
    ) -> Result<Settled, TrackerError> {
        let tracker = self.account.tracker;
        // Read here and not when the sync began, which can be a while ago: the show may have been
        // removed since.
        let entry = self.db.library_entry(id).await?;
        let link = self.db.tracker_link(tracker, id).await?;
        let link = link.as_ref();
        let local = entry.as_ref().map(|entry| self.snapshot(entry));
        let remote = remote.map(|remote| self.told(remote));
        let remote = remote.as_ref();
        let decision =
            reconcile_entry_with_options(tracker, local.as_ref(), remote, link, self.sync_scores);
        let settled = match (decision, &local) {
            (SyncDecision::Noop, Some(local)) => {
                if let Some(remote) = remote
                    && link.is_none_or(|link| !is_current(link, local, remote))
                {
                    let link = link_to(tracker, id, remote, local.updated_at);
                    self.db.tracker_link_upsert(&link).await?;
                    self.db.sync_conflict_settled(tracker, id).await?;
                }
                return Ok(Settled::Nothing);
            }
            (SyncDecision::PushLocal(agreed), Some(local)) => {
                let Some(media_id) = media_id_of(self.db, tracker, id, link, remote).await else {
                    return Ok(Settled::Nothing);
                };
                let saved = self.push(&media_id, &agreed, remote).await?;
                let mut link = link_to(tracker, id, &saved, local.updated_at);
                // It may have left the list while it was sent.
                link.local_removed = self.db.library_entry(id).await?.is_none();
                self.db.tracker_link_upsert(&link).await?;
                Settled::Pushed
            }
            (SyncDecision::ApplyRemote(agreed), _) => {
                let Some(remote) = remote else {
                    return Ok(Settled::Nothing);
                };
                self.apply(id, entry.as_ref(), &agreed, remote).await?;
                Settled::Pulled
            }
            (SyncDecision::MergeBoth(agreed), _) => {
                let Some(remote) = remote else {
                    return Ok(Settled::Nothing);
                };
                let saved = self.push(&remote.media_id, &agreed, Some(remote)).await?;
                self.apply(id, entry.as_ref(), &agreed, &saved).await?;
                Settled::Merged
            }
            (SyncDecision::Conflict(kind), _) => {
                let local_json = serde_json::to_string(&local).unwrap_or_else(|_| "{}".into());
                let remote_json = remote.and_then(|entry| serde_json::to_string(entry).ok());
                let new = self
                    .db
                    .sync_conflict_upsert(
                        tracker,
                        id,
                        kind,
                        &local_json,
                        remote_json.as_deref(),
                        (self.now)(),
                    )
                    .await?;
                if new {
                    (self.tell)(Step::Conflict(id));
                }
                return Ok(Settled::Conflict);
            }
            _ => return Ok(Settled::Nothing),
        };
        self.db.sync_conflict_settled(tracker, id).await?;
        Ok(settled)
    }

    /// Sends what was agreed, and gives the entry as the tracker has it then.
    async fn push(
        &self,
        media_id: &str,
        agreed: &Agreed,
        remote: Option<&RemoteEntry>,
    ) -> Result<RemoteEntry, TrackerError> {
        let tracker = self.account.tracker;
        let patch = EntryPatch::toward(agreed, remote, tracker, self.sync_scores);
        // An entry cannot be put into a list that is not there.
        if let Some(names) = &patch.details.collections {
            let known = self.db.collections().await?;
            let there = |name: &&String| {
                known
                    .iter()
                    .any(|known| known.on_anilist && known.name == **name)
            };
            let missing: Vec<String> = names.iter().filter(|name| !there(name)).cloned().collect();
            if !missing.is_empty() {
                let lists = self.client.add_custom_lists(self.account, &missing).await?;
                let now = (self.now)();
                self.db.collections_on_anilist(&lists, now).await?;
            }
        }
        let saved = self.client.upsert(self.account, media_id, &patch).await?;
        Ok(self.told(&saved))
    }

    /// Takes what was agreed over in place of `had`, and links it with what the tracker holds.
    async fn apply(
        &self,
        id: AnilistId,
        had: Option<&LibraryEntry>,
        agreed: &Agreed,
        remote: &RemoteEntry,
    ) -> Result<(), TrackerError> {
        let now = (self.now)();
        let text = |text: &Option<String>| {
            text.clone()
                .map(|text| Some(text).filter(|text| !text.is_empty()))
        };
        let details = &agreed.details;
        let patch = LibraryPatch {
            status: Some(agreed.status),
            progress: Some(agreed.progress),
            score: self.sync_scores.then(|| agreed.score.map(u32::from)),
            started_on: text(&details.started_on),
            finished_on: text(&details.finished_on),
            rewatches: details.rewatches,
            notes: text(&details.notes),
            private: details.private,
            hidden_from_status_lists: details.hidden_from_status_lists,
            priority: details.priority,
            tags: details.tags.clone(),
            collections: details.collections.clone(),
        };
        let is_changed = self.db.change_library_entry(id, &patch, now).await?;
        if had.is_some_and(|had| had.progress > agreed.progress) {
            (self.tell)(Step::Lowered(id));
        }
        // The time that the entry has now. It is not read again: a change that the user made since
        // would count as one the tracker knows.
        let changed_at = match had {
            Some(had) if is_changed => now.max(had.updated_at + 1),
            Some(had) => had.updated_at,
            None => now,
        };
        let link = link_to(self.account.tracker, id, remote, changed_at);
        self.db.tracker_link_upsert(&link).await?;
        Ok(())
    }

    /// Deletes the entry of a show that left the list here. One that came back meanwhile is
    /// brought in step instead.
    pub async fn delete(&self, id: AnilistId) -> Result<(), TrackerError> {
        if self.db.library_entry(id).await?.is_some() {
            return self.settle_alone(id).await.map(drop);
        }
        let tracker = self.account.tracker;
        let link = self.db.tracker_link(tracker, id).await?;
        let Some(media_id) = media_id_of(self.db, tracker, id, link.as_ref(), None).await else {
            return Ok(());
        };
        let entry_id = match link.and_then(|link| link.remote_entry_id) {
            Some(entry_id) => Some(entry_id),
            None => match self.client.fetch_entry(self.account, &media_id).await? {
                Some(entry) => entry.entry_id,
                None => return Ok(self.db.tracker_link_delete(tracker, id).await?),
            },
        };
        self.client
            .delete(self.account, &media_id, entry_id.as_deref())
            .await?;
        Ok(self.db.tracker_link_delete(tracker, id).await?)
    }

    /// Settles a conflict the way the user chose. The show, when its entry here changed.
    pub async fn resolve(
        &self,
        conflict: &SyncConflictRow,
        choice: ConflictChoice,
    ) -> Result<Option<AnilistId>, TrackerError> {
        let result = self.resolve_by(conflict, choice).await;
        if let Err(error) = &result {
            self.note_auth_failure(error).await;
        }
        result
    }

    async fn resolve_by(
        &self,
        conflict: &SyncConflictRow,
        choice: ConflictChoice,
    ) -> Result<Option<AnilistId>, TrackerError> {
        let tracker = self.account.tracker;
        let id = conflict.anilist_id;
        let entry = self.db.library_entry(id).await?;
        let remote = conflict
            .remote_json
            .as_deref()
            .and_then(|raw| serde_json::from_str::<RemoteEntry>(raw).ok());
        let mut changed = None;
        match (choice, remote) {
            (ConflictChoice::Local, remote) => {
                if let Some(entry) = entry {
                    let link = self.db.tracker_link(tracker, id).await?;
                    let media_id =
                        media_id_of(self.db, tracker, id, link.as_ref(), remote.as_ref()).await;
                    let media_id = media_id.ok_or(TrackerError::NotOnService)?;
                    let local = self.snapshot(&entry);
                    let agreed = Agreed::from(&local);
                    let saved = self.push(&media_id, &agreed, remote.as_ref()).await?;
                    let link = link_to(tracker, id, &saved, local.updated_at);
                    self.db.tracker_link_upsert(&link).await?;
                }
            }
            (ConflictChoice::Remote, Some(remote)) => {
                let remote = self.told(&remote);
                let agreed = Agreed::from(&remote);
                self.apply(id, entry.as_ref(), &agreed, &remote).await?;
                changed = Some(id);
            }
            (ConflictChoice::Remote, None) if conflict.remote_json.is_none() => {
                // The entry is gone from the tracker, and so it goes here. What was watched
                // stays. The other trackers keep their entries, which must not bring it back.
                self.db.remove_from_library(id, false).await?;
                mark_removed_here(self.db, id).await?;
                self.db.tracker_link_delete(tracker, id).await?;
                changed = Some(id);
            }
            (ConflictChoice::Remote, None) => {}
        }
        self.db.sync_conflict_delete(conflict.id).await?;
        Ok(changed)
    }

    /// Notes on the account that it has to sign in again, when that is what `error` says.
    pub(crate) async fn note_auth_failure(&self, error: &TrackerError) {
        let status = match error {
            TrackerError::AuthExpired(_) => TrackerAccountStatus::NeedsAuth,
            TrackerError::ClientRevoked(_) => TrackerAccountStatus::ClientRevoked,
            _ => return,
        };
        let tracker = self.account.tracker;
        if let Err(error) = self.db.tracker_account_set_status(tracker, status).await {
            tracing::warn!(?tracker, %error, "the state of an account was not stored");
        }
    }
}

/// Whether nothing more can come of a sync after this.
fn ends_a_sync(error: &TrackerError) -> bool {
    matches!(
        error,
        TrackerError::AuthExpired(_)
            | TrackerError::ClientRevoked(_)
            | TrackerError::RateLimited { .. }
            | TrackerError::SecretStore(_)
            | TrackerError::Storage(_)
    )
}

/// Whether the entry of a show here says something that the tracker has not heard: false for a
/// show on no list, one the tracker does not know, and one that waits for the user.
pub async fn has_news(
    db: &Database,
    tracker: TrackerKind,
    id: AnilistId,
) -> Result<bool, TrackerError> {
    let Some(entry) = db.library_entry(id).await? else {
        return Ok(false);
    };
    let link = db.tracker_link(tracker, id).await?;
    if let Some(link) = link.as_ref().filter(|link| !link.local_removed)
        && entry.updated_at <= link.synced_local_updated_at
    {
        return Ok(false);
    }
    if media_id_of(db, tracker, id, link.as_ref(), None)
        .await
        .is_none()
    {
        return Ok(false);
    }
    let conflicts = db.sync_conflicts_list().await?;
    Ok(!conflicts.iter().any(|conflict| {
        (conflict.tracker, conflict.anilist_id) == (tracker, id)
            && conflict.created_at >= entry.updated_at
    }))
}

/// Has every account's sync leave a show alone that left the list here. A show without a link
/// gets one that says only this, and names no entry.
pub async fn mark_removed_here(db: &Database, id: AnilistId) -> Result<(), TrackerError> {
    for account in db.tracker_accounts_list().await? {
        let tracker = account.tracker;
        let link = match db.tracker_link(tracker, id).await? {
            Some(link) => TrackerLink {
                local_removed: true,
                ..link
            },
            None => TrackerLink {
                tracker,
                anilist_id: id,
                remote_media_id: media_id_of(db, tracker, id, None, None)
                    .await
                    .unwrap_or_default(),
                remote_entry_id: None,
                remote_status: String::new(),
                remote_progress: 0,
                remote_score: None,
                remote_details: None,
                synced_local_updated_at: 0,
                local_removed: true,
            },
        };
        db.tracker_link_upsert(&link).await?;
        // There is nothing left to choose between.
        db.sync_conflict_settled(tracker, id).await?;
    }
    Ok(())
}

/// Whether a link still says what both sides are.
fn is_current(link: &TrackerLink, local: &LocalEntrySnapshot, remote: &RemoteEntry) -> bool {
    !link.local_removed
        && local.updated_at <= link.synced_local_updated_at
        && link.remote_status == status_key(remote.status)
        && link.remote_progress == remote.progress
        && link.remote_score == remote.score
        && link.remote_details.as_ref() == Some(&remote.details)
}

async fn media_id_of(
    db: &Database,
    tracker: TrackerKind,
    id: AnilistId,
    prev: Option<&TrackerLink>,
    rem: Option<&RemoteEntry>,
) -> Option<String> {
    if let Some(r) = rem {
        return Some(r.media_id.clone());
    }
    // A link that only marks a removal names no entry.
    if let Some(l) = prev
        && !l.remote_media_id.is_empty()
    {
        return Some(l.remote_media_id.clone());
    }
    match tracker {
        TrackerKind::Anilist => Some(id.0.to_string()),
        TrackerKind::Mal => db
            .show(id)
            .await
            .ok()
            .flatten()
            .and_then(|s| s.data.mal_id)
            .map(|mal_id| mal_id.0.to_string()),
    }
}

/// The entries of a tracker's list by their AniList IDs.
struct Matched {
    entries: HashMap<AnilistId, RemoteEntry>,
    /// So many have none, or none that is known.
    unmatched: u32,
    /// AniList answered for all that had to be asked about.
    all_asked: bool,
}

/// Gives every entry of a list its AniList ID. MyAnimeList knows only its own IDs: those are
/// looked up in the links, then among the shows the database holds, and the rest are asked
/// of AniList. The entries AniList has no show for are counted, and nothing is done to them.
async fn by_anilist_id(
    db: &Database,
    lookup: &dyn MalIdLookup,
    links: &HashMap<AnilistId, TrackerLink>,
    remote_list: Vec<RemoteEntry>,
) -> Result<Matched, TrackerError> {
    let mut matched: HashMap<AnilistId, RemoteEntry> = HashMap::new();
    let mut unnamed = Vec::new();
    for entry in remote_list {
        match entry.anilist_id {
            Some(id) => {
                matched.insert(id, entry);
            }
            None => unnamed.push(entry),
        }
    }
    if unnamed.is_empty() {
        return Ok(Matched {
            entries: matched,
            unmatched: 0,
            all_asked: true,
        });
    }

    let linked: HashMap<&str, AnilistId> = links
        .values()
        .map(|link| (link.remote_media_id.as_str(), link.anilist_id))
        .collect();
    let stored = db.anilist_ids_by_mal_id().await?;
    let mut known: HashMap<MalId, AnilistId> = HashMap::new();
    let mut unknown = Vec::new();
    for entry in &unnamed {
        let Some(mal_id) = entry.mal_id else {
            continue;
        };
        match linked
            .get(entry.media_id.as_str())
            .or_else(|| stored.get(&mal_id))
        {
            Some(id) => {
                known.insert(mal_id, *id);
            }
            None => unknown.push(mal_id),
        }
    }
    let mut all_asked = true;
    if !unknown.is_empty() {
        // Without an answer the entries count as unmatched for this run: the next one asks
        // again, and nothing is written for a show that could not be named.
        match lookup.anilist_ids(&unknown).await {
            Ok(found) => known.extend(found),
            Err(err) => {
                all_asked = false;
                tracing::warn!(
                    %err,
                    count = unknown.len(),
                    "MyAnimeList IDs could not be looked up on AniList"
                );
            }
        }
    }

    let mut unmatched = 0;
    for mut entry in unnamed {
        let id = entry.mal_id.and_then(|mal_id| known.get(&mal_id).copied());
        match id {
            Some(id) if !matched.contains_key(&id) => {
                entry.anilist_id = Some(id);
                matched.insert(id, entry);
            }
            _ => unmatched += 1,
        }
    }
    Ok(Matched {
        entries: matched,
        unmatched,
        all_asked,
    })
}

/// The link that says `remote` is what the tracker holds for the entry here.
fn link_to(
    tracker: TrackerKind,
    anilist_id: AnilistId,
    remote: &RemoteEntry,
    synced_local_updated_at: i64,
) -> TrackerLink {
    TrackerLink {
        tracker,
        anilist_id,
        remote_media_id: remote.media_id.clone(),
        remote_entry_id: remote.entry_id.clone(),
        remote_status: status_key(remote.status).to_string(),
        remote_progress: remote.progress,
        remote_score: remote.score,
        remote_details: Some(remote.details.clone()),
        synced_local_updated_at,
        local_removed: false,
    }
}
