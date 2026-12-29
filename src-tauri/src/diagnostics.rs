// SPDX-License-Identifier: GPL-3.0-or-later

//! The diagnostics bundle (docs/10-errors-and-recovery.md, Diagnostics bundle), which is meant
//! to be attached to a public report.
//!
//! Every file has a struct of its own with named fields, filled field by field: a column or a
//! field that is added elsewhere does not reach the bundle by itself. Everything that is free
//! text goes through [`Scrub`], whose rules are in `moonreel_common::scrub`.

use std::io::{Cursor, Write};
use std::path::PathBuf;

use moonreel_common::error::CommandError;
use moonreel_common::install_kind::InstallKind;
use moonreel_common::redact::Redactor;
use moonreel_common::scrub::Scrub;
use moonreel_player::{BackendInfo, Unavailable};
use moonreel_storage::settings::{Backend, Settings, SettingsDefaults};
use moonreel_tools::setup::{SetupTool, ToolOrigin, ToolPlace, ToolStatus};
use serde::Serialize;
use serde_json::json;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use crate::folders::Folders;
use crate::logging;
use crate::state::AppState;

const PROXY_VARIABLES: [&str; 6] = [
    "all_proxy",
    "ALL_PROXY",
    "http_proxy",
    "HTTP_PROXY",
    "https_proxy",
    "HTTPS_PROXY",
];

#[derive(Serialize)]
struct Tool {
    name: SetupTool,
    place: ToolPlace,
    version: Option<String>,
    minimum: Option<String>,
    path: Option<String>,
    origin: Option<ToolOrigin>,
    own_copy: Option<String>,
}

#[derive(Serialize)]
struct Player {
    backend: Backend,
    available: bool,
    reason: Option<Unavailable>,
    version: Option<String>,
    control: bool,
    path: Option<String>,
}

/// The bundle as a zip archive. It also works when the database could not be opened.
pub async fn bundle(
    state: &AppState,
    folders: &Folders,
    remove_titles: bool,
    variable: &(dyn Fn(&str) -> Option<String> + Sync),
) -> Result<Vec<u8>, CommandError> {
    let settings = state.settings();
    let (scrub, names_known) = scrub(state, folders, &settings, remove_titles, variable).await;
    let defaults = Settings::defaults(&SettingsDefaults {
        downloads_folder: folders
            .paths
            .default_downloads()
            .to_string_lossy()
            .into_owned(),
        pre_release: false,
    });

    let mut files = vec![
        (
            "summary.txt".to_owned(),
            scrub
                .text(&summary(state, &settings, names_known, variable).await)
                .into_bytes(),
        ),
        ("tools.json".into(), json_file(tools(state, &scrub).await)?),
        (
            "players.json".into(),
            json_file(players(state, &scrub).await)?,
        ),
        (
            "settings.json".into(),
            json_file(Ok(
                settings.for_diagnostics(&defaults, folders.home.as_deref())
            ))?,
        ),
        ("trackers.json".into(), json_file(trackers(state).await)?),
    ];
    let logs = folders.paths.logs().to_owned();
    let logs = tauri::async_runtime::spawn_blocking(move || {
        logging::newest_files(&logs)
            .into_iter()
            .map(|(name, text)| (format!("logs/{name}"), scrub.text(&text).into_bytes()))
            .collect::<Vec<_>>()
    })
    .await
    .map_err(|error| CommandError::internal(error.to_string()))?;
    files.extend(logs);
    zipped(&files).map_err(|error| CommandError::internal(error.to_string()))
}

/// The rules for this export, and whether the titles and searches of the database are among
/// them.
async fn scrub(
    state: &AppState,
    folders: &Folders,
    settings: &Settings,
    remove_titles: bool,
    variable: &(dyn Fn(&str) -> Option<String> + Sync),
) -> (Scrub, bool) {
    let mut scrub = Scrub::new(Redactor::new(folders.home.as_deref()), !remove_titles);
    for folder in [
        folders.paths.data(),
        folders.paths.logs(),
        &folders.paths.scratch(),
    ] {
        scrub.keep_folder(&folder.to_string_lossy());
    }
    scrub.keep_folder(&folders.paths.images().to_string_lossy());
    scrub.proxy(&settings.proxy);
    for name in PROXY_VARIABLES {
        if let Some(address) = variable(name).filter(|address| !address.is_empty()) {
            scrub.proxy(&address);
        }
    }
    let words = match state.database() {
        Ok(database) => database.private_words().await.ok(),
        Err(_) => None,
    };
    let Some(words) = words else {
        return (scrub, false);
    };
    for search in &words.searches {
        scrub.query(search);
    }
    if remove_titles {
        for (id, title) in &words.titles {
            scrub.title(title, *id);
        }
    }
    (scrub, true)
}

async fn summary(
    state: &AppState,
    settings: &Settings,
    names_known: bool,
    variable: &(dyn Fn(&str) -> Option<String> + Sync),
) -> String {
    let unknown = || "not available".to_owned();
    let schema = match state.database() {
        Ok(database) => database.schema_version().await.ok(),
        Err(_) => None,
    };
    let lines = [
        ("Moonreel", state.version().to_owned()),
        (
            "Build",
            if cfg!(debug_assertions) {
                "debug"
            } else {
                "release"
            }
            .into(),
        ),
        ("Installed as", name_of(&InstallKind::of_this_program())),
        ("System", system_name().unwrap_or_else(unknown)),
        ("Architecture", std::env::consts::ARCH.into()),
        (
            "WebView",
            tauri::webview_version().unwrap_or_else(|_| unknown()),
        ),
        (
            "Display server",
            variable("XDG_SESSION_TYPE").unwrap_or_else(unknown),
        ),
        ("Graphics", unknown()),
        ("Language setting", settings.language.clone()),
        ("System locale", variable("LANG").unwrap_or_else(unknown)),
        (
            "Data",
            state
                .storage_error()
                .map_or_else(|| "usable".into(), |error| error.code),
        ),
        (
            "Database version",
            schema.map_or_else(unknown, |version| version.to_string()),
        ),
        (
            "Stored titles and searches",
            if names_known {
                "taken out of the logs as the choice says"
            } else {
                "could not be read, so the logs may still hold them"
            }
            .into(),
        ),
    ];
    lines
        .iter()
        .map(|(name, value)| format!("{name}: {value}\n"))
        .collect()
}

/// The word a value goes over the wire as.
fn name_of(value: &impl Serialize) -> String {
    match serde_json::to_value(value) {
        Ok(serde_json::Value::String(name)) => name,
        _ => "unknown".into(),
    }
}

/// `PRETTY_NAME` of `os-release`, which only Linux has.
fn system_name() -> Option<String> {
    let text = ["/etc/os-release", "/usr/lib/os-release"]
        .iter()
        .find_map(|file| std::fs::read_to_string(file).ok());
    let pretty = text?.lines().find_map(|line| {
        let value = line.strip_prefix("PRETTY_NAME=")?;
        Some(value.trim_matches(['"', '\'']).to_owned())
    });
    pretty.or_else(|| Some(std::env::consts::OS.to_owned()))
}

async fn tools(state: &AppState, scrub: &Scrub) -> Result<Vec<Tool>, CommandError> {
    let status = state.setup()?.status(false).await;
    let tool = |tool: ToolStatus| Tool {
        name: tool.id,
        place: tool.place,
        version: tool.version,
        minimum: tool.minimum,
        path: tool.path.map(|path| scrub.text(&path)),
        origin: tool.origin,
        own_copy: tool.managed.map(|copy| copy.version),
    };
    Ok(status.tools.into_iter().map(tool).collect())
}

async fn players(state: &AppState, scrub: &Scrub) -> Result<Vec<Player>, CommandError> {
    let player = |info: BackendInfo| Player {
        backend: info.backend,
        available: info.available,
        reason: info.reason,
        version: info.version,
        control: info.control,
        path: info.path.map(|path| scrub.text(&path)),
    };
    let backends = state.player()?.backends().await;
    Ok(backends.into_iter().map(player).collect())
}

/// Redacted summary of connected tracker accounts (never includes tokens, usernames, or client IDs).
async fn trackers(state: &AppState) -> Result<Vec<serde_json::Value>, CommandError> {
    let accounts = state.database()?.tracker_accounts_list().await?;
    Ok(accounts
        .into_iter()
        .map(|a| {
            json!({
                "tracker": a.tracker,
                "status": a.status,
                "has_synced": a.last_synced_at.is_some(),
            })
        })
        .collect())
}

/// What could not be read is named by its code, so that a damaged installation still gives a
/// bundle.
fn json_file<T: Serialize>(content: Result<T, CommandError>) -> Result<Vec<u8>, CommandError> {
    let written = match content {
        Ok(content) => serde_json::to_vec_pretty(&content),
        Err(error) => serde_json::to_vec_pretty(&json!({ "unavailable": error.code })),
    };
    written.map_err(|error| CommandError::internal(error.to_string()))
}

fn zipped(files: &[(String, Vec<u8>)]) -> zip::result::ZipResult<Vec<u8>> {
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, content) in files {
        archive.start_file(name.as_str(), SimpleFileOptions::default())?;
        archive.write_all(content)?;
    }
    Ok(archive.finish()?.into_inner())
}

/// The name the save dialog proposes.
pub fn file_name() -> PathBuf {
    let day = jiff::ZonedDateTime::now().date();
    PathBuf::from(format!("moonreel-diagnostics-{day}.zip"))
}

#[cfg(test)]
#[path = "diagnostics_test.rs"]
mod diagnostics_test;
