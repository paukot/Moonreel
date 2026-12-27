// SPDX-License-Identifier: GPL-3.0-or-later
//! Puts the engine of `crates/engine` together from what the host knows, and hands its
//! changes to the page. The rules are the crate's.

use std::collections::{BTreeMap, HashMap};
use std::env::JoinPathsError;
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;

use moonreel_common::install_kind::InstallKind;
use moonreel_common::paths::AppPaths;
use moonreel_engine::bundled::PackFolders;
use moonreel_engine::env::EngineEnv;
use moonreel_engine::pack::{Bundled, PackList};
use moonreel_engine::runner::ProcessRunner;
use moonreel_engine::service::{EngineParts, EngineService};
use moonreel_engine::{EngineError, Shows};
use moonreel_storage::Database;
use moonreel_storage::settings::{ImpersonateMode, Settings};
use moonreel_tools::discovery::{Discovery, Tool};
use moonreel_tools::managed::Store;
use moonreel_tools::process::Processes;
use moonreel_tools::users_env::users_env;
use tauri::{AppHandle, Emitter};
use tokio::sync::watch;

use crate::events::{BannerLevel, ENGINE_STATUS_EVENT, HEALTH_BANNER_EVENT, HealthBanner};
use crate::overrides::Overrides;

/// The folders of this run that the engine needs.
pub struct Places {
    pub paths: AppPaths,
    pub home: PathBuf,
    /// The user's own runtime folder, on a system that has one.
    pub runtime: Option<PathBuf>,
    /// The app's resource folder `engine/bundled`.
    pub resources: PathBuf,
}

/// What the engine may run.
pub struct Packs {
    pub bundled: Bundled,
    /// The folder the bundled pack is copied from.
    pub resources: PathBuf,
    pub listed: PackList,
}

/// Contacts nothing. A pack that cannot run is reported by each operation.
pub async fn start(
    database: Database,
    places: Places,
    packs: Packs,
    settings: &Settings,
    processes: Processes,
    shows: Arc<dyn Shows>,
    overrides: &Overrides,
) -> Result<(Arc<EngineService>, Arc<Discovery>), EngineError> {
    let paths = places.paths;
    let env = EngineEnv {
        inherited: inherited(std::env::vars_os()),
        home: places.home,
        scratch: paths.scratch(),
        proxy: settings.proxy.clone(),
        ..EngineEnv::default()
    };
    // Fails only for a folder that cannot be part of a PATH, and none is added here.
    let checks = check_env(&env).map_err(|error| EngineError::Internal {
        detail: error.to_string(),
    })?;
    let search_path = overrides.search_path.as_ref();
    let search_path = search_path.or_else(|| env.users_path()).cloned();
    let discovery = Discovery::new(
        processes.clone(),
        search_path.unwrap_or_default(),
        checks,
        paths.scratch(),
        user_paths(settings),
    );
    let mut discovery = discovery.with_managed(Store::new(paths.tools()));
    if let Some(mpv) = bundled_mpv() {
        discovery = discovery.with_bundled_mpv(mpv);
    }
    let discovery = Arc::new(discovery);
    set_impersonation(&discovery, settings).await;
    let engine = EngineService::start(EngineParts {
        runner: Arc::new(ProcessRunner(processes)),
        database,
        discovery: discovery.clone(),
        env,
        folders: PackFolders {
            resources: packs.resources,
            installed: paths.engine().join("packs"),
        },
        bundled: packs.bundled,
        listed: packs.listed,
        shows,
        force_fallback: overrides.force_fallback,
    })
    .await;
    Ok((Arc::new(engine), discovery))
}

/// The mpv that the AppImage carries, beside the program.
fn bundled_mpv() -> Option<PathBuf> {
    if InstallKind::of_this_program() != InstallKind::Appimage {
        return None;
    }
    Some(std::env::current_exe().ok()?.with_file_name("mpv"))
}

/// The variables Moonreel was started with, without those of the image it may run from: a program
/// in the image is none of the system's.
pub fn inherited(
    vars: impl IntoIterator<Item = (OsString, OsString)>,
) -> BTreeMap<String, OsString> {
    users_env(vars)
        .into_iter()
        .filter_map(|(name, value)| Some((name.into_string().ok()?, value)))
        .collect()
}

/// What a program is asked its version with (docs/11, Discovery). It may be any program, so it
/// gets no more than it needs: yt-dlp unpacks itself into the temporary folder, and `flatpak`
/// does not find apps that were moved without the last two.
fn check_env(env: &EngineEnv) -> Result<Vec<(OsString, OsString)>, JoinPathsError> {
    let mut checks = env.build(None)?;
    checks.retain(|(name, _)| {
        ["PATH", "HOME", "TMPDIR", "TEMP"]
            .iter()
            .any(|kept| name == kept)
    });
    for name in ["SystemRoot", "FLATPAK_USER_DIR", "XDG_DATA_HOME"] {
        if let Some(value) = env.inherited.get(name) {
            checks.push((name.into(), value.clone()));
        }
    }
    Ok(checks)
}

/// The programs the user has chosen by hand.
pub fn user_paths(settings: &Settings) -> HashMap<Tool, PathBuf> {
    let chosen = [
        (Tool::Mpv, &settings.mpv_path),
        (Tool::Vlc, &settings.vlc_path),
        (Tool::Syncplay, &settings.syncplay_path),
        (Tool::YtDlp, &settings.ytdlp_path),
        (Tool::Ffmpeg, &settings.ffmpeg_path),
        (Tool::CurlImpersonate, &settings.curl_impersonate_path),
    ];
    chosen
        .into_iter()
        .filter(|(_, path)| !path.is_empty())
        .map(|(tool, path)| (tool, path.into()))
        .collect()
}

/// The setting `engine.use_curl_impersonate`. Off leaves a copy of the system in use: the script
/// finds that one by itself.
pub async fn set_impersonation(discovery: &Discovery, settings: &Settings) {
    let is_off = settings.engine_use_curl_impersonate == ImpersonateMode::Off;
    discovery
        .set_system_only(Tool::CurlImpersonate, is_off)
        .await;
}

/// The list of the pack this build brings, and the folder it is copied from. Fails only in a
/// build for testing.
#[cfg(not(feature = "e2e"))]
pub async fn pack_of_this_run(
    resources: PathBuf,
    _overrides: &Overrides,
) -> Result<(Bundled, PathBuf), EngineError> {
    Ok((Bundled::read()?, resources))
}

/// An `e2e` build never looks at the pack of the app: it runs the made-up one it was given,
/// with a data folder of its own, or none.
#[cfg(feature = "e2e")]
pub async fn pack_of_this_run(
    _resources: PathBuf,
    overrides: &Overrides,
) -> Result<(Bundled, PathBuf), EngineError> {
    use moonreel_engine::pack::{Pack, Trust};

    let refused = |reason: &str| {
        tracing::error!(reason, "there is no test pack to run");
        EngineError::NoPack
    };
    let (Some(_), Some(folder)) = (&overrides.data, &overrides.pack) else {
        return Err(refused("the data folder or the pack folder is not set"));
    };
    let real = Bundled::read()?;
    let pack = Pack::load(folder.clone())
        .await
        .map_err(|error| refused(&error.to_string()))?;
    let info = &pack.info;
    let parent = folder.parent().filter(|_| folder.ends_with(&info.id));
    let (Some(parent), true) = (parent, is_a_test_pack(info, &real)) else {
        return Err(refused("not a pack of scripts/e2e-pack.mjs"));
    };
    let Some(bundled) = Bundled::describing(info, real.selftest_title) else {
        return Err(refused("its description is not complete"));
    };
    let trust = Trust {
        packs: vec![bundled.trusted()],
        accepted: Vec::new(),
    };
    pack.verify(&trust)
        .await
        .map_err(|error| refused(&error.to_string()))?;
    Ok((bundled, parent.to_owned()))
}

/// The made-up packs name a provider of their own. A real script is refused even so.
#[cfg(feature = "e2e")]
pub fn is_a_test_pack(info: &moonreel_engine::pack::PackInfo, real: &Bundled) -> bool {
    info.provider == "e2e" && info.ani_cli_sha256 != real.ani_cli.sha256
}

/// The banner of docs/04-engine-ani-cli.md, Health, or nothing when it is not due.
pub fn health_banner(due: bool) -> Option<HealthBanner> {
    due.then(|| HealthBanner {
        level: BannerLevel::Warning,
        code: "engine.source_changed".into(),
    })
}

/// Hands every later value to `emit`, until the engine is gone.
pub async fn forward<T>(mut changes: watch::Receiver<T>, emit: impl Fn(&T)) {
    while changes.changed().await.is_ok() {
        emit(&changes.borrow_and_update());
    }
}

/// The two engine events (docs/03-architecture.md, Events).
pub fn forward_events(app: &AppHandle, engine: &EngineService) {
    let status = engine.status_changes();
    let banner = engine.banner();
    let (first, second) = (app.clone(), app.clone());
    // An event that cannot be sent has no page to reach.
    tauri::async_runtime::spawn(forward(status, move |status| {
        let _ = first.emit(ENGINE_STATUS_EVENT, status);
    }));
    tauri::async_runtime::spawn(forward(banner, move |due| {
        let _ = second.emit(HEALTH_BANNER_EVENT, health_banner(*due));
    }));
}

#[cfg(test)]
#[path = "engine_test.rs"]
pub(crate) mod engine_test;
