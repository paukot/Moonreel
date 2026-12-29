// SPDX-License-Identifier: GPL-3.0-or-later

//! Two-way tracker synchronization, background watch push, and conflict resolution orchestration
//! (docs/08-metadata-and-trackers.md, Sync). Lives in `crates/trackers` per G51.

use std::collections::HashMap;

use moonreel_common::ids::{AnilistId, EpisodeNumber};
use moonreel_common::time::unix_now;
use moonreel_storage::{
    Database, LibraryPatch, LibraryRules, LibraryStatus, TrackerAccount, TrackerAccountStatus,
    TrackerKind, TrackerLink,
};

use crate::sync::{LocalEntrySnapshot, SyncDecision, reconcile_entry_with_options, status_key};
use crate::{ConflictChoice, EntryPatch, RemoteEntry, SyncReport, Tracker, TrackerError};

/// Runs a full two-way sync for one connected tracker.
pub async fn sync_tracker(
    db: &Database,
    client: &dyn Tracker,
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
            local_map.insert(
                item.anilist_id,
                LocalEntrySnapshot {
                    status: item.entry.status,
                    progress: item.entry.progress,
                    score: item.entry.score.and_then(|s| u8::try_from(s).ok()),
                    updated_at: item.entry.updated_at,
                },
            );
        }
    }

    let mut remote_map: HashMap<AnilistId, RemoteEntry> = HashMap::new();
    for entry in remote_list {
        if let Some(anilist_id) = entry.anilist_id {
            remote_map.insert(anilist_id, entry);
        }
    }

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
                        score: if sync_scores {
                            local_snap.score
                        } else {
                            rem.and_then(|r| r.score)
                        },
                        started_on: None,
                        finished_on: None,
                        rewatches: 0,
                        rewatching: false,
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
                    score: if sync_scores {
                        score
                    } else {
                        rem.and_then(|r| r.score)
                    },
                    started_on: None,
                    finished_on: None,
                    rewatches: 0,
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

/// Pushes a single show's updated local progress to one connected tracker account.
pub async fn push_show_to_tracker(
    db: &Database,
    client: &dyn Tracker,
    account: &TrackerAccount,
    anilist_id: AnilistId,
    sync_scores: bool,
) {
    let Ok(Some(entry)) = db.library_entry(anilist_id).await else {
        return;
    };
    let existing_link = db
        .tracker_links_list(account.tracker)
        .await
        .ok()
        .and_then(|links| links.into_iter().find(|l| l.anilist_id == anilist_id));
    let Some(media_id) = resolve_remote_media_id(
        db,
        account.tracker,
        anilist_id,
        existing_link.as_ref(),
        None,
    )
    .await
    else {
        return;
    };
    let patch = EntryPatch {
        status: entry.status,
        progress: entry.progress,
        score: if sync_scores {
            entry.score.and_then(|s| u8::try_from(s).ok())
        } else {
            None
        },
        started_on: None,
        finished_on: None,
        rewatches: entry.rewatches,
        rewatching: false,
    };
    match client.upsert(account, &media_id, &patch).await {
        Ok(saved) => {
            let _ = db
                .tracker_link_upsert(&TrackerLink {
                    tracker: account.tracker,
                    anilist_id,
                    remote_media_id: saved.media_id,
                    remote_entry_id: saved.entry_id,
                    remote_status: status_key(saved.status).to_string(),
                    remote_progress: saved.progress,
                    remote_score: saved.score,
                    synced_local_updated_at: entry.updated_at,
                    local_removed: false,
                })
                .await;
        }
        Err(TrackerError::AuthExpired(_)) => {
            let _ = db
                .tracker_account_set_status(account.tracker, TrackerAccountStatus::NeedsAuth)
                .await;
        }
        Err(TrackerError::ClientRevoked(_)) => {
            let _ = db
                .tracker_account_set_status(account.tracker, TrackerAccountStatus::ClientRevoked)
                .await;
        }
        Err(err) => {
            tracing::warn!(tracker = ?account.tracker, %err, "background tracker push failed");
        }
    }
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
                let existing_link = db
                    .tracker_links_list(conflict.tracker)
                    .await?
                    .into_iter()
                    .find(|l| l.anilist_id == conflict.anilist_id);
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
                    score: if sync_scores {
                        entry.score.and_then(|s| u8::try_from(s).ok())
                    } else {
                        remote_entry.and_then(|r| r.score)
                    },
                    started_on: None,
                    finished_on: None,
                    rewatches: entry.rewatches,
                    rewatching: false,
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
            if let Some(raw) = conflict.remote_json.as_deref()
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
    if let Some(l) = prev {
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
    let patch = LibraryPatch {
        status: Some(remote.status),
        score: if sync_scores {
            Some(remote.score.map(u32::from))
        } else {
            None
        },
        ..LibraryPatch::default()
    };
    db.change_library_entry(id, &patch, now).await?;
    Ok(())
}
