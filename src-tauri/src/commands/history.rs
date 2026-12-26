// SPDX-License-Identifier: GPL-3.0-or-later

//! What was watched and searched for, and what the user takes out of sight.

use moonreel_catalog::HistoryPage;
use moonreel_common::error::CommandError;
use moonreel_common::ids::AnilistId;
use moonreel_common::time::unix_now;
use moonreel_storage::{AnicliImport, HistoryCursor, HistoryScope};
use serde::Deserialize;
use tauri::{AppHandle, State};
use ts_rs::TS;

use crate::catalog::describe_new_shows;
use crate::error::guarded;
use crate::events::library_changed;
use crate::state::AppState;

#[cfg(test)]
#[path = "history_test.rs"]
mod history_test;

/// The most rows one page of the history holds.
const PAGE_LIMIT: u32 = 200;

/// The page of the history that is asked for.
#[derive(Debug, Clone, Copy, Deserialize, TS)]
#[ts(export)]
pub struct HistoryRange {
    /// Where the page before this one ended. Left out for the first.
    #[serde(default)]
    #[ts(optional)]
    pub before: Option<HistoryCursor>,
    pub limit: u32,
}

/// What `history_clear` forgets. None of it touches the watchlist.
#[derive(Debug, Clone, Copy, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum ClearScope {
    /// The history list.
    Events,
    /// That list, and every watched mark and resume position.
    Progress,
    Searches,
    All,
}

impl From<ClearScope> for HistoryScope {
    fn from(scope: ClearScope) -> Self {
        match scope {
            ClearScope::Events => Self::Events,
            ClearScope::Progress => Self::Progress,
            ClearScope::Searches => Self::Searches,
            ClearScope::All => Self::All,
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

pub async fn list(state: &AppState, range: HistoryRange) -> Result<HistoryPage, CommandError> {
    let limit = range.limit.clamp(1, PAGE_LIMIT);
    Ok(state.catalog()?.history(range.before, limit).await?)
}

/// The show of the sitting that went, or None when it was gone already.
pub async fn remove(state: &AppState, id: i64) -> Result<Option<AnilistId>, CommandError> {
    Ok(state.database()?.remove_history_event(id).await?)
}

pub async fn clear(state: &AppState, scope: ClearScope) -> Result<(), CommandError> {
    let forgets_marks = matches!(scope, ClearScope::Progress | ClearScope::All);
    state.database()?.clear_history(scope.into()).await?;
    if forgets_marks {
        state.marks_cleared(None);
    }
    Ok(())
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

/// The sittings, the newest first, a page at a time.
#[tauri::command]
pub async fn history_list(
    state: State<'_, AppState>,
    range: HistoryRange,
) -> Result<HistoryPage, CommandError> {
    guarded(list(&state, range)).await
}

/// Takes one row out of the history. What was watched stays.
#[tauri::command]
pub async fn history_remove(
    app: AppHandle,
    state: State<'_, AppState>,
    id: i64,
) -> Result<(), CommandError> {
    guarded(async {
        if let Some(show) = remove(&state, id).await? {
            library_changed(&app, show);
        }
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn history_clear(
    state: State<'_, AppState>,
    scope: ClearScope,
) -> Result<(), CommandError> {
    guarded(clear(&state, scope)).await
}

/// Takes ani-cli's history into the library, or with `preview` only says what that would do.
#[tauri::command]
pub async fn history_import_anicli(
    app: AppHandle,
    state: State<'_, AppState>,
    preview: bool,
) -> Result<AnicliImport, CommandError> {
    guarded(async {
        let history = state.anicli_history()?;
        let done = history.import(!preview, unix_now()).await?;
        if !preview {
            library_changed(&app, None);
            describe_new_shows(&app);
        }
        Ok(done)
    })
    .await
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
