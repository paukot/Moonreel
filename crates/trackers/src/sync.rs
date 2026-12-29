// SPDX-License-Identifier: GPL-3.0-or-later

//! Status/score conversion tables and two-way sync reconciliation rules
//! (docs/08-metadata-and-trackers.md, Status and score mapping & Sync).

use moonreel_storage::{LibraryStatus, SyncConflictKind, TrackerKind, TrackerLink};
use serde::{Deserialize, Serialize};

use crate::RemoteEntry;

/// Local snapshot of a show's watchlist entry for reconciliation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalEntrySnapshot {
    pub status: LibraryStatus,
    pub progress: u32,
    pub score: Option<u8>,
    /// Missing from a conflict that was stored before the count was read.
    #[serde(default)]
    pub rewatches: u32,
    pub updated_at: i64,
}

/// Normalized result of reconciling one show between Moonreel and a tracker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SyncDecision {
    /// Both sides match, or the show was removed here and is to stay away.
    Noop,
    /// Push local entry to remote tracker.
    PushLocal,
    /// Apply remote entry to local library.
    ApplyRemote,
    /// Safe merge succeeded: apply merged values to both local and remote.
    MergeBoth {
        status: LibraryStatus,
        progress: u32,
        score: Option<u8>,
    },
    /// Cannot merge safely without risking data loss; record a conflict for the user.
    Conflict(SyncConflictKind),
}

// --- Status mapping ---

pub fn status_key(status: LibraryStatus) -> &'static str {
    match status {
        LibraryStatus::Watching => "watching",
        LibraryStatus::Planning => "planning",
        LibraryStatus::Completed => "completed",
        LibraryStatus::Paused => "paused",
        LibraryStatus::Dropped => "dropped",
    }
}

pub fn to_anilist_status(status: LibraryStatus, rewatching: bool) -> &'static str {
    if rewatching && status == LibraryStatus::Watching {
        return "REPEATING";
    }
    match status {
        LibraryStatus::Watching => "CURRENT",
        LibraryStatus::Planning => "PLANNING",
        LibraryStatus::Completed => "COMPLETED",
        LibraryStatus::Paused => "PAUSED",
        LibraryStatus::Dropped => "DROPPED",
    }
}

pub fn from_anilist_status(raw: &str) -> (LibraryStatus, bool) {
    match raw {
        "REPEATING" => (LibraryStatus::Watching, true),
        "CURRENT" => (LibraryStatus::Watching, false),
        "PLANNING" => (LibraryStatus::Planning, false),
        "COMPLETED" => (LibraryStatus::Completed, false),
        "PAUSED" => (LibraryStatus::Paused, false),
        "DROPPED" => (LibraryStatus::Dropped, false),
        _ => (LibraryStatus::Planning, false),
    }
}

pub fn to_mal_status(status: LibraryStatus) -> &'static str {
    match status {
        LibraryStatus::Watching => "watching",
        LibraryStatus::Planning => "plan_to_watch",
        LibraryStatus::Completed => "completed",
        LibraryStatus::Paused => "on_hold",
        LibraryStatus::Dropped => "dropped",
    }
}

pub fn from_mal_status(raw: &str) -> LibraryStatus {
    match raw {
        "watching" => LibraryStatus::Watching,
        "plan_to_watch" => LibraryStatus::Planning,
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
        (Some(_), None, None) => SyncDecision::PushLocal,
        (None, Some(_), None) => SyncDecision::ApplyRemote,
        (Some(_), None, Some(_)) => SyncDecision::Conflict(SyncConflictKind::RemoteDeleted),
        (None, Some(_), Some(_)) => SyncDecision::ApplyRemote,
        (Some(loc), Some(rem), None) => safe_merge_or_conflict(tracker, loc, rem, sync_scores),
        (Some(loc), Some(rem), Some(prev)) => {
            let local_changed = loc.updated_at > prev.synced_local_updated_at;
            let score_changed =
                sync_scores && !score_matches(tracker, prev.remote_score, rem.score);
            let remote_changed = status_key(rem.status) != prev.remote_status
                || rem.progress != prev.remote_progress
                || score_changed;

            match (local_changed, remote_changed) {
                (false, false) => SyncDecision::Noop,
                (true, false) => SyncDecision::PushLocal,
                (false, true) => SyncDecision::ApplyRemote,
                (true, true) => safe_merge_or_conflict(tracker, loc, rem, sync_scores),
            }
        }
    }
}

/// Safe merge rule (docs/08):
/// - `progress = max(local, remote)`
/// - `status` = side with strictly higher progress; equal progress + different status -> conflict
/// - `score` = whichever side has one; two different scores -> conflict (when `sync_scores` is true)
fn safe_merge_or_conflict(
    tracker: TrackerKind,
    local: &LocalEntrySnapshot,
    remote: &RemoteEntry,
    sync_scores: bool,
) -> SyncDecision {
    let status = if local.progress > remote.progress {
        local.status
    } else if remote.progress > local.progress {
        remote.status
    } else if local.status == remote.status {
        local.status
    } else {
        return SyncDecision::Conflict(SyncConflictKind::Diverged);
    };

    let score = if !sync_scores {
        local.score
    } else {
        match (local.score, remote.score) {
            (None, None) => None,
            (Some(s), None) | (None, Some(s)) => Some(s),
            (Some(l), Some(r)) if score_matches(tracker, Some(l), Some(r)) => Some(l),
            (Some(_), Some(_)) => return SyncDecision::Conflict(SyncConflictKind::Diverged),
        }
    };

    let progress = local.progress.max(remote.progress);
    let score_unchanged =
        !sync_scores || (score == local.score && score_matches(tracker, score, remote.score));
    if progress == local.progress
        && status == local.status
        && progress == remote.progress
        && status == remote.status
        && score_unchanged
    {
        return SyncDecision::Noop;
    }

    SyncDecision::MergeBoth {
        status,
        progress,
        score,
    }
}
