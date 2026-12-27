// SPDX-License-Identifier: GPL-3.0-or-later

//! The diagnostics bundle (docs/10-errors-and-recovery.md, Diagnostics bundle), which is meant
//! to be attached to a public report.
//!
//! Every file has a struct of its own with named fields, filled field by field: a column or a
//! field that is added elsewhere does not reach the bundle by itself. Everything that is free
//! text goes through [`Scrub`], whose rules are in `moonreel_common::scrub`.

use std::fs::File;
use std::io::{self, Cursor, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use moonreel_common::error::CommandError;
use moonreel_common::ids::Mode;
use moonreel_common::install_kind::InstallKind;
use moonreel_common::pack::{PackOrigin, Verdict};
use moonreel_common::redact::Redactor;
use moonreel_common::scrub::Scrub;
use moonreel_downloads::as_a_file_name;
use moonreel_engine::{EngineMode, LimitedBy, ModeScope};
use moonreel_player::{BackendInfo, Unavailable};
use moonreel_storage::settings::{Backend, Settings, SettingsDefaults};
use moonreel_storage::{DownloadRow, HealthRow};
use moonreel_tools::setup::{SetupTool, ToolOrigin, ToolPlace, ToolStatus};
use moonreel_updates::{EnginePack, PackState};
use serde::Serialize;
use serde_json::json;
use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use crate::engine::health_banner;
use crate::events::BannerLevel;
use crate::folders::Folders;
use crate::state::AppState;

/// The end of a log file that is taken: a day at `debug` can be far longer.
const LOG_BYTES: u64 = 2 * 1024 * 1024;
const LOG_FILES: usize = 2;
const HEALTH_ROWS: u32 = 100;
const PROXY_VARIABLES: [&str; 6] = [
    "all_proxy",
    "ALL_PROXY",
    "http_proxy",
    "HTTP_PROXY",
    "https_proxy",
    "HTTPS_PROXY",
];

#[derive(Serialize)]
struct EngineFile {
    pack: Option<String>,
    ani_cli_version: Option<String>,
    origin: Option<PackOrigin>,
    mode: Option<EngineMode>,
    limited_by: Option<LimitedBy>,
    mode_scope: ModeScope,
    problem: Option<String>,
    shell: Option<String>,
    curl: Option<String>,
    banner: Option<Banner>,
    list_date: Option<i64>,
    checked_at: Option<i64>,
    check_error: Option<String>,
    packs: Vec<Pack>,
    health: Vec<Health>,
}

#[derive(Serialize)]
struct Banner {
    level: BannerLevel,
    code: String,
}

#[derive(Serialize)]
struct Pack {
    id: String,
    ani_cli_version: String,
    origin: PackOrigin,
    state: PackState,
    released_at: Option<i64>,
    installed: bool,
    active: bool,
    pinned: bool,
    test: Option<Verdict>,
    tested_at: Option<i64>,
    activated_at: Option<i64>,
}

/// Without the key of the show, which is a hash that a guessed search or ID would match.
#[derive(Serialize)]
struct Health {
    at: i64,
    op: String,
    pack: String,
    mode: String,
    outcome: String,
    duration_ms: i64,
}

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

#[derive(Serialize)]
struct DownloadsFile {
    paused: bool,
    parallel: u8,
    finished_files: usize,
    jobs: Vec<Job>,
}

/// Without the show, the episode and every folder.
#[derive(Serialize)]
struct Job {
    id: i64,
    state: String,
    tool: Option<String>,
    mode: Mode,
    quality: String,
    quality_actual: Option<String>,
    subtitles: String,
    received_bytes: u64,
    total_bytes: Option<u64>,
    attempts: u32,
    error_code: Option<String>,
    downloaded: bool,
    conflict: bool,
    created_at: i64,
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
        (
            "engine.json".into(),
            json_file(engine(state, &scrub).await)?,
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
        (
            "downloads.json".into(),
            json_file(downloads(state, &scrub).await)?,
        ),
        // No tracker can be connected yet.
        ("trackers.json".into(), json_file(Ok(json!([])))?),
    ];
    let logs = folders.paths.logs().to_owned();
    let logs = tauri::async_runtime::spawn_blocking(move || {
        newest_logs(&logs)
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
            let instead = match id {
                Some(id) => format!("[anilist:{}]", id.0),
                None => "<title>".into(),
            };
            scrub.title(title, &instead);
            scrub.title(&as_a_file_name(title), &instead);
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

async fn engine(state: &AppState, scrub: &Scrub) -> Result<EngineFile, CommandError> {
    let status = state.engine_status();
    let database = state.database()?;
    let listed = state.updates()?.packs().await?;
    let health = database.health(HEALTH_ROWS).await?;
    let banner = state
        .engine()
        .ok()
        .and_then(|engine| health_banner(*engine.banner().borrow()));
    Ok(EngineFile {
        pack: status.pack,
        ani_cli_version: status.ani_cli_version,
        origin: status.origin,
        mode: status.mode,
        limited_by: status.limited_by,
        mode_scope: status.mode_scope,
        problem: status.problem.map(|error| error.code),
        shell: status.shell.map(|path| scrub.text(&path.to_string_lossy())),
        curl: status.curl.map(|path| scrub.text(&path.to_string_lossy())),
        banner: banner.map(|banner| Banner {
            level: banner.level,
            code: banner.code,
        }),
        list_date: listed.list_date,
        checked_at: listed.checked_at,
        check_error: listed.check_error.map(|error| error.code),
        packs: listed.packs.into_iter().map(pack).collect(),
        health: health.into_iter().map(row).collect(),
    })
}

fn pack(pack: EnginePack) -> Pack {
    Pack {
        id: pack.id,
        ani_cli_version: pack.ani_cli_version,
        origin: pack.origin,
        state: pack.state,
        released_at: pack.released_at,
        installed: pack.installed,
        active: pack.active,
        pinned: pack.pinned,
        test: pack.test,
        tested_at: pack.tested_at,
        activated_at: pack.activated_at,
    }
}

fn row(row: HealthRow) -> Health {
    Health {
        at: row.at,
        op: row.op,
        pack: row.pack_id,
        mode: row.mode,
        outcome: row.outcome,
        duration_ms: row.duration_ms,
    }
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

async fn downloads(state: &AppState, scrub: &Scrub) -> Result<DownloadsFile, CommandError> {
    let database = state.database()?;
    let paused = state.settings_store()?.internal().queue_paused;
    let jobs = database.downloads().await?;
    let files = database.download_files(None).await?;
    let job = |job: DownloadRow| Job {
        id: job.id,
        state: name_of(&job.state),
        tool: job.tool.map(|tool| name_of(&tool)),
        mode: job.mode,
        quality: name_of(&job.quality),
        quality_actual: job.quality_actual.map(|quality| scrub.text(&quality)),
        subtitles: name_of(&job.subtitles),
        received_bytes: job.received_bytes,
        total_bytes: job.total_bytes,
        attempts: job.attempts,
        error_code: job.error_code,
        downloaded: job.downloaded,
        conflict: job.conflict.is_some(),
        created_at: job.created_at,
    };
    Ok(DownloadsFile {
        paused,
        parallel: state.settings().downloads_parallel,
        finished_files: files.len(),
        jobs: jobs.into_iter().map(job).collect(),
    })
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

/// The newest log files, by name, which holds the day. Each with its end.
fn newest_logs(folder: &Path) -> Vec<(String, String)> {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| name.starts_with("moonreel.log."))
        .collect();
    names.sort_unstable_by(|one, other| other.cmp(one));
    names.truncate(LOG_FILES);
    names
        .into_iter()
        .filter_map(|name| {
            let text = end_of(&folder.join(&name)).ok()?;
            Some((name, text))
        })
        .collect()
}

/// The last [`LOG_BYTES`] of a file, from the start of a line.
fn end_of(file: &Path) -> io::Result<String> {
    let mut file = File::open(file)?;
    let length = file.metadata()?.len();
    let from = length.saturating_sub(LOG_BYTES);
    file.seek(SeekFrom::Start(from))?;
    let mut bytes = Vec::new();
    file.take(LOG_BYTES).read_to_end(&mut bytes)?;
    let text = String::from_utf8_lossy(&bytes);
    Ok(match text.split_once('\n') {
        Some((_, whole_lines)) if from > 0 => whole_lines.to_owned(),
        _ => text.into_owned(),
    })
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
