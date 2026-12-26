// SPDX-License-Identifier: GPL-3.0-or-later

//! The watchlist and the watched marks, as the page changes them. The rules are those of the
//! database (docs/07-data-and-storage.md, Rules the schema cannot express).

use moonreel_catalog::LibraryList;
use moonreel_common::error::CommandError;
use moonreel_common::ids::{AnilistId, EpisodeNumber};
use moonreel_common::time::unix_now;
use moonreel_storage::{LibraryPatch, LibraryRules, LibraryStatus};
use serde::Deserialize;
use tauri::{AppHandle, State};
use ts_rs::TS;

use crate::error::guarded;
use crate::events::library_changed;
use crate::state::AppState;

#[cfg(test)]
#[path = "library_test.rs"]
mod library_test;

/// Which list `library_list` reads.
#[derive(Debug, Clone, Copy, Deserialize, TS)]
#[ts(export)]
pub struct LibraryFilter {
    pub status: LibraryStatus,
}

#[derive(Debug, Clone, Copy, Deserialize, TS)]
#[ts(export)]
pub struct RemoveOptions {
    /// Whether what was watched of the show is forgotten too.
    pub forget_progress: bool,
}

pub async fn list(state: &AppState, filter: LibraryFilter) -> Result<LibraryList, CommandError> {
    Ok(state.catalog()?.library(filter.status).await?)
}

/// Whether anything changed.
pub async fn set_entry(
    state: &AppState,
    id: AnilistId,
    patch: &LibraryPatch,
) -> Result<bool, CommandError> {
    let database = state.database()?;
    Ok(database.change_library_entry(id, patch, unix_now()).await?)
}

pub async fn remove(
    state: &AppState,
    id: AnilistId,
    options: RemoveOptions,
) -> Result<(), CommandError> {
    let database = state.database()?;
    database
        .remove_from_library(id, options.forget_progress)
        .await?;
    if options.forget_progress {
        state.marks_cleared(Some(id));
    }
    Ok(())
}

/// Whether anything changed.
pub async fn set_watched(
    state: &AppState,
    id: AnilistId,
    episodes: &[EpisodeNumber],
    watched: bool,
) -> Result<bool, CommandError> {
    let database = state.database()?;
    let rules = LibraryRules::from(&*state.settings());
    Ok(database
        .set_watched(id, episodes, watched, rules, unix_now())
        .await?)
}

/// The watchlist: one list, and how many shows each has.
#[tauri::command]
pub async fn library_list(
    state: State<'_, AppState>,
    filter: LibraryFilter,
) -> Result<LibraryList, CommandError> {
    guarded(list(&state, filter)).await
}

#[tauri::command]
pub async fn library_set_entry(
    app: AppHandle,
    state: State<'_, AppState>,
    anilist_id: AnilistId,
    patch: LibraryPatch,
) -> Result<(), CommandError> {
    guarded(async {
        if set_entry(&state, anilist_id, &patch).await? {
            library_changed(&app, anilist_id);
        }
        Ok(())
    })
    .await
}

#[tauri::command]
pub async fn library_remove(
    app: AppHandle,
    state: State<'_, AppState>,
    anilist_id: AnilistId,
    options: RemoveOptions,
) -> Result<(), CommandError> {
    guarded(async {
        remove(&state, anilist_id, options).await?;
        library_changed(&app, anilist_id);
        Ok(())
    })
    .await
}

/// Marks one episode or many, as "mark all up to here" does.
#[tauri::command]
pub async fn progress_set(
    app: AppHandle,
    state: State<'_, AppState>,
    anilist_id: AnilistId,
    episodes: Vec<EpisodeNumber>,
    watched: bool,
) -> Result<(), CommandError> {
    guarded(async {
        if set_watched(&state, anilist_id, &episodes, watched).await? {
            library_changed(&app, anilist_id);
        }
        Ok(())
    })
    .await
}
