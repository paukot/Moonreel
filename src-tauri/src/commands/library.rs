// SPDX-License-Identifier: GPL-3.0-or-later

//! The watchlist and the watched marks, as the page changes them. The rules are those of the
//! database (docs/07-data-and-storage.md, Rules the schema cannot express). Also the library as
//! a file, to keep or to take elsewhere.

use std::path::PathBuf;

use moonreel_catalog::LibraryList;
use moonreel_common::error::CommandError;
use moonreel_common::ids::{AnilistId, EpisodeNumber};
use moonreel_common::time::unix_now;
use moonreel_storage::{ImportSummary, LibraryFile, LibraryPatch, LibraryRules, LibraryStatus};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State, WebviewWindow};
use ts_rs::TS;

use crate::catalog::describe_new_shows;
use crate::dialog;
use crate::error::guarded;
use crate::events::library_changed;
use crate::folders::Folders;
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
    /// Whether the show's entries on the connected trackers are deleted too. Without it
    /// they stay, and a sync does not bring the show back.
    pub also_on_trackers: bool,
}

/// What `library_export` wrote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct LibraryExport {
    pub file: String,
    /// The shows on a list.
    pub shows: u32,
    /// The sittings of the history.
    pub history: u32,
}

pub async fn export(
    state: &AppState,
    folders: &Folders,
    file: PathBuf,
) -> Result<LibraryExport, CommandError> {
    folders.check_export_place(&file)?;
    let library = state.database()?.export_library(unix_now()).await?;
    let written = LibraryExport {
        file: file.display().to_string(),
        shows: u32::try_from(library.entries.len()).unwrap_or(u32::MAX),
        history: u32::try_from(library.history.len()).unwrap_or(u32::MAX),
    };
    // A large file does not hold up the runtime.
    tauri::async_runtime::spawn_blocking(move || library.write(&file))
        .await
        .map_err(|error| CommandError::internal(error.to_string()))??;
    Ok(written)
}

pub async fn import(state: &AppState, file: PathBuf) -> Result<ImportSummary, CommandError> {
    let library = tauri::async_runtime::spawn_blocking(move || LibraryFile::read(&file))
        .await
        .map_err(|error| CommandError::internal(error.to_string()))??;
    let database = state.database()?;
    let summary = database.import_library(&library, unix_now()).await?;
    state
        .tell_trackers(async |service| service.many_changed().await)
        .await;
    Ok(summary)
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
    let changed = database.change_library_entry(id, patch, unix_now()).await?;
    if changed {
        state
            .tell_trackers(async |service| service.changed(&[id]).await)
            .await;
    }
    Ok(changed)
}

/// The same for many shows, until one of them fails.
pub async fn set_entries(
    state: &AppState,
    ids: &[AnilistId],
    patch: &LibraryPatch,
) -> Result<(), CommandError> {
    for id in ids {
        set_entry(state, *id, patch).await?;
    }
    Ok(())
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
    state
        .tell_trackers(async |service| service.removed(id, options.also_on_trackers).await)
        .await;
    Ok(())
}

async fn remove_many(state: &AppState, ids: &[AnilistId]) -> Result<(), CommandError> {
    let options = RemoveOptions {
        forget_progress: false,
        also_on_trackers: false,
    };
    for id in ids {
        remove(state, *id, options).await?;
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
    let changed = database
        .set_watched(id, episodes, watched, rules, unix_now())
        .await?;
    if changed {
        state
            .tell_trackers(async |service| service.changed(&[id]).await)
            .await;
    }
    Ok(changed)
}

/// Writes the library into a file the user chooses. None when they choose none.
#[tauri::command]
pub async fn library_export(
    window: WebviewWindow,
    state: State<'_, AppState>,
    folders: State<'_, Folders>,
) -> Result<Option<LibraryExport>, CommandError> {
    guarded(async {
        let day = state.database()?.local_day(unix_now()).await?;
        let name = format!("moonreel-library-{day}.json");
        match dialog::save_library(&window, name).await? {
            Some(file) => export(&state, &folders, file).await.map(Some),
            None => Ok(None),
        }
    })
    .await
}

/// Merges a file the user chooses into the library. None when they choose none.
#[tauri::command]
pub async fn library_import(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
) -> Result<Option<ImportSummary>, CommandError> {
    guarded(async {
        // Said before the dialog, not after a file was chosen for nothing.
        if let Some(error) = state.storage_error() {
            return Err(error);
        }
        let Some(file) = dialog::open_library(&window).await? else {
            return Ok(None);
        };
        let summary = import(&state, file).await?;
        library_changed(&app, None);
        describe_new_shows(&app);
        Ok(Some(summary))
    })
    .await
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

/// Puts many shows on one list. The pages are told once, after all of them.
#[tauri::command]
pub async fn library_set_statuses(
    app: AppHandle,
    state: State<'_, AppState>,
    anilist_ids: Vec<AnilistId>,
    status: LibraryStatus,
) -> Result<(), CommandError> {
    let patch = LibraryPatch {
        status: Some(status),
        ..LibraryPatch::default()
    };
    guarded(async {
        let changed = set_entries(&state, &anilist_ids, &patch).await;
        library_changed(&app, None);
        changed
    })
    .await
}

/// Takes many shows off the lists. Their entries on trackers stay, and so does what was watched.
#[tauri::command]
pub async fn library_remove_many(
    app: AppHandle,
    state: State<'_, AppState>,
    anilist_ids: Vec<AnilistId>,
) -> Result<(), CommandError> {
    guarded(async {
        let removed = remove_many(&state, &anilist_ids).await;
        // Also after a failure: those before it are gone.
        library_changed(&app, None);
        removed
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
