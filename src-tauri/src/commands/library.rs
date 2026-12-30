// SPDX-License-Identifier: GPL-3.0-or-later

//! The watchlist and the watched marks, as the page changes them. The rules are those of the
//! database (docs/07-data-and-storage.md, Rules the schema cannot express). Also the library as
//! a file, to keep or to take elsewhere.

use std::collections::BTreeMap;
use std::path::PathBuf;

use moonreel_catalog::{HomeShow, LibraryList, LibraryState};
use moonreel_common::error::CommandError;
use moonreel_common::ids::{AnilistId, EpisodeNumber};
use moonreel_common::time::unix_now;
use moonreel_storage::{
    Collection, ImportSummary, LibraryFile, LibraryPatch, LibraryRules, LibraryStatus, Marked,
    TrackerKind,
};
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, State, WebviewWindow};
use ts_rs::TS;

use crate::catalog::describe_new_shows;
use crate::dialog;
use crate::error::guarded;
use crate::events::{episodes_marked, library_changed};
use crate::folders::Folders;
use crate::state::AppState;

#[cfg(test)]
#[path = "library_test.rs"]
mod library_test;

/// Which list `library_list` reads.
#[derive(Debug, Clone, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "lowercase")]
pub enum LibraryFilter {
    Status(LibraryStatus),
    /// By its name.
    Collection(String),
}

/// What is known of a show's place on the lists, as the list editor shows it.
#[derive(Debug, Clone, Serialize, TS)]
#[ts(export)]
pub struct EditedEntry {
    pub show: HomeShow,
    /// None while the show is on no list.
    pub entry: Option<LibraryState>,
    /// The parts of its score on AniList, by name. They are changed there only.
    pub advanced_scores: BTreeMap<String, f64>,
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
    let catalog = state.catalog()?;
    Ok(match filter {
        LibraryFilter::Status(status) => catalog.library(status).await?,
        LibraryFilter::Collection(name) => catalog.collection(&name).await?,
    })
}

pub async fn edited(state: &AppState, id: AnilistId) -> Result<EditedEntry, CommandError> {
    let database = state.database()?;
    let mut shows = state.catalog()?.home_shows(&[id]).await?;
    let link = database.tracker_link(TrackerKind::Anilist, id).await?;
    let details = link.and_then(|link| link.remote_details);
    Ok(EditedEntry {
        show: shows
            .pop()
            .ok_or_else(|| CommandError::internal("a show was asked for and none was given"))?,
        entry: database.library_entry(id).await?.map(Into::into),
        advanced_scores: details
            .and_then(|details| details.advanced_scores)
            .unwrap_or_default(),
    })
}

/// Deletes a collection here, and the custom list that AniList has for it.
pub async fn delete_collection(state: &AppState, name: &str) -> Result<(), CommandError> {
    let on_anilist = state.database()?.collections().await?;
    if on_anilist
        .iter()
        .any(|one| one.name == name && one.on_anilist)
    {
        state.trackers()?.service.delete_collection(name).await?;
    } else {
        state.database()?.delete_collection(name).await?;
    }
    Ok(())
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
        if patch.progress.is_some() || patch.status == Some(LibraryStatus::Rewatching) {
            state.marks_cleared(Some(id));
        }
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

pub async fn set_watched(
    state: &AppState,
    id: AnilistId,
    episodes: &[EpisodeNumber],
    watched: bool,
) -> Result<Marked, CommandError> {
    let database = state.database()?;
    let rules = LibraryRules::from(&*state.settings());
    let marked = database
        .set_watched(id, episodes, watched, rules, unix_now())
        .await?;
    if marked.changed {
        state
            .tell_trackers(async |service| service.changed(&[id]).await)
            .await;
    }
    Ok(marked)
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

/// One show's place on the lists, for the list editor.
#[tauri::command]
pub async fn library_entry(
    state: State<'_, AppState>,
    anilist_id: AnilistId,
) -> Result<EditedEntry, CommandError> {
    guarded(edited(&state, anilist_id)).await
}

/// The user's own lists, by name.
#[tauri::command]
pub async fn library_collections(
    state: State<'_, AppState>,
) -> Result<Vec<Collection>, CommandError> {
    guarded(async { Ok(state.database()?.collections().await?) }).await
}

/// Makes an empty collection. One of that name stays as it is.
#[tauri::command]
pub async fn library_add_collection(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
) -> Result<(), CommandError> {
    guarded(async {
        if state.database()?.add_collection(&name, unix_now()).await? {
            library_changed(&app, None);
        }
        Ok(())
    })
    .await
}

/// Deletes a collection. Its shows stay on their lists.
#[tauri::command]
pub async fn library_delete_collection(
    app: AppHandle,
    state: State<'_, AppState>,
    name: String,
) -> Result<(), CommandError> {
    guarded(async {
        delete_collection(&state, &name).await?;
        library_changed(&app, None);
        Ok(())
    })
    .await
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
        let marked = set_watched(&state, anilist_id, &episodes, watched).await?;
        episodes_marked(&app, anilist_id, marked);
        Ok(())
    })
    .await
}
