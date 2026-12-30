// SPDX-License-Identifier: GPL-3.0-or-later

//! Thin Tauri IPC glue for tracker OAuth sign-in, two-way sync, and conflict resolution
//! (docs/08-metadata-and-trackers.md, Trackers). Sync business logic lives in `moonreel_trackers`.

use moonreel_catalog::HomeShow;
use moonreel_common::error::CommandError;
use moonreel_common::time::unix_now;
use moonreel_storage::{SyncConflictRow, TrackerAccount, TrackerKind};
use moonreel_trackers::{ConflictChoice, LoginPayload, LoginStart, SyncReport};
use serde::Serialize;
use tauri::State;
use ts_rs::TS;

use crate::error::guarded;
use crate::state::AppState;

/// What one connected tracker is doing, and what it has still to be told.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct TrackerQueue {
    pub tracker: TrackerKind,
    pub running: bool,
    /// Why the last sync did not reach its end.
    pub error: Option<CommandError>,
    /// The shows that are sent soon and have not failed.
    pub waiting: u32,
    pub failed: Vec<FailedShow>,
}

/// A show that a tracker did not take.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct FailedShow {
    pub show: HomeShow,
    /// The error code.
    pub error: String,
    /// None once it was given up, until the user asks for it.
    pub retry_at: Option<i64>,
}

#[tauri::command]
pub async fn trackers_status(
    state: State<'_, AppState>,
) -> Result<Vec<TrackerAccount>, CommandError> {
    guarded(async { Ok(state.database()?.tracker_accounts_list().await?) }).await
}

pub async fn queue(state: &AppState) -> Result<Vec<TrackerQueue>, CommandError> {
    let mut queues = Vec::new();
    for tracker in state.trackers()?.service.state().await? {
        let (failed, waiting): (Vec<_>, Vec<_>) = tracker
            .outbox
            .into_iter()
            .partition(|row| row.error.is_some());
        let ids: Vec<_> = failed.iter().map(|row| row.anilist_id).collect();
        let shows = state.catalog()?.home_shows(&ids).await?;
        let failed = shows.into_iter().zip(failed).map(|(show, row)| FailedShow {
            show,
            error: row.error.unwrap_or_default(),
            retry_at: row.due_at,
        });
        queues.push(TrackerQueue {
            tracker: tracker.tracker,
            running: tracker.running,
            error: tracker.error,
            waiting: u32::try_from(waiting.len()).unwrap_or(u32::MAX),
            failed: failed.collect(),
        });
    }
    Ok(queues)
}

#[tauri::command]
pub async fn trackers_queue(state: State<'_, AppState>) -> Result<Vec<TrackerQueue>, CommandError> {
    guarded(queue(&state)).await
}

#[tauri::command]
pub async fn trackers_begin_login(
    state: State<'_, AppState>,
    tracker: TrackerKind,
    client_id: Option<String>,
) -> Result<LoginStart, CommandError> {
    guarded(async {
        let trackers = state.trackers()?;
        let login = trackers
            .service
            .begin_login(tracker, client_id.as_deref())?;
        trackers.pending_logins.begin(&login, unix_now());
        Ok(login)
    })
    .await
}

#[tauri::command]
pub async fn trackers_finish_login(
    state: State<'_, AppState>,
    tracker: TrackerKind,
    payload: LoginPayload,
    client_id: Option<String>,
) -> Result<TrackerAccount, CommandError> {
    guarded(async {
        let trackers = state.trackers()?;
        let payload = trackers
            .pending_logins
            .finish(tracker, payload, unix_now())?;
        let client_id = client_id.as_deref();
        let account = trackers.service.finish_login(tracker, payload, client_id);
        Ok(account.await?)
    })
    .await
}

#[tauri::command]
pub async fn trackers_disconnect(
    state: State<'_, AppState>,
    tracker: TrackerKind,
) -> Result<(), CommandError> {
    guarded(async { Ok(state.trackers()?.service.disconnect(tracker).await?) }).await
}

#[tauri::command]
pub async fn trackers_sync_now(
    state: State<'_, AppState>,
    tracker: TrackerKind,
) -> Result<SyncReport, CommandError> {
    guarded(async { Ok(state.trackers()?.service.sync_now(tracker).await?) }).await
}

/// Tries the shows that failed again.
#[tauri::command]
pub async fn trackers_retry(
    state: State<'_, AppState>,
    tracker: TrackerKind,
) -> Result<(), CommandError> {
    guarded(async { Ok(state.trackers()?.service.retry(tracker).await?) }).await
}

#[tauri::command]
pub async fn trackers_conflicts_list(
    state: State<'_, AppState>,
) -> Result<Vec<SyncConflictRow>, CommandError> {
    guarded(async { Ok(state.database()?.sync_conflicts_list().await?) }).await
}

#[tauri::command]
pub async fn trackers_conflict_resolve(
    state: State<'_, AppState>,
    conflict_id: i64,
    choice: ConflictChoice,
) -> Result<(), CommandError> {
    guarded(async {
        let service = &state.trackers()?.service;
        Ok(service.resolve(conflict_id, choice).await?)
    })
    .await
}
