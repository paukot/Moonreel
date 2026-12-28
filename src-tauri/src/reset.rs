// SPDX-License-Identifier: GPL-3.0-or-later

//! Clearing what was fetched, deleting everything, and replacing a damaged database
//! (docs/07-data-and-storage.md, Reset and uninstall). What may be deleted is decided by
//! [`moonreel_storage::DeleteAll`]. User media folders are never touched (G70).

use std::path::Path;

use moonreel_common::error::CommandError;
use moonreel_common::time::unix_now;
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

/// What was fetched about shows from AniList.
pub async fn clear_metadata(state: &AppState) -> Result<(), CommandError> {
    state.catalog()?.clear_metadata().await?;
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

/// Marks Moonreel's own app data for deletion. The app has to end then: the files go
/// after its windows have, or at the next start. User media folders are never touched.
pub async fn ask_to_delete_everything(
    state: &AppState,
    folders: &Folders,
) -> Result<(), CommandError> {
    let _database = state.database()?;
    if !state.claim_data() {
        return Err(CommandError::internal("the deletion is under way already"));
    }
    let refused =
        |error: std::io::Error| CommandError::new("storage.io").with_detail(error.to_string());
    let asked = folders
        .delete_all()
        .may_mark()
        .and_then(|()| folders.delete_all().mark(Vec::new()))
        .map_err(refused);
    if asked.is_err() {
        state.release_data();
    }
    asked
}

#[cfg(test)]
#[path = "reset_test.rs"]
mod reset_test;
