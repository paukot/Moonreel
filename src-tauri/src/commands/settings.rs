// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::Path;

use moonreel_common::error::CommandError;
use moonreel_storage::settings::{Backend, Page, Settings};
use moonreel_tools::discovery::Tool;
use serde::Deserialize;
use serde_json::{Value, json};
use tauri::{State, WebviewWindow};

use crate::dialog;
use crate::error::guarded;
use crate::state::AppState;

const FOLDERS: [&str; 2] = ["downloads.folder", "downloads.temp_dir"];

#[tauri::command]
pub async fn settings_get_all(state: State<'_, AppState>) -> Result<Settings, CommandError> {
    guarded(async { Ok((*state.settings()).clone()) }).await
}

#[tauri::command]
pub async fn settings_set(
    state: State<'_, AppState>,
    key: String,
    value: Value,
) -> Result<(), CommandError> {
    guarded(set(&state, &key, &value)).await
}

pub(crate) async fn set(state: &AppState, key: &str, value: &Value) -> Result<(), CommandError> {
    check_here(state, key, value).await?;
    state.settings_store()?.set_from_page(key, value).await?;
    state.apply_settings().await;
    Ok(())
}

/// What the table of settings cannot know: which players can be used on this machine, and which
/// programs there are.
async fn check_here(state: &AppState, key: &str, value: &Value) -> Result<(), CommandError> {
    let can_be = match key {
        "playback.default_backend" => {
            let wanted = Backend::deserialize(value).ok();
            let backends = state.player()?.backends().await;
            backends
                .iter()
                .any(|info| info.available && Some(info.backend) == wanted)
        }
        "players.custom_command" => match value.get(0).and_then(Value::as_str) {
            Some(program) => state.discovery()?.is_program(program),
            None => true,
        },
        _ => true,
    };
    if can_be { Ok(()) } else { Err(invalid(key)) }
}

fn invalid(key: &str) -> CommandError {
    CommandError::new("app.setting_invalid").with_param("key", key)
}

/// Lets the user choose the program of a player or a folder of the downloads, and stores it. None
/// when the dialog is closed.
#[tauri::command]
pub async fn settings_choose_path(
    window: WebviewWindow,
    state: State<'_, AppState>,
    key: String,
) -> Result<Option<String>, CommandError> {
    guarded(async {
        if FOLDERS.contains(&key.as_str()) {
            let Some(path) = dialog::open_folder(&window).await? else {
                return Ok(None);
            };
            return use_folder(&state, &key, &path).await.map(Some);
        }
        // Before the dialog: nothing else is chosen for.
        let tool = program_of(&key).ok_or_else(|| invalid(&key))?;
        let Some(path) = dialog::open_program(&window, tool).await? else {
            return Ok(None);
        };
        use_program(&state, &key, tool, &path).await.map(Some)
    })
    .await
}

/// Whether it can be written to shows when a job uses it: a drive may not be there just now.
pub(crate) async fn use_folder(
    state: &AppState,
    key: &str,
    path: &Path,
) -> Result<String, CommandError> {
    let text = path.to_str().ok_or_else(|| invalid(key))?;
    state.settings_store()?.set(key, &json!(text)).await?;
    state.apply_settings().await;
    Ok(text.into())
}

fn program_of(key: &str) -> Option<Tool> {
    match key {
        "players.mpv_path" => Some(Tool::Mpv),
        "players.vlc_path" => Some(Tool::Vlc),
        "players.syncplay_path" => Some(Tool::Syncplay),
        _ => None,
    }
}

/// Stores `path` under `key` if it works as `tool`, and leaves the old one otherwise.
pub(crate) async fn use_program(
    state: &AppState,
    key: &str,
    tool: Tool,
    path: &Path,
) -> Result<String, CommandError> {
    if !state.discovery()?.accepts(tool, path).await {
        return Err(invalid(key));
    }
    store_program(state, key, tool, path).await
}

/// For a file that was found to work.
pub(crate) async fn store_program(
    state: &AppState,
    key: &str,
    tool: Tool,
    path: &Path,
) -> Result<String, CommandError> {
    let text = path.to_str().ok_or_else(|| invalid(key))?;
    state.settings_store()?.set(key, &json!(text)).await?;
    // Also for the same path once more, over which another version may have been installed.
    state.discovery()?.forget(tool).await;
    state.apply_settings().await;
    Ok(text.into())
}

/// Resets one page of the settings screen, or all of them.
#[tauri::command]
pub async fn settings_reset(
    state: State<'_, AppState>,
    page: Option<Page>,
) -> Result<(), CommandError> {
    guarded(reset(&state, page)).await
}

pub async fn reset(state: &AppState, page: Option<Page>) -> Result<(), CommandError> {
    let was_pinned = state.settings().engine_pinned_pack.is_some();
    let all = page.is_none();
    state.settings_store()?.reset(page).await?;
    state.apply_settings().await;
    // All settings take the pin with them, as on the Engine page, which looks for the newest
    // pack at once. A change of the pack that is under way would write its pin afterwards, so
    // this takes its turn behind it. That and the look, which can fetch, install and test a
    // pack, do not hold up the answer.
    if all && let Ok(updates) = state.updates() {
        let updates = updates.clone();
        tauri::async_runtime::spawn(async move {
            if let Err(error) = updates.unpin(was_pinned).await {
                tracing::warn!(%error, "the engine pack stays pinned");
            }
        });
    }
    Ok(())
}

#[cfg(test)]
#[path = "settings_test.rs"]
mod settings_test;
