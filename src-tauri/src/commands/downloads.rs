// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::error::CommandError;
use moonreel_downloads::{DownloadCommand, DownloadItem, DownloadList, DownloadTarget, Enqueued};
use tauri::State;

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

#[cfg(test)]
#[path = "downloads_test.rs"]
mod downloads_test;
