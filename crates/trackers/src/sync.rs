// SPDX-License-Identifier: GPL-3.0-or-later

//! Status/score conversion tables and two-way sync reconciliation rules
//! (docs/08-metadata-and-trackers.md, Status and score mapping & Sync).

use std::collections::BTreeSet;

use moonreel_storage::{
    EntryDetails, LibraryEntry, LibraryStatus, SyncConflictKind, TrackerKind, TrackerLink,
};
use serde::{Deserialize, Serialize};

use crate::{Change, EntryPatch, RemoteEntry};

/// The entry of a show here, as far as one tracker is concerned with it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LocalEntrySnapshot {
    pub status: LibraryStatus,
    pub progress: u32,
    pub score: Option<u8>,
    #[serde(flatten)]
    pub details: EntryDetails,
    pub updated_at: i64,
}

impl LocalEntrySnapshot {
    /// Leaves out what the tracker has no place for, and notes that are not to be sent.
    pub fn of(entry: &LibraryEntry, tracker: TrackerKind, sync_notes: bool) -> Self {
        let on_anilist = tracker == TrackerKind::Anilist;
        Self {
            status: entry.status,
            progress: entry.progress,
            score: entry.score.and_then(|score| u8::try_from(score).ok()),
            details: EntryDetails {
                started_on: Some(entry.started_on.clone().unwrap_or_default()),
                finished_on: Some(entry.finished_on.clone().unwrap_or_default()),
                rewatches: Some(entry.rewatches),
                notes: sync_notes.then(|| entry.notes.clone().unwrap_or_default()),
                private: on_anilist.then_some(entry.private),
                hidden_from_status_lists: on_anilist.then_some(entry.hidden_from_status_lists),
                priority: Some(entry.priority),
                tags: (!on_anilist).then(|| entry.tags.clone()),
                collections: on_anilist.then(|| entry.collections.clone()),
                advanced_scores: None,
            },
            updated_at: entry.updated_at,
        }
    }
}

/// What an entry is to say on both sides. A detail that is None stays as each side has it.
#[derive(Debug, Clone, PartialEq)]
pub struct Agreed {
    pub status: LibraryStatus,
    pub progress: u32,
    pub score: Option<u8>,
    pub details: EntryDetails,
}

impl From<&LocalEntrySnapshot> for Agreed {
    fn from(entry: &LocalEntrySnapshot) -> Self {
        Self {
            status: entry.status,
            progress: entry.progress,
            score: entry.score,
            details: entry.details.clone(),
        }
    }
}

impl From<&RemoteEntry> for Agreed {
    fn from(entry: &RemoteEntry) -> Self {
        Self {
            status: entry.status,
            progress: entry.progress,
            score: entry.score,
            details: entry.details.clone(),
        }
    }
}

/// Normalized result of reconciling one show between Moonreel and a tracker.
#[derive(Debug, Clone, PartialEq)]
pub enum SyncDecision {
    /// Both sides match, or the show was removed here and is to stay away.
    Noop,
    /// Only the tracker has something to take over.
    PushLocal(Agreed),
    /// Only the library here has.
    ApplyRemote(Agreed),
    /// Both have.
    MergeBoth(Agreed),
    /// Cannot merge safely without risking data loss; record a conflict for the user.
    Conflict(SyncConflictKind),
}

// --- Status mapping ---

pub fn status_key(status: LibraryStatus) -> &'static str {
    match status {
        LibraryStatus::Watching => "watching",
        LibraryStatus::Rewatching => "rewatching",
        LibraryStatus::Planning => "planning",
        LibraryStatus::Completed => "completed",
        LibraryStatus::Paused => "paused",
        LibraryStatus::Dropped => "dropped",
    }
}

pub fn to_anilist_status(status: LibraryStatus) -> &'static str {
    match status {
        LibraryStatus::Watching => "CURRENT",
        LibraryStatus::Rewatching => "REPEATING",
        LibraryStatus::Planning => "PLANNING",
        LibraryStatus::Completed => "COMPLETED",
        LibraryStatus::Paused => "PAUSED",
        LibraryStatus::Dropped => "DROPPED",
    }
}

pub fn from_anilist_status(raw: &str) -> LibraryStatus {
    match raw {
        "REPEATING" => LibraryStatus::Rewatching,
        "CURRENT" => LibraryStatus::Watching,
        "COMPLETED" => LibraryStatus::Completed,
        "PAUSED" => LibraryStatus::Paused,
        "DROPPED" => LibraryStatus::Dropped,
        _ => LibraryStatus::Planning,
    }
}

/// MyAnimeList says with a flag beside the status that a show is watched again.
pub fn to_mal_status(status: LibraryStatus) -> &'static str {
    match status {
        LibraryStatus::Watching | LibraryStatus::Rewatching => "watching",
        LibraryStatus::Planning => "plan_to_watch",
        LibraryStatus::Completed => "completed",
        LibraryStatus::Paused => "on_hold",
        LibraryStatus::Dropped => "dropped",
    }
}

pub fn from_mal_status(raw: &str, rewatching: bool) -> LibraryStatus {
    match raw {
        _ if rewatching => LibraryStatus::Rewatching,
        "watching" => LibraryStatus::Watching,
        "completed" => LibraryStatus::Completed,
        "on_hold" => LibraryStatus::Paused,
        "dropped" => LibraryStatus::Dropped,
        _ => LibraryStatus::Planning,
    }
}

// --- Score mapping ---

/// Converts Moonreel's 0..=100 score to MAL's 0..=10 integer (`0` = unscored).
pub fn score_to_mal(score: Option<u8>) -> u8 {
    match score {
        None | Some(0) => 0,
        Some(v) => ((u16::from(v) + 5) / 10).min(10) as u8,
    }
}

/// Converts MAL's 0..=10 integer back to Moonreel's 0..=100 scale (`0` = unscored).
pub fn score_from_mal(score: u8) -> Option<u8> {
    if score == 0 {
        None
    } else {
        Some(score.min(10) * 10)
    }
}

/// True when a MAL round-tripped score is within rounding error of the stored local score.
pub fn score_matches(tracker: TrackerKind, local: Option<u8>, remote: Option<u8>) -> bool {
    match tracker {
        TrackerKind::Anilist => local == remote,
        TrackerKind::Mal => match (local, remote) {
            (None, None) => true,
            (Some(l), Some(r)) => score_to_mal(Some(l)) == score_to_mal(Some(r)),
            _ => false,
        },
    }
}

// --- Two-way reconciliation ---

/// Evaluates the exact sync table in docs/08-metadata-and-trackers.md for one show.
pub fn reconcile_entry(
    tracker: TrackerKind,
    local: Option<&LocalEntrySnapshot>,
    remote: Option<&RemoteEntry>,
    link: Option<&TrackerLink>,
) -> SyncDecision {
    reconcile_entry_with_options(tracker, local, remote, link, true)
}

/// Evaluates the sync table, optionally ignoring score differences when `sync_scores` is false.
pub fn reconcile_entry_with_options(
    tracker: TrackerKind,
    local: Option<&LocalEntrySnapshot>,
    remote: Option<&RemoteEntry>,
    link: Option<&TrackerLink>,
    sync_scores: bool,
) -> SyncDecision {
    // The show was removed here and kept on the tracker: it stays away. Once it is on the
    // list here again, the two entries are merged as if they had never been linked.
    let link = match link {
        Some(removed) if removed.local_removed => {
            if local.is_none() {
                return SyncDecision::Noop;
            }
            None
        }
        other => other,
    };

    match (local, remote, link) {
        (None, None, _) => SyncDecision::Noop,
        (Some(local), None, None) => SyncDecision::PushLocal(local.into()),
        (None, Some(remote), _) => SyncDecision::ApplyRemote(remote.into()),
        (Some(_), None, Some(_)) => SyncDecision::Conflict(SyncConflictKind::RemoteDeleted),
        (Some(local), Some(remote), link) => {
            let sides = Sides {
                tracker,
                local,
                remote,
                link,
                sync_scores,
            };
            sides.decide()
        }
    }
}

/// The two sides differ in a way that only the user can settle.
struct Diverged;

/// What to do with a value that both sides changed, or that nobody compared before. The last
/// argument says whether it is the first comparison.
type Both<T> = fn(&T, &T, bool) -> Result<T, Diverged>;

/// A show that has an entry on both sides.
struct Sides<'a> {
    tracker: TrackerKind,
    local: &'a LocalEntrySnapshot,
    remote: &'a RemoteEntry,
    link: Option<&'a TrackerLink>,
    sync_scores: bool,
}

impl Sides<'_> {
    fn decide(&self) -> SyncDecision {
        let Ok(agreed) = self.merge() else {
            return SyncDecision::Conflict(SyncConflictKind::Diverged);
        };
        let push = EntryPatch::toward(&agreed, Some(self.remote), self.tracker, self.sync_scores);
        // What a tracker did not take over is not sent to it again and again.
        let there = (self.is_news() || self.is_unknown()) && push.changes(self.remote);
        let here = agreed != Agreed::from(self.local);
        match (here, there) {
            (false, false) => SyncDecision::Noop,
            (false, true) => SyncDecision::PushLocal(agreed),
            (true, false) => SyncDecision::ApplyRemote(agreed),
            (true, true) => SyncDecision::MergeBoth(agreed),
        }
    }

    /// Whether the entry here was changed since the two sides agreed.
    fn is_news(&self) -> bool {
        self.link
            .is_none_or(|link| self.local.updated_at > link.synced_local_updated_at)
    }

    fn base(&self) -> Option<&EntryDetails> {
        self.link?.remote_details.as_ref()
    }

    /// Whether something is compared for the first time.
    fn is_unknown(&self) -> bool {
        let first = EntryDetails::default();
        let base = self.base().unwrap_or(&first);
        let local = &self.local.details;
        base.started_on.is_none()
            || (local.notes.is_some() && base.notes.is_none())
            || (local.tags.is_some() && base.tags.is_none())
            || (local.collections.is_some() && base.collections.is_none())
    }

    /// Follows the side that changed a value. Status and progress are one value, since either
    /// says little without the other.
    fn merge(&self) -> Result<Agreed, Diverged> {
        let (local, remote) = (self.local, self.remote);
        // Before Moonreel knew of rewatching it kept such a show as one that is watched.
        let was_watching = self.link.is_some() && self.base().is_none();
        let status = match (local.status, remote.status) {
            (LibraryStatus::Watching, LibraryStatus::Rewatching) if was_watching => remote.status,
            (status, _) => status,
        };
        let here = (status, local.progress);
        let there = (remote.status, remote.progress);
        let is_base = |(status, progress)| {
            self.link.is_some_and(|link| {
                link.remote_status == status_key(status) && link.remote_progress == progress
            })
        };
        let (status, progress) = if here == there || is_base(there) {
            here
        } else if !self.is_news() || is_base(here) {
            there
        } else {
            further(here, there)?
        };

        let same = |one: Option<u8>, other| score_matches(self.tracker, one, other);
        let score = if !self.sync_scores || same(local.score, remote.score) {
            local.score
        } else {
            match self.link {
                Some(link) if same(remote.score, link.remote_score) => local.score,
                Some(link) if !self.is_news() || same(local.score, link.remote_score) => {
                    remote.score
                }
                _ => match (local.score, remote.score) {
                    (Some(_), Some(_)) => return Err(Diverged),
                    (one, other) => one.or(other),
                },
            }
        };

        Ok(Agreed {
            status,
            progress,
            score,
            details: EntryDetails {
                started_on: self.detail(|of| &of.started_on, earlier)?,
                finished_on: self.detail(|of| &of.finished_on, earlier)?,
                rewatches: self.detail(|of| &of.rewatches, |one, other, _| Ok(*one.max(other)))?,
                notes: self.detail(|of| &of.notes, |one, other, first| whole(one, other, first))?,
                private: self.detail(|of| &of.private, |one, other, _| Ok(*one || *other))?,
                hidden_from_status_lists: self.detail(
                    |of| &of.hidden_from_status_lists,
                    |one, other, _| Ok(*one || *other),
                )?,
                priority: self.detail(|of| &of.priority, |one, other, _| Ok(*one.max(other)))?,
                tags: self.names(|of| &of.tags),
                collections: self.names(|of| &of.collections),
                advanced_scores: None,
            },
        })
    }

    fn detail<T: Clone + PartialEq>(
        &self,
        of: fn(&EntryDetails) -> &Option<T>,
        both: Both<T>,
    ) -> Result<Option<T>, Diverged> {
        let here = of(&self.local.details);
        let (Some(one), Some(other)) = (here, of(&self.remote.details)) else {
            return Ok(here.clone());
        };
        let base = self.base().and_then(|base| of(base).as_ref());
        Ok(Some(if one == other || base == Some(other) {
            one.clone()
        } else if base.is_some() && (!self.is_news() || base == Some(one)) {
            other.clone()
        } else {
            both(one, other, base.is_none())?
        }))
    }

    /// Names are added and taken away one by one, so both sides can have changed them.
    fn names(&self, of: fn(&EntryDetails) -> &Option<Vec<String>>) -> Option<Vec<String>> {
        let here = of(&self.local.details);
        let (Some(one), Some(other)) = (here, of(&self.remote.details)) else {
            return here.clone();
        };
        let base = self.base().and_then(|base| of(base).as_deref());
        let base = base.unwrap_or_default();
        let gone_there = |name: &&String| base.contains(name) && !other.contains(name);
        let gone_here = |name: &&String| base.contains(name) && !one.contains(name);
        let kept = one.iter().filter(|name| !gone_there(name));
        let came = other.iter().filter(|name| !gone_here(name));
        let names: BTreeSet<&String> = kept.chain(came).collect();
        Some(names.into_iter().cloned().collect())
    }
}

/// The side with more episodes. At the same count two statuses say different things.
fn further(
    here: (LibraryStatus, u32),
    there: (LibraryStatus, u32),
) -> Result<(LibraryStatus, u32), Diverged> {
    match here.1.cmp(&there.1) {
        std::cmp::Ordering::Greater => Ok(here),
        std::cmp::Ordering::Less => Ok(there),
        std::cmp::Ordering::Equal => Err(Diverged),
    }
}

/// At the first comparison the earlier of two dates: they were written by two programs on
/// their own, and the later one came with something that happened again.
fn earlier(one: &String, other: &String, first: bool) -> Result<String, Diverged> {
    match (one.as_str(), other.as_str()) {
        ("", _) if first => Ok(other.clone()),
        (_, "") if first => Ok(one.clone()),
        _ if first => Ok(one.min(other).clone()),
        _ => Err(Diverged),
    }
}

/// The text that holds the other one.
fn whole(one: &str, other: &str, first: bool) -> Result<String, Diverged> {
    if !first && (one.is_empty() || other.is_empty()) {
        Err(Diverged)
    } else if one.contains(other) {
        Ok(one.to_owned())
    } else if other.contains(one) {
        Ok(other.to_owned())
    } else {
        Err(Diverged)
    }
}

impl EntryPatch {
    /// What has to be sent so that the tracker says what was agreed.
    pub fn toward(
        agreed: &Agreed,
        remote: Option<&RemoteEntry>,
        tracker: TrackerKind,
        sync_scores: bool,
    ) -> Self {
        /// None where the tracker says it already, or would say it of a new entry.
        fn news<T: Clone + PartialEq + Default>(
            wanted: &Option<T>,
            remote: Option<&Option<T>>,
        ) -> Option<T> {
            let there = match remote {
                Some(there) => there.clone()?,
                None => T::default(),
            };
            wanted.clone().filter(|wanted| *wanted != there)
        }
        let there = remote.map(|remote| &remote.details);
        let wanted = &agreed.details;
        let has_score = remote.and_then(|remote| remote.score);
        Self {
            status: agreed.status,
            progress: agreed.progress,
            score: if sync_scores && !score_matches(tracker, agreed.score, has_score) {
                Change::Set(agreed.score)
            } else {
                Change::Keep
            },
            details: EntryDetails {
                started_on: news(&wanted.started_on, there.map(|of| &of.started_on)),
                finished_on: news(&wanted.finished_on, there.map(|of| &of.finished_on)),
                rewatches: news(&wanted.rewatches, there.map(|of| &of.rewatches)),
                notes: news(&wanted.notes, there.map(|of| &of.notes)),
                private: news(&wanted.private, there.map(|of| &of.private)),
                hidden_from_status_lists: news(
                    &wanted.hidden_from_status_lists,
                    there.map(|of| &of.hidden_from_status_lists),
                ),
                priority: news(&wanted.priority, there.map(|of| &of.priority)),
                tags: news(&wanted.tags, there.map(|of| &of.tags)),
                collections: news(&wanted.collections, there.map(|of| &of.collections)),
                advanced_scores: None,
            },
        }
    }

    /// Whether the entry on the tracker becomes another one with it.
    pub fn changes(&self, remote: &RemoteEntry) -> bool {
        (self.status, self.progress) != (remote.status, remote.progress)
            || self.score != Change::Keep
            || self.details != EntryDetails::default()
    }
}
