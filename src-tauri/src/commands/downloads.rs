// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::error::CommandError;
use moonreel_common::ids::AnilistId;
use moonreel_downloads::{
    DownloadCommand, DownloadItem, DownloadList, DownloadTarget, DownloadedFile, Enqueued, Rescan,
    template_example,
};
use tauri::State;

use crate::desktop;
use crate::downloads::{DownloadEstimate, estimate};
use crate::error::guarded;
use crate::state::AppState;

/// Refuses each episode that is there already, and takes the others.
#[tauri::command]
pub async fn downloads_enqueue(
    state: State<'_, AppState>,
    items: Vec<DownloadItem>,
) -> Result<Enqueued, CommandError> {
    guarded(async { Ok(state.downloads()?.enqueue(items).await?) }).await
}

#[tauri::command]
pub async fn downloads_list(state: State<'_, AppState>) -> Result<DownloadList, CommandError> {
    guarded(async { Ok(state.downloads()?.list().await?) }).await
}

/// Answers with the list as it is then.
#[tauri::command]
pub async fn downloads_command(
    state: State<'_, AppState>,
    target: DownloadTarget,
    command: DownloadCommand,
) -> Result<DownloadList, CommandError> {
    guarded(async { Ok(state.downloads()?.command(target, command).await?) }).await
}

#[tauri::command]
pub async fn downloads_reorder(
    state: State<'_, AppState>,
    ids: Vec<i64>,
) -> Result<DownloadList, CommandError> {
    guarded(async { Ok(state.downloads()?.reorder(ids).await?) }).await
}

/// About how much room these episodes take, whether it is there, and whether anything can be
/// downloaded at all.
#[tauri::command]
pub async fn downloads_estimate(
    state: State<'_, AppState>,
    items: Vec<DownloadItem>,
) -> Result<DownloadEstimate, CommandError> {
    guarded(async { Ok(estimate(state.downloads()?, state.discovery()?, &items).await) }).await
}

/// The downloaded files of one show, or of all.
#[tauri::command]
pub async fn downloads_files(
    state: State<'_, AppState>,
    anilist_id: Option<AnilistId>,
) -> Result<Vec<DownloadedFile>, CommandError> {
    guarded(async { Ok(state.files()?.list(anilist_id).await?) }).await
}

/// To the trash, or for good. A file that is gone is only forgotten.
#[tauri::command]
pub async fn downloads_delete_file(
    state: State<'_, AppState>,
    id: i64,
    permanently: bool,
) -> Result<(), CommandError> {
    guarded(async { Ok(state.files()?.delete(id, permanently).await?) }).await
}

/// Takes a file that is gone off the list, and answers false when it is back. No file is
/// touched.
#[tauri::command]
pub async fn downloads_forget_file(
    state: State<'_, AppState>,
    id: i64,
) -> Result<bool, CommandError> {
    guarded(async { Ok(state.files()?.forget(id).await?) }).await
}

/// Shows a file in the file manager.
#[tauri::command]
pub async fn downloads_reveal_file(
    state: State<'_, AppState>,
    id: i64,
) -> Result<(), CommandError> {
    guarded(async {
        let path = state.files()?.path(id).await?;
        desktop::reveal(&path)
            .await
            .map_err(|error| CommandError::internal(error.kind().to_string()))
    })
    .await
}

/// Looks whether every downloaded file is there.
#[tauri::command]
pub async fn downloads_rescan(state: State<'_, AppState>) -> Result<Rescan, CommandError> {
    guarded(async { Ok(state.files()?.rescan().await?) }).await
}

/// Forgets the files that are gone, and answers how many.
#[tauri::command]
pub async fn downloads_clean_missing(state: State<'_, AppState>) -> Result<u32, CommandError> {
    guarded(async { Ok(state.files()?.clean_missing().await?) }).await
}

/// What a file would be called, below the folder of the downloads. A template that could not be
/// stored either is `app.setting_invalid`.
#[tauri::command]
pub async fn downloads_template_example(template: String) -> Result<String, CommandError> {
    guarded(async {
        template_example(&template).ok_or_else(|| {
            CommandError::new("app.setting_invalid").with_param("key", "downloads.template")
        })
    })
    .await
}

#[cfg(test)]
#[path = "downloads_test.rs"]
mod downloads_test;
