// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;
#[cfg(unix)]
use std::time::Duration;

use moonreel_common::error::CommandError;
use moonreel_common::http::browser_link;
use moonreel_engine::EngineStatus;
use moonreel_storage::settings::{LogLevel, Settings};
#[cfg(unix)]
use moonreel_tools::launch::launch;
#[cfg(unix)]
use moonreel_tools::users_env::users_env;
use serde::Serialize;
use serde_json::json;
use tauri::{AppHandle, State};
use ts_rs::TS;

use crate::error::guarded;
use crate::state::AppState;

/// A launcher that is still there after this long has taken the link.
#[cfg(unix)]
const LAUNCHER_GRACE: Duration = Duration::from_millis(250);

/// A page stuck in a loop must not fill the disk with one message.
const LONGEST_MESSAGE: usize = 8 * 1024;

/// What the shell needs before it can draw anything.
#[derive(Serialize, TS)]
#[ts(export)]
pub struct Bootstrap {
    version: String,
    settings: Settings,
    /// Without a pack, or before the data can be used, everything in it is empty.
    engine: EngineStatus,
    /// Set when the data cannot be read, or can be read but not changed.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    storage_error: Option<CommandError>,
}

pub fn bootstrap(state: &AppState) -> Bootstrap {
    Bootstrap {
        version: state.version().into(),
        settings: (*state.settings()).clone(),
        engine: state.engine_status(),
        storage_error: state.storage_error(),
    }
}

#[tauri::command]
pub async fn app_bootstrap(state: State<'_, AppState>) -> Result<Bootstrap, CommandError> {
    guarded(async { Ok(bootstrap(&state)) }).await
}

#[tauri::command]
pub async fn app_log(level: LogLevel, message: String) -> Result<(), CommandError> {
    guarded(async {
        let message = log_line(&message);
        match level {
            LogLevel::Error => tracing::error!("page: {message}"),
            LogLevel::Warn => tracing::warn!("page: {message}"),
            LogLevel::Info => tracing::info!("page: {message}"),
            LogLevel::Debug => tracing::debug!("page: {message}"),
        }
        Ok(())
    })
    .await
}

/// One line, so that a message cannot pass for a log line of the host.
fn log_line(message: &str) -> String {
    let end = message.floor_char_boundary(LONGEST_MESSAGE);
    message[..end].replace('\r', "").replace('\n', "\\n")
}

#[tauri::command]
pub async fn app_set_host_strings(
    state: State<'_, AppState>,
    map: BTreeMap<String, String>,
) -> Result<(), CommandError> {
    guarded(async {
        let store = state.settings_store()?;
        Ok(store.set("ui.host_strings", &json!(map)).await?)
    })
    .await
}

/// Ends the app, and with it a session that would outlive the window.
#[tauri::command]
pub async fn app_quit(app: AppHandle) -> Result<(), CommandError> {
    guarded(async {
        app.exit(0);
        Ok(())
    })
    .await
}

/// Opens a page of a listed site in the user's browser.
#[tauri::command]
pub async fn app_open_external(url: String) -> Result<(), CommandError> {
    guarded(async {
        let link = browser_link(&url);
        let link = link.ok_or_else(|| CommandError::internal("a link that may not be opened"))?;
        open_in_browser(link)
            .await
            .map_err(|error| CommandError::internal(error.to_string()))
    })
    .await
}

/// The browser is a program of the user's: it gets their environment, without what an
/// AppImage adds, and it stays open after Moonreel.
#[cfg(unix)]
async fn open_in_browser(link: String) -> std::io::Result<()> {
    let env = users_env(std::env::vars_os());
    launch(open::commands(link), &env, LAUNCHER_GRACE).await
}

/// Windows has a call of its own for this, which waits for the shell.
#[cfg(windows)]
async fn open_in_browser(link: String) -> std::io::Result<()> {
    tauri::async_runtime::spawn_blocking(move || open::that_detached(link))
        .await
        .map_err(std::io::Error::other)?
}

#[cfg(test)]
#[path = "app_test.rs"]
mod app_test;
