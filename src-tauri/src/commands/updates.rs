// SPDX-License-Identifier: GPL-3.0-or-later
//! The updates of the app itself. Those of the engine are with the engine.

use moonreel_common::error::CommandError;
use moonreel_common::time::unix_now;
use moonreel_updates::AppUpdate;
use tauri::State;

use crate::error::guarded;
use crate::state::AppState;

/// Looks for a newer version now. A build that looks for none says so.
#[tauri::command]
pub async fn updates_check_app(state: State<'_, AppState>) -> Result<AppUpdate, CommandError> {
    guarded(async { Ok(state.updater()?.service.check(unix_now()).await?) }).await
}

/// Hides the offer of this version until there is a newer one.
#[tauri::command]
pub async fn updates_skip_app(
    state: State<'_, AppState>,
    version: String,
) -> Result<(), CommandError> {
    guarded(async { Ok(state.updater()?.service.skip(&version).await?) }).await
}
