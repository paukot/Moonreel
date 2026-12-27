// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::Path;

use moonreel_common::error::CommandError;
use moonreel_tools::managed::ManagedTool;
use moonreel_tools::setup::{SetupError, SetupStatus, SetupTool};
use serde_json::json;
use tauri::{State, WebviewWindow};

use crate::commands::settings::store_program;
use crate::dialog;
use crate::error::guarded;
use crate::state::AppState;

/// The setting with the path that was chosen for a tool.
fn key_of(tool: SetupTool) -> Result<&'static str, SetupError> {
    match tool {
        SetupTool::Mpv => Ok("players.mpv_path"),
        SetupTool::Vlc => Ok("players.vlc_path"),
        SetupTool::Syncplay => Ok("players.syncplay_path"),
        SetupTool::YtDlp => Ok("downloads.ytdlp_path"),
        SetupTool::Ffmpeg => Ok("downloads.ffmpeg_path"),
        SetupTool::CurlImpersonate => Ok("engine.curl_impersonate_path"),
        SetupTool::Sh | SetupTool::Sed | SetupTool::Grep | SetupTool::Curl => {
            Err(SetupError::PathInvalid(tool))
        }
    }
}

pub(crate) async fn use_path(
    state: &AppState,
    tool: SetupTool,
    path: &Path,
) -> Result<String, CommandError> {
    let key = key_of(tool)?;
    state.setup()?.check_chosen(tool, path).await?;
    store_program(state, key, tool.tool(), path).await
}

pub(crate) async fn clear_path(state: &AppState, tool: SetupTool) -> Result<(), CommandError> {
    let key = key_of(tool)?;
    state.settings_store()?.set(key, &json!("")).await?;
    state.apply_settings().await;
    Ok(())
}

pub(crate) async fn remove(state: &AppState, tool: ManagedTool) -> Result<(), CommandError> {
    let queue = state.downloads()?.list().await?.queue;
    Ok(state.setup()?.remove(tool, queue.continues()).await?)
}

/// Contacts nobody. `refresh`: looks for the programs again instead of telling what is known.
#[tauri::command]
pub async fn setup_status(
    state: State<'_, AppState>,
    refresh: Option<bool>,
) -> Result<SetupStatus, CommandError> {
    guarded(async { Ok(state.setup()?.status(refresh.unwrap_or(false)).await) }).await
}

/// Gets the signed list, which says what can be installed. Never contacts the source.
#[tauri::command]
pub async fn setup_load_list(state: State<'_, AppState>) -> Result<(), CommandError> {
    guarded(async { Ok(state.updates()?.refresh_list().await?) }).await
}

/// Only begins. How it goes on is told as `moonreel://setup/progress`, and by `setup_status`.
#[tauri::command]
pub async fn setup_install(
    state: State<'_, AppState>,
    tool: ManagedTool,
) -> Result<(), CommandError> {
    guarded(async { Ok(state.setup()?.install(tool)?) }).await
}

#[tauri::command]
pub async fn setup_cancel(
    state: State<'_, AppState>,
    tool: ManagedTool,
) -> Result<(), CommandError> {
    guarded(async {
        state.setup()?.cancel(tool);
        Ok(())
    })
    .await
}

/// Lets the user choose the file of a tool, and stores it. None when the dialog is closed.
#[tauri::command]
pub async fn setup_choose_path(
    window: WebviewWindow,
    state: State<'_, AppState>,
    tool: SetupTool,
) -> Result<Option<String>, CommandError> {
    guarded(async {
        // Before the dialog: nothing else is chosen for.
        key_of(tool)?;
        let Some(path) = dialog::open_program(&window, tool.tool()).await? else {
            return Ok(None);
        };
        use_path(&state, tool, &path).await.map(Some)
    })
    .await
}

/// Goes back to the copy that is found. The file stays.
#[tauri::command]
pub async fn setup_clear_path(
    state: State<'_, AppState>,
    tool: SetupTool,
) -> Result<(), CommandError> {
    guarded(clear_path(&state, tool)).await
}

/// Deletes Moonreel's own copy.
#[tauri::command]
pub async fn setup_remove(
    state: State<'_, AppState>,
    tool: ManagedTool,
) -> Result<(), CommandError> {
    guarded(remove(&state, tool)).await
}

#[cfg(test)]
#[path = "setup_test.rs"]
mod setup_test;
