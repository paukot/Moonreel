// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::error::CommandError;
use moonreel_storage::settings::{Page, Settings};
use serde_json::Value;
use tauri::State;

use crate::error::guarded;
use crate::state::AppState;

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
    guarded(async {
        state.settings_store()?.set_from_page(&key, &value).await?;
        state.apply_settings().await;
        Ok(())
    })
    .await
}

/// Resets one page of the settings screen, or all of them.
#[tauri::command]
pub async fn settings_reset(
    state: State<'_, AppState>,
    page: Option<Page>,
) -> Result<(), CommandError> {
    guarded(async {
        state.settings_store()?.reset(page).await?;
        state.apply_settings().await;
        Ok(())
    })
    .await
}
