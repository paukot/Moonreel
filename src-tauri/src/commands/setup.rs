// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::Path;

use moonreel_common::error::CommandError;
use moonreel_common::time::unix_now;
use moonreel_tools::setup::{SetupError, SetupStatus, SetupTool};
use serde::Serialize;
use serde_json::json;
use tauri::{State, WebviewWindow};
use ts_rs::TS;

use crate::commands::settings::store_program;
use crate::dialog;
use crate::error::guarded;
use crate::state::AppState;

/// What the first run has recorded.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct SetupRecord {
    /// The first-run setup is over.
    pub completed: bool,
    pub notice_accepted: bool,
}

/// Data that cannot be read has nothing recorded, and `storage_error` says why.
pub(crate) fn record(state: &AppState) -> SetupRecord {
    let Ok(store) = state.settings_store() else {
        return SetupRecord::default();
    };
    let kept = store.internal();
    SetupRecord {
        completed: kept.setup_completed,
        notice_accepted: kept.notice_accepted_at.is_some(),
    }
}

/// Keeps when the notice was accepted first.
pub(crate) async fn accept_notice(state: &AppState) -> Result<SetupRecord, CommandError> {
    let store = state.settings_store()?;
    if store.internal().notice_accepted_at.is_none() {
        let key = "setup.notice_accepted_at";
        store.set(key, &json!(unix_now())).await?;
    }
    state.set_notice_accepted();
    Ok(record(state))
}

pub(crate) async fn finish(state: &AppState) -> Result<SetupRecord, CommandError> {
    let store = state.settings_store()?;
    store.set("setup.completed", &json!(true)).await?;
    state.apply_settings().await;
    Ok(record(state))
}

/// The setting with the path that was chosen for a tool.
fn key_of(tool: SetupTool) -> Result<&'static str, SetupError> {
    match tool {
        SetupTool::Mpv => Ok("players.mpv_path"),
        SetupTool::Vlc => Ok("players.vlc_path"),
        SetupTool::Syncplay => Ok("players.syncplay_path"),
        // Found on the system only.
        SetupTool::Ffmpeg => Err(SetupError::PathInvalid(tool)),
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

/// The notice about where the streams come from was accepted.
#[tauri::command]
pub async fn setup_accept_notice(state: State<'_, AppState>) -> Result<SetupRecord, CommandError> {
    guarded(accept_notice(&state)).await
}

/// Ends the first-run setup.
#[tauri::command]
pub async fn setup_finish(state: State<'_, AppState>) -> Result<SetupRecord, CommandError> {
    guarded(finish(&state)).await
}

/// Contacts nobody. `refresh`: looks for the programs again instead of telling what is known.
#[tauri::command]
pub async fn setup_status(
    state: State<'_, AppState>,
    refresh: Option<bool>,
) -> Result<SetupStatus, CommandError> {
    guarded(async { Ok(state.setup()?.status(refresh.unwrap_or(false)).await) }).await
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
        let Some(path) = dialog::open_program(&window).await? else {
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
