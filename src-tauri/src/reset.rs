// SPDX-License-Identifier: GPL-3.0-or-later

//! Clearing what was fetched, deleting everything, and replacing a damaged database
//! (docs/07-data-and-storage.md, Reset and uninstall). What may be deleted is decided by
//! [`moonreel_storage::DeleteAll`].

use std::path::{Path, PathBuf};

use moonreel_common::error::CommandError;
use moonreel_common::time::unix_now;
use moonreel_downloads::{DownloadCommand, DownloadTarget, delete_job_folders};
use moonreel_storage::StorageError;
use serde::Deserialize;
use ts_rs::TS;

use crate::folders::Folders;
use crate::state::AppState;

#[derive(Debug, Clone, Copy, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum ResetScope {
    ImageCache,
    MetadataCache,
    Everything,
}

pub async fn clear_images(state: &AppState) -> Result<(), CommandError> {
    Ok(state.catalog()?.clear_images().await?)
}

/// What was fetched about shows: the catalog's, and the engine's episode lists.
pub async fn clear_metadata(state: &AppState) -> Result<(), CommandError> {
    state.catalog()?.clear_metadata().await?;
    // Without an engine there is nothing of its that it could hold.
    match state.engine() {
        Ok(engine) => engine.clear_lists().await?,
        Err(_) => state.database()?.delete_all_source_episodes().await?,
    }
    Ok(())
}

/// Restores or removes a database that cannot be opened, with `replace`. The app has to
/// restart then.
pub async fn replace_damaged(
    state: &AppState,
    replace: fn(&Path, i64) -> Result<(), StorageError>,
) -> Result<(), CommandError> {
    let Some(file) = state.damaged_database().map(Path::to_owned) else {
        return Err(CommandError::internal("the database is not damaged"));
    };
    if !state.claim_data() {
        return Err(CommandError::internal(
            "the database is being replaced already",
        ));
    }
    let replaced = tauri::async_runtime::spawn_blocking(move || replace(&file, unix_now()))
        .await
        .map_err(|error| CommandError::internal(error.to_string()))
        .and_then(|replaced| Ok(replaced?));
    if replaced.is_err() {
        state.release_data();
    }
    replaced
}

/// Cancels the downloads and marks the data for deletion. The app has to end then: the files go
/// after its windows have, or at the next start.
pub async fn ask_to_delete_everything(
    state: &AppState,
    folders: &Folders,
) -> Result<(), CommandError> {
    let database = state.database()?;
    if !state.claim_data() {
        return Err(CommandError::internal("the deletion is under way already"));
    }
    let asked = async {
        let refused =
            |error: std::io::Error| CommandError::new("storage.io").with_detail(error.to_string());
        // Before anything of the user is cancelled.
        folders.delete_all().may_mark().map_err(refused)?;
        // Read before the jobs go, which name some of them.
        let mut protected = database.download_folders().await?;
        let settings = state.settings();
        protected.push(PathBuf::from(&settings.downloads_folder));
        if !settings.downloads_temp_dir.is_empty() {
            protected.push(PathBuf::from(&settings.downloads_temp_dir));
        }
        match state.downloads() {
            // Stops their programs and removes their job folders.
            Ok(downloads) if state.storage_error().is_none() => {
                downloads
                    .command(DownloadTarget::All, DownloadCommand::Cancel)
                    .await?;
            }
            // A database that cannot be written has no queue that could be told.
            _ => delete_job_folders(&database.downloads().await.unwrap_or_default()).await,
        }
        folders.delete_all().mark(protected).map_err(refused)
    }
    .await;
    if asked.is_err() {
        state.release_data();
    }
    asked
}

#[cfg(test)]
#[path = "reset_test.rs"]
mod reset_test;
