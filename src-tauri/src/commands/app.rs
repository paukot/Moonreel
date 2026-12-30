// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeMap;
use std::path::PathBuf;

use moonreel_common::error::CommandError;
use moonreel_common::http::browser_link;
use moonreel_common::install_kind::InstallKind;
use moonreel_storage::settings::{LogLevel, Settings};
use moonreel_storage::{
    TrackerAccount, newest_backup, restore_backup, start_fresh, write_replacing,
};
use moonreel_updates::AppUpdate;
use serde::Serialize;
use serde_json::json;
use tauri::{AppHandle, Manager, State, WebviewWindow};
use ts_rs::TS;

use crate::commands::setup::{self, SetupRecord};
use crate::desktop::open_with_the_system;
use crate::diagnostics;
use crate::dialog;
use crate::error::guarded;
use crate::folders::Folders;
use crate::licences::{self, Licences};
use crate::lifecycle;
use crate::logging::{self, LogEntry};
use crate::reset::{self, ResetScope};
use crate::start::StartClock;
use crate::state::AppState;

/// A page stuck in a loop must not fill the disk with one message.
const LONGEST_MESSAGE: usize = 8 * 1024;

/// What the shell needs before it can draw anything.
#[derive(Serialize, TS)]
#[ts(export)]
pub struct Bootstrap {
    version: String,
    install_kind: InstallKind,
    /// Where the source is, without a slash at its end.
    repository: &'static str,
    /// Built to be published, so that its version has a tag in the repository.
    published: bool,
    /// True when running under SteamOS Gaming Mode (`SteamDeck=1` or `SteamGamepadUI=1`).
    steam_gaming_mode: bool,
    settings: Settings,
    /// Null without a database.
    app_update: Option<AppUpdate>,
    setup: SetupRecord,
    /// For the bell, whose list is asked for when it opens.
    unread_notifications: u32,
    /// The accounts of the trackers, for the bar.
    accounts: Vec<TrackerAccount>,
    /// Set when the data cannot be read, or can be read but not changed.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    storage_error: Option<CommandError>,
    /// When the backup was made that can take the place of a damaged database.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    backup_date: Option<i64>,
}

pub async fn bootstrap(state: &AppState) -> Bootstrap {
    Bootstrap {
        version: state.version().into(),
        install_kind: InstallKind::of_this_program(),
        repository: env!("CARGO_PKG_REPOSITORY"),
        published: moonreel_updates::is_published_build(),
        steam_gaming_mode: crate::gamepad::is_steam_gaming_mode(),
        settings: (*state.settings()).clone(),
        app_update: state.updater().ok().map(|updater| updater.service.status()),
        setup: setup::record(state),
        unread_notifications: match state.database() {
            Ok(database) => database.unread_notifications().await.unwrap_or_default(),
            Err(_) => 0,
        },
        accounts: match state.database() {
            Ok(database) => database.tracker_accounts_list().await.unwrap_or_default(),
            Err(_) => Vec::new(),
        },
        storage_error: state.storage_error(),
        backup_date: state
            .damaged_database()
            .and_then(|file| newest_backup(file).ok().flatten())
            .and_then(|backup| backup.made_at),
    }
}

#[tauri::command]
pub async fn app_bootstrap(
    state: State<'_, AppState>,
    clock: State<'_, StartClock>,
) -> Result<Bootstrap, CommandError> {
    let answer = guarded(async { Ok(bootstrap(&state).await) }).await;
    clock.first_command_is_answered();
    answer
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

/// The page has drawn itself, and the window it starts in can be seen.
#[tauri::command]
pub async fn app_show_window(app: AppHandle) -> Result<(), CommandError> {
    guarded(async {
        lifecycle::page_is_drawn(&app);
        Ok(())
    })
    .await
}

/// Ends the app, and with it a session that would outlive the window.
#[tauri::command]
pub async fn app_quit(app: AppHandle) -> Result<(), CommandError> {
    guarded(async {
        lifecycle::quit(&app);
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
        open_with_the_system(link)
            .await
            .map_err(|error| CommandError::internal(error.to_string()))
    })
    .await
}

/// Clears a cache, or deletes all data and ends the app. The settings have their own reset.
#[tauri::command]
pub async fn app_reset(
    app: AppHandle,
    state: State<'_, AppState>,
    folders: State<'_, Folders>,
    scope: ResetScope,
) -> Result<(), CommandError> {
    guarded(async {
        match scope {
            ResetScope::ImageCache => reset::clear_images(&state).await,
            ResetScope::MetadataCache => reset::clear_metadata(&state).await,
            ResetScope::Everything => {
                reset::ask_to_delete_everything(&state, &folders).await?;
                lifecycle::quit(&app);
                Ok(())
            }
        }
    })
    .await
}

/// The licences of Moonreel and of what it carries.
#[tauri::command]
pub async fn app_licences(app: AppHandle) -> Result<Licences, CommandError> {
    guarded(async {
        let folder = app
            .path()
            .resource_dir()
            .map_err(|error| CommandError::internal(error.to_string()))?
            .join("notices");
        tauri::async_runtime::spawn_blocking(move || licences::read(&folder))
            .await
            .map_err(|error| CommandError::internal(error.to_string()))?
    })
    .await
}

/// Puts the backup in the place of a damaged database, and restarts.
#[tauri::command]
pub async fn app_restore_backup(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    guarded(async {
        lifecycle::check_restart(&app)?;
        reset::replace_damaged(&state, restore_backup).await?;
        lifecycle::restart(&app);
        Ok(())
    })
    .await
}

/// Removes a damaged database, of which a copy is kept, and restarts with a new one.
#[tauri::command]
pub async fn app_start_fresh(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<(), CommandError> {
    guarded(async {
        lifecycle::check_restart(&app)?;
        reset::replace_damaged(&state, start_fresh).await?;
        lifecycle::restart(&app);
        Ok(())
    })
    .await
}

/// The newest entries of the log at `level` or graver, the newest first.
#[tauri::command]
pub async fn app_read_log(
    folders: State<'_, Folders>,
    level: LogLevel,
) -> Result<Vec<LogEntry>, CommandError> {
    guarded(async {
        let logs = folders.paths.logs().to_path_buf();
        // Megabytes of text do not hold up the runtime.
        tauri::async_runtime::spawn_blocking(move || logging::entries(&logs, level))
            .await
            .map_err(|error| CommandError::internal(error.to_string()))
    })
    .await
}

/// Opens the folder of the log files in the system's file manager.
#[tauri::command]
pub async fn app_open_logs_folder(folders: State<'_, Folders>) -> Result<(), CommandError> {
    guarded(async {
        open_with_the_system(folders.paths.logs())
            .await
            .map_err(|error| CommandError::internal(error.to_string()))
    })
    .await
}

/// Writes the diagnostics bundle where the user says. False when the dialog was closed.
#[tauri::command]
pub async fn app_export_diagnostics(
    window: WebviewWindow,
    state: State<'_, AppState>,
    folders: State<'_, Folders>,
    remove_titles: bool,
) -> Result<bool, CommandError> {
    guarded(async {
        let proposed = diagnostics::file_name();
        let Some(file) = dialog::save_diagnostics(&window, &proposed).await? else {
            return Ok(false);
        };
        let variable = |name: &str| std::env::var(name).ok();
        let bundle = diagnostics::bundle(&state, &folders, remove_titles, &variable).await?;
        write_bundle(&folders, file, bundle).await?;
        Ok(true)
    })
    .await
}

async fn write_bundle(
    folders: &Folders,
    file: PathBuf,
    content: Vec<u8>,
) -> Result<(), CommandError> {
    folders.check_export_place(&file)?;
    let path = file.display().to_string();
    // A large file does not hold up the runtime.
    let written =
        tauri::async_runtime::spawn_blocking(move || write_replacing(&file, &content)).await;
    let failed = |error: String| {
        CommandError::new("app.export_failed")
            .with_param("path", path)
            .with_detail(error)
    };
    match written {
        Ok(Ok(())) => Ok(()),
        Ok(Err(error)) => Err(failed(error.to_string())),
        Err(error) => Err(failed(error.to_string())),
    }
}

#[cfg(test)]
#[path = "app_test.rs"]
mod app_test;
