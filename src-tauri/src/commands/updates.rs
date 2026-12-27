// SPDX-License-Identifier: GPL-3.0-or-later
//! The updates of the app itself. Those of the engine are with the engine.

use moonreel_common::error::CommandError;
use moonreel_common::time::unix_now;
use moonreel_updates::AppUpdate;
use tauri::{AppHandle, State};

use crate::error::guarded;
use crate::state::AppState;
use crate::updater::{self, Busy};

/// Looks for a newer version now. A build that looks for none says so.
#[tauri::command]
pub async fn updates_check_app(state: State<'_, AppState>) -> Result<AppUpdate, CommandError> {
    guarded(async { Ok(state.updater()?.service.check(unix_now()).await?) }).await
}

/// Begins to install the offered version. At its end Moonreel starts again, or, when something
/// has begun meanwhile that this would stop, tells that the version is installed. Without
/// `confirmed` it answers `updates.app_busy` while a download or playback would stop.
#[tauri::command]
pub async fn updates_install_app(
    app: AppHandle,
    state: State<'_, AppState>,
    confirmed: bool,
) -> Result<(), CommandError> {
    guarded(async {
        let busy = Busy::now(&state).await?;
        if !confirmed {
            busy.ask()?;
        }
        updater::install(&app, &state, busy)
    })
    .await
}

/// Starts Moonreel again, once a new version is installed. `confirmed` is as with the
/// installation.
#[tauri::command]
pub async fn updates_restart_app(
    app: AppHandle,
    state: State<'_, AppState>,
    confirmed: bool,
) -> Result<(), CommandError> {
    guarded(async {
        if !confirmed {
            Busy::now(&state).await?.ask()?;
        }
        updater::restart(&app, &state)
    })
    .await
}

/// Ends the download of a new version.
#[tauri::command]
pub async fn updates_cancel_app(state: State<'_, AppState>) -> Result<(), CommandError> {
    guarded(async {
        state.updater()?.service.cancel_install();
        Ok(())
    })
    .await
}

/// Hides the offer of this version until there is a newer one.
#[tauri::command]
pub async fn updates_skip_app(
    state: State<'_, AppState>,
    version: String,
) -> Result<(), CommandError> {
    guarded(async { Ok(state.updater()?.service.skip(&version).await?) }).await
}
