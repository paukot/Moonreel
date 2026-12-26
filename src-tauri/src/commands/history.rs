// SPDX-License-Identifier: GPL-3.0-or-later

//! What was searched for, and what the user takes out of sight.

use moonreel_common::error::CommandError;
use moonreel_common::ids::AnilistId;
use moonreel_common::time::unix_now;
use moonreel_storage::HistoryScope;
use serde::Deserialize;
use tauri::{AppHandle, State};
use ts_rs::TS;

use crate::error::guarded;
use crate::events::library_changed;
use crate::state::AppState;

#[cfg(test)]
#[path = "history_test.rs"]
mod history_test;

/// What `history_clear` forgets.
#[derive(Debug, Clone, Copy, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum ClearScope {
    Searches,
}

impl From<ClearScope> for HistoryScope {
    fn from(scope: ClearScope) -> Self {
        match scope {
            ClearScope::Searches => Self::Searches,
        }
    }
}

/// Keeps a search the user made, unless that is switched off. A search goes on without it.
pub async fn remember_search(state: &AppState, query: &str) {
    if !state.settings().search_remember {
        return;
    }
    let Ok(database) = state.database() else {
        return;
    };
    if let Err(error) = database.remember_search(query, unix_now()).await {
        tracing::warn!(%error, "a search was not remembered");
    }
}

pub async fn recent_searches(state: &AppState) -> Result<Vec<String>, CommandError> {
    Ok(state.database()?.recent_searches().await?)
}

pub async fn forget_search(state: &AppState, query: &str) -> Result<(), CommandError> {
    Ok(state.database()?.forget_search(query).await?)
}

pub async fn clear(state: &AppState, scope: ClearScope) -> Result<(), CommandError> {
    Ok(state.database()?.clear_history(scope.into()).await?)
}

pub async fn hide_continue(state: &AppState, id: AnilistId) -> Result<(), CommandError> {
    Ok(state.database()?.hide_from_continue(id, unix_now()).await?)
}

/// Keeps a search the user made. Fetching its results is no reason to: the page does that on
/// the way back to them as well.
#[tauri::command]
pub async fn history_record_search(
    state: State<'_, AppState>,
    query: String,
) -> Result<(), CommandError> {
    guarded(async {
        remember_search(&state, &query).await;
        Ok(())
    })
    .await
}

/// The newest first.
#[tauri::command]
pub async fn history_recent_searches(
    state: State<'_, AppState>,
) -> Result<Vec<String>, CommandError> {
    guarded(recent_searches(&state)).await
}

#[tauri::command]
pub async fn history_forget_search(
    state: State<'_, AppState>,
    query: String,
) -> Result<(), CommandError> {
    guarded(forget_search(&state, &query)).await
}

#[tauri::command]
pub async fn history_clear(
    state: State<'_, AppState>,
    scope: ClearScope,
) -> Result<(), CommandError> {
    guarded(clear(&state, scope)).await
}

/// Takes a show out of Continue watching until it is watched again.
#[tauri::command]
pub async fn history_hide_continue(
    app: AppHandle,
    state: State<'_, AppState>,
    anilist_id: AnilistId,
) -> Result<(), CommandError> {
    guarded(async {
        hide_continue(&state, anilist_id).await?;
        library_changed(&app, anilist_id);
        Ok(())
    })
    .await
}
