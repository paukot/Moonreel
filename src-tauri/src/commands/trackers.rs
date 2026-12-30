// SPDX-License-Identifier: GPL-3.0-or-later

//! Thin Tauri IPC glue for tracker OAuth sign-in, two-way sync, and conflict resolution
//! (docs/08-metadata-and-trackers.md, Trackers). Sync business logic lives in `moonreel_trackers`.

use std::collections::HashMap;
use std::sync::Arc;

use async_trait::async_trait;
use moonreel_catalog::Catalog;
use moonreel_common::error::CommandError;
use moonreel_common::http::HttpClient;
use moonreel_common::ids::{AnilistId, MalId};
use moonreel_common::time::unix_now;
use moonreel_storage::{
    LibraryRules, SyncConflictRow, TrackerAccount, TrackerAccountStatus, TrackerKind,
};
use moonreel_trackers::anilist::AnilistTracker;
use moonreel_trackers::mal::MalTracker;
use moonreel_trackers::orchestrator::{
    push_show_to_tracker, remove_show_from_tracker, resolve_conflict, sync_tracker,
};
use moonreel_trackers::secrets::{KeychainTokenStore, TokenStore};
use moonreel_trackers::{
    ConflictChoice, LoginPayload, LoginStart, MalIdLookup, SyncReport, Tracker, TrackerError,
};
use tauri::{AppHandle, State};

use crate::error::guarded;
use crate::events::library_changed;
use crate::folders::Folders;
use crate::notifications;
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
) -> Result<Arc<dyn Tracker>, TrackerError> {
    let settings = state.settings();
    let http = HttpClient::new(state.version(), &settings.proxy)
        .map_err(|err| TrackerError::Network(err.to_string()))?;
    let tokens = token_store(folders);
    Ok(match kind {
        TrackerKind::Anilist => Arc::new(AnilistTracker::new(http, tokens)),
        TrackerKind::Mal => Arc::new(MalTracker::new(http, tokens)),
    })
}

/// AniList, asked through the catalog and so behind its limiter.
struct CatalogLookup<'a>(&'a Catalog);

#[async_trait]
impl MalIdLookup for CatalogLookup<'_> {
    async fn anilist_ids(
        &self,
        mal_ids: &[MalId],
    ) -> Result<HashMap<MalId, AnilistId>, TrackerError> {
        self.0
            .lookup_mal_ids(mal_ids)
            .await
            .map_err(|err| TrackerError::Network(err.to_string()))
    }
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
        let login = client.begin_login(client_id.as_deref())?;
        state.pending_logins().begin(&login, unix_now());
        Ok(login)
    })
    .await
}

#[tauri::command]
pub async fn trackers_finish_login(
    app: AppHandle,
    state: State<'_, AppState>,
    folders: State<'_, Folders>,
    tracker: TrackerKind,
    payload: LoginPayload,
    client_id: Option<String>,
) -> Result<TrackerAccount, CommandError> {
    guarded(async {
        let payload = state
            .pending_logins()
            .finish(tracker, payload, unix_now())?;
        let client = tracker_client(&state, &folders, tracker)?;
        let account = client.finish_login(payload, client_id.as_deref()).await?;
        state.database()?.tracker_account_upsert(&account).await?;
        notifications::follow_trackers(&app).await;
        Ok(account)
    })
    .await
}

#[tauri::command]
pub async fn trackers_disconnect(
    app: AppHandle,
    state: State<'_, AppState>,
    folders: State<'_, Folders>,
    tracker: TrackerKind,
) -> Result<(), CommandError> {
    guarded(async {
        let _ = token_store(&folders).delete(tracker);
        state.database()?.tracker_account_delete(tracker).await?;
        notifications::follow_trackers(&app).await;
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
    let catalog = state.catalog()?;
    let client = tracker_client(state, folders, tracker)?;
    let settings = state.settings();
    let rules = LibraryRules::from(&*settings);
    let result = sync_tracker(
        db,
        client.as_ref(),
        &CatalogLookup(catalog),
        tracker,
        rules,
        settings.trackers_sync_scores,
    )
    .await;
    // Also after a failure, which may have ended the sign-in.
    notifications::follow_trackers(app).await;
    let report = result?;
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
        push_show_to_tracker(db, client.as_ref(), &account, anilist_id, sync_scores).await;
    }
}

/// Tells every tracker's sync that a show left the list here, and deletes its entry on the
/// connected trackers when `also_on_trackers` says so. The show is gone here either way: a
/// tracker that cannot be reached keeps its entry, and the sync leaves that entry alone.
pub(crate) async fn forget_show_on_trackers(
    state: &AppState,
    folders: &Folders,
    anilist_id: AnilistId,
    also_on_trackers: bool,
) -> Result<(), CommandError> {
    let db = state.database()?;
    for account in db.tracker_accounts_list().await? {
        let client = tracker_client(state, folders, account.tracker)?;
        let delete_remote = also_on_trackers && account.status == TrackerAccountStatus::Connected;
        if let Err(err) =
            remove_show_from_tracker(db, client.as_ref(), &account, anilist_id, delete_remote).await
        {
            tracing::warn!(
                tracker = ?account.tracker,
                anilist_id = anilist_id.0,
                %err,
                "the entry on the tracker could not be removed"
            );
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
        let settings = state.settings();
        let rules = LibraryRules::from(&*settings);
        let changed = resolve_conflict(
            db,
            |kind| tracker_client(&state, &folders, kind),
            conflict_id,
            choice,
            rules,
            settings.trackers_sync_scores,
        )
        .await?;
        notifications::follow_trackers(&app).await;
        if let Some(anilist_id) = changed {
            library_changed(&app, Some(anilist_id));
        }
        Ok(())
    })
    .await
}
