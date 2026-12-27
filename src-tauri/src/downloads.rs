// SPDX-License-Identifier: GPL-3.0-or-later
//! Puts the queue of `crates/downloads` together from what the host knows, and hands what it
//! tells to the page. The rules are the crate's.

use std::path::PathBuf;
use std::sync::Arc;

use moonreel_common::error::CommandError;
use moonreel_downloads::drivers::env::ToolEnv;
use moonreel_downloads::{
    DownloadEvent, DownloadItem, Downloads, DownloadsParts, Estimate, Files, ShowNames, StoredJobs,
    SystemDisk, Trash, Worker, WorkerParts, missing_tool,
};
use moonreel_engine::service::EngineService;
use moonreel_storage::Database;
use moonreel_storage::settings::SettingsStore;
use moonreel_tools::discovery::Discovery;
use moonreel_tools::distro;
use moonreel_tools::process::Processes;
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tokio::sync::mpsc;
use ts_rs::TS;

use crate::background::Input;
use crate::desktop::DesktopTrash;
use crate::engine::inherited;
use crate::events::{DOWNLOADS_CHANGED_EVENT, DOWNLOADS_QUEUE_EVENT, library_changed};
use crate::lifecycle;

pub type Events = mpsc::UnboundedReceiver<DownloadEvent>;

pub struct Places {
    pub home: PathBuf,
    pub scratch: PathBuf,
}

/// The modules that the downloads stand on.
pub struct Modules {
    pub engine: Arc<EngineService>,
    pub discovery: Arc<Discovery>,
    pub processes: Processes,
    pub database: Database,
    pub settings: Arc<SettingsStore>,
    pub names: Arc<dyn ShowNames>,
}

/// What the page is told before it adds anything.
#[derive(Debug, Serialize, TS)]
#[ts(export)]
pub struct DownloadEstimate {
    #[serde(flatten)]
    #[ts(flatten)]
    room: Estimate,
    /// `downloads.tool_missing`, with the command that installs it where there is one.
    tools_missing: Option<CommandError>,
}

pub async fn estimate(
    downloads: &Downloads,
    discovery: &Discovery,
    items: &[DownloadItem],
) -> DownloadEstimate {
    let mut tools_missing = missing_tool(discovery).await.map(CommandError::from);
    if tools_missing.is_some()
        && let Some(install) = distro::install_command().await
    {
        tools_missing = tools_missing.map(|error| {
            let error = error.with_param("command", install.command);
            error.with_param("family", install.family)
        });
    }
    DownloadEstimate {
        room: downloads.estimate(items).await,
        tools_missing,
    }
}

/// Needs a runtime. No job starts before the queue is told to begin.
pub fn start(modules: Modules, places: Places) -> (Downloads, Files, Events) {
    let Modules {
        engine,
        discovery,
        processes,
        database,
        settings,
        names,
    } = modules;
    let (told, events) = mpsc::unbounded_channel();
    let trash: Arc<dyn Trash> = Arc::new(DesktopTrash);
    let files = Files {
        database: database.clone(),
        settings: settings.clone(),
        names: names.clone(),
        trash: trash.clone(),
        events: told.clone(),
    };
    let store = Arc::new(StoredJobs {
        database,
        settings: settings.clone(),
    });
    let runner = Arc::new(Worker::new(WorkerParts {
        engine,
        discovery,
        processes,
        settings,
        jobs: store.clone(),
        env: ToolEnv {
            inherited: inherited(std::env::vars_os()),
            home: places.home,
            scratch: places.scratch,
        },
        trash,
    }));
    let downloads = Downloads::new(DownloadsParts {
        store,
        runner,
        names,
        disk: Arc::new(SystemDisk),
        events: told,
    });
    (downloads, files, events)
}

/// The events of the downloads (docs/03-architecture.md, Events).
pub fn forward_events(app: &AppHandle, mut told: Events) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        while let Some(event) = told.recv().await {
            lifecycle::hear(&app, Input::Downloads(Box::new(event.clone())));
            let sent = match event {
                DownloadEvent::Changed(changed) => app.emit(DOWNLOADS_CHANGED_EVENT, changed),
                DownloadEvent::Queue(summary) => app.emit(DOWNLOADS_QUEUE_EVENT, summary),
                DownloadEvent::Library(show) => {
                    library_changed(&app, Some(show));
                    Ok(())
                }
                // The page learns it from the job's state.
                DownloadEvent::Ended { .. } => Ok(()),
            };
            // An event that cannot be sent has no page to reach.
            drop(sent);
        }
    });
}
