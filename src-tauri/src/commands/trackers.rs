// SPDX-License-Identifier: GPL-3.0-or-later

//! Optional tracker OAuth sign-in, two-way sync, and conflict resolution commands
//! (docs/08-metadata-and-trackers.md, Trackers).

use std::collections::HashMap;
use std::sync::Arc;

use moonreel_common::error::CommandError;
use moonreel_common::http::HttpClient;
use moonreel_common::ids::{AnilistId, EpisodeNumber};
use moonreel_common::time::unix_now;
use moonreel_storage::{
    LibraryPatch, LibraryRules, LibraryStatus, SyncConflictRow, TrackerAccount,
    TrackerAccountStatus, TrackerKind, TrackerLink,
};
use moonreel_trackers::anilist::AnilistTracker;
use moonreel_trackers::mal::MalTracker;
use moonreel_trackers::secrets::{KeychainTokenStore, TokenStore};
use moonreel_trackers::sync::{
    LocalEntrySnapshot, SyncDecision, reconcile_entry_with_options, status_key,
};
use moonreel_trackers::{
    ConflictChoice, EntryPatch, LoginPayload, LoginStart, RemoteEntry, SyncReport, Tracker,
    TrackerError,
};
use tauri::{AppHandle, State};

use crate::error::guarded;
use crate::events::library_changed;
use crate::folders::Folders;
use crate::state::AppState;

fn token_store(folders: &Folders) -> Arc<dyn TokenStore> {
    Arc::new(KeychainTokenStore::new(
        "moonreel",
        folders.paths.data().join("tracker-tokens.json"),
    ))
}

fn tracker_client(
    state: &AppState,
    folders: &Folders,
    kind: TrackerKind,
) -> Result<Arc<dyn Tracker>, CommandError> {
    let settings = state.settings();
    let http = HttpClient::new(state.version(), &settings.proxy)
        .map_err(|err| CommandError::internal(err.to_string()))?;
    let tokens = token_store(folders);
    Ok(match kind {
        TrackerKind::Anilist => Arc::new(AnilistTracker::new(http, tokens)),
        TrackerKind::Mal => Arc::new(MalTracker::new(http, tokens)),
    })
}

#[tauri::command]
pub async fn trackers_status(
    state: State<'_, AppState>,
) -> Result<Vec<TrackerAccount>, CommandError> {
    guarded(async { Ok(state.database()?.tracker_accounts_list().await?) }).await
}

#[tauri::command]
pub async fn trackers_begin_login(
    state: State<'_, AppState>,
    folders: State<'_, Folders>,
    tracker: TrackerKind,
    client_id: Option<String>,
) -> Result<LoginStart, CommandError> {
    guarded(async {
        let client = tracker_client(&state, &folders, tracker)?;
        let started = client.begin_login(client_id.as_deref())?;
        Ok(started)
    })
    .await
}

#[tauri::command]
pub async fn trackers_finish_login(
    state: State<'_, AppState>,
    folders: State<'_, Folders>,
    tracker: TrackerKind,
    payload: LoginPayload,
    client_id: Option<String>,
) -> Result<TrackerAccount, CommandError> {
    guarded(async {
        let client = tracker_client(&state, &folders, tracker)?;
        let account = client.finish_login(payload, client_id.as_deref()).await?;
        state.database()?.tracker_account_upsert(&account).await?;
        Ok(account)
    })
    .await
}

#[tauri::command]
pub async fn trackers_disconnect(
    state: State<'_, AppState>,
    folders: State<'_, Folders>,
    tracker: TrackerKind,
) -> Result<(), CommandError> {
    guarded(async {
        let _ = token_store(&folders).delete(tracker);
        state.database()?.tracker_account_delete(tracker).await?;
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn trackers_sync_now(
    app: AppHandle,
    state: State<'_, AppState>,
    folders: State<'_, Folders>,
    tracker: TrackerKind,
) -> Result<SyncReport, CommandError> {
    guarded(sync_tracker_now(&app, &state, &folders, tracker)).await
}

/// Runs a full two-way sync for one connected tracker, respecting `trackers.sync_scores`.
pub(crate) async fn sync_tracker_now(
    app: &AppHandle,
    state: &AppState,
    folders: &Folders,
    tracker: TrackerKind,
) -> Result<SyncReport, CommandError> {
    let db = state.database()?;
    let Some(account) = db.tracker_account_get(tracker).await? else {
        return Err(TrackerError::AuthExpired("tracker is not connected".into()).into());
    };
    let client = tracker_client(state, folders, tracker)?;
    let remote_list = match client.fetch_list(&account).await {
        Ok(list) => list,
        Err(TrackerError::AuthExpired(msg)) => {
            let _ = db
                .tracker_account_set_status(tracker, TrackerAccountStatus::NeedsAuth)
                .await;
            return Err(TrackerError::AuthExpired(msg).into());
        }
        Err(TrackerError::ClientRevoked(msg)) => {
            let _ = db
                .tracker_account_set_status(tracker, TrackerAccountStatus::ClientRevoked)
                .await;
            return Err(TrackerError::ClientRevoked(msg).into());
        }
        Err(err) => return Err(err.into()),
    };

    let links = db.tracker_links_list(tracker).await?;
    let link_map: HashMap<AnilistId, TrackerLink> =
        links.into_iter().map(|l| (l.anilist_id, l)).collect();

    // Collect all local library entries across every status.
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
    let settings = state.settings();
    let sync_scores = settings.trackers_sync_scores;
    let rules = LibraryRules::from(&*settings);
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
                    let media_id = prev
                        .map(|l| l.remote_media_id.clone())
                        .unwrap_or_else(|| id.0.to_string());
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
                    if let Ok(saved) = client.upsert(&account, &media_id, &patch).await {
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
                let media_id = rem
                    .map(|r| r.media_id.clone())
                    .or_else(|| prev.map(|l| l.remote_media_id.clone()))
                    .unwrap_or_else(|| id.0.to_string());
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
                if let Ok(saved) = client.upsert(&account, &media_id, &patch).await {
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
    if report.pulled > 0 || report.merged > 0 {
        library_changed(app, None);
    }
    Ok(report)
}

/// Pushes a single show's updated local progress to every connected tracker when
/// `trackers.push_on_watch` is enabled.
pub(crate) async fn push_show_to_connected_trackers(
    state: &AppState,
    folders: &Folders,
    anilist_id: AnilistId,
) {
    let settings = state.settings();
    if !settings.trackers_push_on_watch {
        return;
    }
    let Ok(db) = state.database() else {
        return;
    };
    let Ok(Some(entry)) = db.library_entry(anilist_id).await else {
        return;
    };
    let Ok(accounts) = db.tracker_accounts_list().await else {
        return;
    };
    let sync_scores = settings.trackers_sync_scores;
    for account in accounts
        .into_iter()
        .filter(|a| a.status == TrackerAccountStatus::Connected)
    {
        let Ok(client) = tracker_client(state, folders, account.tracker) else {
            continue;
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
        let media_id = anilist_id.0.to_string();
        match client.upsert(&account, &media_id, &patch).await {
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
            Err(err) => {
                tracing::warn!(tracker = ?account.tracker, %err, "background tracker push failed");
            }
        }
    }
}

async fn apply_remote_to_local(
    db: &moonreel_storage::Database,
    id: AnilistId,
    remote: &RemoteEntry,
    rules: LibraryRules,
    sync_scores: bool,
    now: i64,
) -> Result<(), CommandError> {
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
    if remote.progress > 0 {
        let episodes: Vec<EpisodeNumber> = (1..=remote.progress)
            .map(|n| EpisodeNumber(n.to_string()))
            .collect();
        if !episodes.is_empty() {
            let _ = db.set_watched(id, &episodes, true, rules, now).await?;
        }
    }
    Ok(())
}

#[tauri::command]
pub async fn trackers_conflicts_list(
    state: State<'_, AppState>,
) -> Result<Vec<SyncConflictRow>, CommandError> {
    guarded(async { Ok(state.database()?.sync_conflicts_list().await?) }).await
}

#[tauri::command]
pub async fn trackers_conflict_resolve(
    app: AppHandle,
    state: State<'_, AppState>,
    folders: State<'_, Folders>,
    conflict_id: i64,
    choice: ConflictChoice,
) -> Result<(), CommandError> {
    guarded(async {
        let db = state.database()?;
        let conflicts = db.sync_conflicts_list().await?;
        let Some(conflict) = conflicts.into_iter().find(|c| c.id == conflict_id) else {
            return Ok(());
        };
        let now = unix_now();
        let rules = LibraryRules::from(&*state.settings());

        match choice {
            ConflictChoice::Local => {
                if let (Some(account), Some(entry)) = (
                    db.tracker_account_get(conflict.tracker).await?,
                    db.library_entry(conflict.anilist_id).await?,
                ) {
                    let client = tracker_client(&state, &folders, conflict.tracker)?;
                    let patch = EntryPatch {
                        status: entry.status,
                        progress: entry.progress,
                        score: entry.score.and_then(|s| u8::try_from(s).ok()),
                        started_on: None,
                        finished_on: None,
                        rewatches: entry.rewatches,
                        rewatching: false,
                    };
                    let saved = client
                        .upsert(&account, &conflict.anilist_id.0.to_string(), &patch)
                        .await?;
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
                    apply_remote_to_local(db, conflict.anilist_id, &remote, rules, true, now)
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
                    library_changed(&app, Some(conflict.anilist_id));
                }
            }
        }
        db.sync_conflict_delete(conflict_id).await?;
        Ok(())
    })
    .await
}
