// SPDX-License-Identifier: GPL-3.0-or-later

//! Two-way tracker synchronization, background watch push, and conflict resolution orchestration
//! (docs/08-metadata-and-trackers.md, Sync). Lives in `crates/trackers` per G51.

use std::collections::HashMap;

use moonreel_common::ids::{AnilistId, EpisodeNumber, MalId};
use moonreel_common::time::unix_now;
use moonreel_storage::{
    Database, LibraryEntry, LibraryPatch, LibraryRules, LibraryStatus, TrackerAccount,
    TrackerAccountStatus, TrackerKind, TrackerLink,
};

use crate::sync::{
    LocalEntrySnapshot, SyncDecision, reconcile_entry_with_options, score_matches, status_key,
};
use crate::{
    Change, ConflictChoice, EntryPatch, MalIdLookup, RemoteEntry, SyncReport, Tracker, TrackerError,
};

/// Runs a full two-way sync for one connected tracker. `lookup` is asked for the AniList IDs
/// of the entries that MyAnimeList names and the database does not know.
pub async fn sync_tracker(
    db: &Database,
    client: &dyn Tracker,
    lookup: &dyn MalIdLookup,
    tracker: TrackerKind,
    rules: LibraryRules,
    sync_scores: bool,
) -> Result<SyncReport, TrackerError> {
    let Some(account) = db.tracker_account_get(tracker).await? else {
        return Err(TrackerError::AuthExpired("tracker is not connected".into()));
    };
    let remote_list = match client.fetch_list(&account).await {
        Ok(list) => list,
        Err(TrackerError::AuthExpired(msg)) => {
            let _ = db
                .tracker_account_set_status(tracker, TrackerAccountStatus::NeedsAuth)
                .await;
            return Err(TrackerError::AuthExpired(msg));
        }
        Err(TrackerError::ClientRevoked(msg)) => {
            let _ = db
                .tracker_account_set_status(tracker, TrackerAccountStatus::ClientRevoked)
                .await;
            return Err(TrackerError::ClientRevoked(msg));
        }
        Err(err) => return Err(err),
    };

    let links = db.tracker_links_list(tracker).await?;
    let link_map: HashMap<AnilistId, TrackerLink> =
        links.into_iter().map(|l| (l.anilist_id, l)).collect();

    let mut local_map: HashMap<AnilistId, LocalEntrySnapshot> = HashMap::new();
    for status in [
        LibraryStatus::Watching,
        LibraryStatus::Planning,
        LibraryStatus::Completed,
        LibraryStatus::Paused,
        LibraryStatus::Dropped,
    ] {
        let rows = db.library_list(status).await?;
        for item in rows.entries {
            local_map.insert(item.anilist_id, snapshot(&item.entry));
        }
    }

    let (remote_map, unmatched) = by_anilist_id(db, lookup, &link_map, remote_list).await?;

    let mut all_ids: Vec<AnilistId> = local_map
        .keys()
        .chain(remote_map.keys())
        .chain(link_map.keys())
        .copied()
        .collect();
    all_ids.sort_unstable();
    all_ids.dedup();

    let now = unix_now();
    let mut report = SyncReport {
        tracker: Some(tracker),
        unmatched,
        ..SyncReport::default()
    };

    for id in all_ids {
        let loc = local_map.get(&id);
        let rem = remote_map.get(&id);
        let prev = link_map.get(&id);

        match reconcile_entry_with_options(tracker, loc, rem, prev, sync_scores) {
            SyncDecision::Noop => {}
            SyncDecision::PushLocal => {
                if let Some(local_snap) = loc {
                    let Some(media_id) = resolve_remote_media_id(db, tracker, id, prev, rem).await
                    else {
                        continue;
                    };
                    let patch = EntryPatch {
                        status: local_snap.status,
                        progress: local_snap.progress,
                        score: score_to_push(local_snap.score, sync_scores),
                        started_on: None,
                        finished_on: None,
                        rewatches: rewatches_to_push(local_snap.rewatches, rem),
                        rewatching: rem.is_some_and(|r| r.rewatching),
                    };
                    match client.upsert(&account, &media_id, &patch).await {
                        Ok(saved) => {
                            db.tracker_link_upsert(&TrackerLink {
                                tracker,
                                anilist_id: id,
                                remote_media_id: saved.media_id,
                                remote_entry_id: saved.entry_id,
                                remote_status: status_key(saved.status).to_string(),
                                remote_progress: saved.progress,
                                remote_score: saved.score,
                                synced_local_updated_at: local_snap.updated_at,
                                local_removed: false,
                            })
                            .await?;
                            report.pushed += 1;
                        }
                        Err(TrackerError::AuthExpired(detail)) => {
                            let _ = db
                                .tracker_account_set_status(
                                    tracker,
                                    TrackerAccountStatus::NeedsAuth,
                                )
                                .await;
                            return Err(TrackerError::AuthExpired(detail));
                        }
                        Err(TrackerError::ClientRevoked(detail)) => {
                            let _ = db
                                .tracker_account_set_status(
                                    tracker,
                                    TrackerAccountStatus::ClientRevoked,
                                )
                                .await;
                            return Err(TrackerError::ClientRevoked(detail));
                        }
                        Err(err) => {
                            tracing::warn!(
                                tracker = ?tracker,
                                anilist_id = id.0,
                                %err,
                                "tracker push failed during sync"
                            );
                        }
                    }
                }
            }
            SyncDecision::ApplyRemote => {
                if let Some(remote_entry) = rem {
                    apply_remote_to_local(db, id, remote_entry, rules, sync_scores, now).await?;
                    db.tracker_link_upsert(&TrackerLink {
                        tracker,
                        anilist_id: id,
                        remote_media_id: remote_entry.media_id.clone(),
                        remote_entry_id: remote_entry.entry_id.clone(),
                        remote_status: status_key(remote_entry.status).to_string(),
                        remote_progress: remote_entry.progress,
                        remote_score: remote_entry.score,
                        synced_local_updated_at: now,
                        local_removed: false,
                    })
                    .await?;
                    report.pulled += 1;
                }
            }
            SyncDecision::MergeBoth {
                status,
                progress,
                score,
            } => {
                let Some(media_id) = resolve_remote_media_id(db, tracker, id, prev, rem).await
                else {
                    continue;
                };
                let patch = EntryPatch {
                    status,
                    progress,
                    // A merged score is one that either side has: it takes none away.
                    score: score_to_push(score, sync_scores),
                    started_on: None,
                    finished_on: None,
                    rewatches: rewatches_to_push(loc.map_or(0, |l| l.rewatches), rem),
                    rewatching: rem.is_some_and(|r| r.rewatching),
                };
                match client.upsert(&account, &media_id, &patch).await {
                    Ok(saved) => {
                        apply_remote_to_local(db, id, &saved, rules, sync_scores, now).await?;
                        db.tracker_link_upsert(&TrackerLink {
                            tracker,
                            anilist_id: id,
                            remote_media_id: saved.media_id,
                            remote_entry_id: saved.entry_id,
                            remote_status: status_key(saved.status).to_string(),
                            remote_progress: saved.progress,
                            remote_score: saved.score,
                            synced_local_updated_at: now,
                            local_removed: false,
                        })
                        .await?;
                        report.merged += 1;
                    }
                    Err(TrackerError::AuthExpired(detail)) => {
                        let _ = db
                            .tracker_account_set_status(tracker, TrackerAccountStatus::NeedsAuth)
                            .await;
                        return Err(TrackerError::AuthExpired(detail));
                    }
                    Err(TrackerError::ClientRevoked(detail)) => {
                        let _ = db
                            .tracker_account_set_status(
                                tracker,
                                TrackerAccountStatus::ClientRevoked,
                            )
                            .await;
                        return Err(TrackerError::ClientRevoked(detail));
                    }
                    Err(err) => {
                        tracing::warn!(
                            tracker = ?tracker,
                            anilist_id = id.0,
                            %err,
                            "tracker merge upsert failed during sync"
                        );
                    }
                }
            }
            SyncDecision::Conflict(kind) => {
                let local_json = serde_json::to_string(&loc).unwrap_or_else(|_| "{}".into());
                let remote_json = rem.and_then(|r| serde_json::to_string(r).ok());
                db.sync_conflict_upsert(
                    tracker,
                    id,
                    kind,
                    &local_json,
                    remote_json.as_deref(),
                    now,
                )
                .await?;
                report.conflicts += 1;
            }
        }
    }

    db.tracker_account_mark_synced(tracker, now).await?;
    Ok(report)
}

/// Pushes a show's entry to one connected tracker after something was watched. The entry on
/// the tracker is read first: nothing is sent when it is further on, when both sides changed
/// in a way only a full sync can settle, or when there is nothing new to send.
pub async fn push_show_to_tracker(
    db: &Database,
    client: &dyn Tracker,
    account: &TrackerAccount,
    anilist_id: AnilistId,
    sync_scores: bool,
) {
    if let Err(err) = push_show(db, client, account, anilist_id, sync_scores).await {
        note_auth_failure(db, account.tracker, &err).await;
        tracing::warn!(tracker = ?account.tracker, %err, "background tracker push failed");
    }
}

async fn push_show(
    db: &Database,
    client: &dyn Tracker,
    account: &TrackerAccount,
    anilist_id: AnilistId,
    sync_scores: bool,
) -> Result<(), TrackerError> {
    let tracker = account.tracker;
    let Some(entry) = db.library_entry(anilist_id).await? else {
        return Ok(());
    };
    let local = snapshot(&entry);
    let link = link_of(db, tracker, anilist_id).await?;
    // Most calls follow a saved position, which changes nothing a tracker holds: those end
    // here, without a request.
    if let Some(link) = link.as_ref().filter(|link| !link.local_removed)
        && (local.updated_at <= link.synced_local_updated_at
            || same_as_synced(tracker, &local, link, sync_scores))
    {
        return Ok(());
    }
    let Some(media_id) =
        resolve_remote_media_id(db, tracker, anilist_id, link.as_ref(), None).await
    else {
        return Ok(());
    };
    let remote = client.fetch_entry(account, &media_id).await?;
    if remote.as_ref().is_some_and(|r| r.progress > local.progress) {
        return Ok(());
    }

    let decision = reconcile_entry_with_options(
        tracker,
        Some(&local),
        remote.as_ref(),
        link.as_ref(),
        sync_scores,
    );
    let score = match decision {
        SyncDecision::PushLocal => score_to_push(local.score, sync_scores),
        // The status and progress here stand, and the score is the tracker's to keep.
        SyncDecision::MergeBoth {
            status, progress, ..
        } if status == local.status && progress == local.progress => Change::Keep,
        SyncDecision::Noop => {
            if let (None, Some(remote)) = (&link, &remote) {
                db.tracker_link_upsert(&link_to(tracker, anilist_id, remote, entry.updated_at))
                    .await?;
            }
            return Ok(());
        }
        _ => return Ok(()),
    };
    let patch = EntryPatch {
        status: local.status,
        progress: local.progress,
        score,
        started_on: None,
        finished_on: None,
        rewatches: rewatches_to_push(local.rewatches, remote.as_ref()),
        rewatching: remote.as_ref().is_some_and(|r| r.rewatching),
    };
    let saved = client.upsert(account, &media_id, &patch).await?;
    let mut synced = link_to(tracker, anilist_id, &saved, entry.updated_at);
    if score == Change::Keep {
        // The score was not compared. The link keeps the last one both sides agreed on, so
        // that the next full sync still sees a score that changed on the tracker.
        synced.remote_score = match &link {
            Some(link) if !link.local_removed => link.remote_score,
            _ => local.score,
        };
    }
    db.tracker_link_upsert(&synced).await?;
    Ok(())
}

/// Takes a show that left the list here out of one tracker's sync. With `delete_remote` its
/// entry on the tracker is deleted too. Otherwise, and when the deletion fails, the link is
/// marked, so that a sync neither brings the show back nor touches the entry on the tracker.
pub async fn remove_show_from_tracker(
    db: &Database,
    client: &dyn Tracker,
    account: &TrackerAccount,
    anilist_id: AnilistId,
    delete_remote: bool,
) -> Result<(), TrackerError> {
    let tracker = account.tracker;
    let link = link_of(db, tracker, anilist_id).await?;
    if !delete_remote {
        return mark_removed_here(db, tracker, anilist_id, link).await;
    }
    match delete_remote_entry(db, client, account, anilist_id, link.as_ref()).await {
        Ok(()) => {
            db.tracker_link_delete(tracker, anilist_id).await?;
            Ok(())
        }
        Err(err) => {
            note_auth_failure(db, tracker, &err).await;
            mark_removed_here(db, tracker, anilist_id, link).await?;
            Err(err)
        }
    }
}

async fn delete_remote_entry(
    db: &Database,
    client: &dyn Tracker,
    account: &TrackerAccount,
    anilist_id: AnilistId,
    link: Option<&TrackerLink>,
) -> Result<(), TrackerError> {
    let Some(media_id) = resolve_remote_media_id(db, account.tracker, anilist_id, link, None).await
    else {
        return Ok(());
    };
    let entry_id = match link.and_then(|link| link.remote_entry_id.clone()) {
        Some(entry_id) => Some(entry_id),
        None => match client.fetch_entry(account, &media_id).await? {
            Some(entry) => entry.entry_id,
            None => return Ok(()),
        },
    };
    client.delete(account, &media_id, entry_id.as_deref()).await
}

/// Marks the link of a show as removed here. A show without a link gets one that says only
/// this, and names no entry.
async fn mark_removed_here(
    db: &Database,
    tracker: TrackerKind,
    anilist_id: AnilistId,
    link: Option<TrackerLink>,
) -> Result<(), TrackerError> {
    let link = match link {
        Some(link) => TrackerLink {
            local_removed: true,
            ..link
        },
        None => TrackerLink {
            tracker,
            anilist_id,
            remote_media_id: resolve_remote_media_id(db, tracker, anilist_id, None, None)
                .await
                .unwrap_or_default(),
            remote_entry_id: None,
            remote_status: String::new(),
            remote_progress: 0,
            remote_score: None,
            synced_local_updated_at: 0,
            local_removed: true,
        },
    };
    db.tracker_link_upsert(&link).await?;
    Ok(())
}

/// Resolves a stored sync conflict by keeping either local or remote state. Returns the
/// affected `AnilistId` when local library state changed.
pub async fn resolve_conflict(
    db: &Database,
    client_for: impl FnOnce(TrackerKind) -> Result<std::sync::Arc<dyn Tracker>, TrackerError>,
    conflict_id: i64,
    choice: ConflictChoice,
    rules: LibraryRules,
    sync_scores: bool,
) -> Result<Option<AnilistId>, TrackerError> {
    let conflicts = db.sync_conflicts_list().await?;
    let Some(conflict) = conflicts.into_iter().find(|c| c.id == conflict_id) else {
        return Ok(None);
    };
    let now = unix_now();
    let mut changed_show = None;

    match choice {
        ConflictChoice::Local => {
            if let (Some(account), Some(entry)) = (
                db.tracker_account_get(conflict.tracker).await?,
                db.library_entry(conflict.anilist_id).await?,
            ) {
                let client = client_for(conflict.tracker)?;
                let existing_link = link_of(db, conflict.tracker, conflict.anilist_id).await?;
                let remote_entry = conflict
                    .remote_json
                    .as_deref()
                    .and_then(|raw| serde_json::from_str::<RemoteEntry>(raw).ok());
                let Some(media_id) = resolve_remote_media_id(
                    db,
                    conflict.tracker,
                    conflict.anilist_id,
                    existing_link.as_ref(),
                    remote_entry.as_ref(),
                )
                .await
                else {
                    return Err(TrackerError::NotOnService);
                };
                let patch = EntryPatch {
                    status: entry.status,
                    progress: entry.progress,
                    score: score_to_push(snapshot(&entry).score, sync_scores),
                    started_on: None,
                    finished_on: None,
                    rewatches: rewatches_to_push(entry.rewatches, remote_entry.as_ref()),
                    rewatching: remote_entry.as_ref().is_some_and(|r| r.rewatching),
                };
                let saved = client.upsert(&account, &media_id, &patch).await?;
                db.tracker_link_upsert(&TrackerLink {
                    tracker: conflict.tracker,
                    anilist_id: conflict.anilist_id,
                    remote_media_id: saved.media_id,
                    remote_entry_id: saved.entry_id,
                    remote_status: status_key(saved.status).to_string(),
                    remote_progress: saved.progress,
                    remote_score: saved.score,
                    synced_local_updated_at: entry.updated_at,
                    local_removed: false,
                })
                .await?;
            }
        }
        ConflictChoice::Remote => {
            if conflict.remote_json.is_none() {
                // The entry is gone from the tracker, and so it goes here. What was watched
                // stays. The other trackers keep their entries, which must not bring it back.
                db.remove_from_library(conflict.anilist_id, false).await?;
                db.tracker_link_delete(conflict.tracker, conflict.anilist_id)
                    .await?;
                for other in db.tracker_accounts_list().await? {
                    if other.tracker != conflict.tracker {
                        let link = link_of(db, other.tracker, conflict.anilist_id).await?;
                        mark_removed_here(db, other.tracker, conflict.anilist_id, link).await?;
                    }
                }
                changed_show = Some(conflict.anilist_id);
            } else if let Some(raw) = conflict.remote_json.as_deref()
                && let Ok(remote) = serde_json::from_str::<RemoteEntry>(raw)
            {
                apply_remote_to_local(db, conflict.anilist_id, &remote, rules, sync_scores, now)
                    .await?;
                db.tracker_link_upsert(&TrackerLink {
                    tracker: conflict.tracker,
                    anilist_id: conflict.anilist_id,
                    remote_media_id: remote.media_id,
                    remote_entry_id: remote.entry_id,
                    remote_status: status_key(remote.status).to_string(),
                    remote_progress: remote.progress,
                    remote_score: remote.score,
                    synced_local_updated_at: now,
                    local_removed: false,
                })
                .await?;
                changed_show = Some(conflict.anilist_id);
            }
        }
    }

    db.sync_conflict_delete(conflict_id).await?;
    Ok(changed_show)
}

async fn resolve_remote_media_id(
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

async fn apply_remote_to_local(
    db: &Database,
    id: AnilistId,
    remote: &RemoteEntry,
    rules: LibraryRules,
    sync_scores: bool,
    now: i64,
) -> Result<(), TrackerError> {
    // Mark watched episodes BEFORE setting status so `on_watched` does not promote
    // remote `Paused` / `Planning` entries back to `Watching`.
    if remote.progress > 0 {
        let episodes: Vec<EpisodeNumber> = (1..=remote.progress)
            .map(|n| EpisodeNumber(n.to_string()))
            .collect();
        if !episodes.is_empty() {
            let _ = db.set_watched(id, &episodes, true, rules, now).await?;
        }
    }
    // A count of rewatches only ever goes up, here as on the tracker.
    let rewatched_here = db.library_entry(id).await?.map_or(0, |e| e.rewatches);
    let patch = LibraryPatch {
        status: Some(remote.status),
        score: if sync_scores {
            Some(remote.score.map(u32::from))
        } else {
            None
        },
        rewatches: remote.rewatches.filter(|count| *count > rewatched_here),
        ..LibraryPatch::default()
    };
    db.change_library_entry(id, &patch, now).await?;
    Ok(())
}

/// Gives every entry of a list its AniList ID. MyAnimeList knows only its own IDs: those are
/// looked up in the links, then among the shows the database holds, and the rest are asked
/// of AniList. The entries AniList has no show for are counted, and nothing is done to them.
async fn by_anilist_id(
    db: &Database,
    lookup: &dyn MalIdLookup,
    links: &HashMap<AnilistId, TrackerLink>,
    remote_list: Vec<RemoteEntry>,
) -> Result<(HashMap<AnilistId, RemoteEntry>, u32), TrackerError> {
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
        return Ok((matched, 0));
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
    if !unknown.is_empty() {
        // Without an answer the entries count as unmatched for this run: the next one asks
        // again, and nothing is written for a show that could not be named.
        match lookup.anilist_ids(&unknown).await {
            Ok(found) => known.extend(found),
            Err(err) => tracing::warn!(
                %err,
                count = unknown.len(),
                "MyAnimeList IDs could not be looked up on AniList"
            ),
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
    Ok((matched, unmatched))
}

fn snapshot(entry: &LibraryEntry) -> LocalEntrySnapshot {
    LocalEntrySnapshot {
        status: entry.status,
        progress: entry.progress,
        score: entry.score.and_then(|s| u8::try_from(s).ok()),
        rewatches: entry.rewatches,
        updated_at: entry.updated_at,
    }
}

/// Whether the entry here is what the last sync left on the tracker.
fn same_as_synced(
    tracker: TrackerKind,
    local: &LocalEntrySnapshot,
    link: &TrackerLink,
    sync_scores: bool,
) -> bool {
    status_key(local.status) == link.remote_status
        && local.progress == link.remote_progress
        && (!sync_scores || score_matches(tracker, local.score, link.remote_score))
}

/// The score a push sends: none at all while scores are not synced.
fn score_to_push(local: Option<u8>, sync_scores: bool) -> Change<Option<u8>> {
    if sync_scores {
        Change::Set(local)
    } else {
        Change::Keep
    }
}

/// The count of rewatches a push sends: the one here, where it is the higher. A count is
/// never lowered, and one the tracker did not tell is left alone.
fn rewatches_to_push(local: u32, remote: Option<&RemoteEntry>) -> Change<u32> {
    let on_tracker = match remote {
        Some(entry) => entry.rewatches,
        None => Some(0),
    };
    match on_tracker {
        Some(count) if local > count => Change::Set(local),
        _ => Change::Keep,
    }
}

async fn link_of(
    db: &Database,
    tracker: TrackerKind,
    anilist_id: AnilistId,
) -> Result<Option<TrackerLink>, TrackerError> {
    Ok(db
        .tracker_links_list(tracker)
        .await?
        .into_iter()
        .find(|link| link.anilist_id == anilist_id))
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
        synced_local_updated_at,
        local_removed: false,
    }
}

/// Notes on the account that it has to sign in again, when that is what `error` says.
async fn note_auth_failure(db: &Database, tracker: TrackerKind, error: &TrackerError) {
    let status = match error {
        TrackerError::AuthExpired(_) => TrackerAccountStatus::NeedsAuth,
        TrackerError::ClientRevoked(_) => TrackerAccountStatus::ClientRevoked,
        _ => return,
    };
    let _ = db.tracker_account_set_status(tracker, status).await;
}
