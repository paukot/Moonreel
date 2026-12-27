// SPDX-License-Identifier: GPL-3.0-or-later
//! Puts the queue of `crates/downloads` together from what the host knows, and hands what it
//! tells to the page. The rules are the crate's.

use std::path::PathBuf;
use std::sync::Arc;

use moonreel_downloads::drivers::env::ToolEnv;
use moonreel_downloads::{
    DownloadEvent, Downloads, DownloadsParts, ShowNames, StoredJobs, Worker, WorkerParts,
};
use moonreel_engine::service::EngineService;
use moonreel_storage::Database;
use moonreel_storage::settings::SettingsStore;
use moonreel_tools::discovery::Discovery;
use moonreel_tools::process::Processes;
use tauri::{AppHandle, Emitter};
use tokio::sync::mpsc;

use crate::engine::inherited;
use crate::events::{DOWNLOADS_CHANGED_EVENT, DOWNLOADS_QUEUE_EVENT};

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

/// Needs a runtime. No job starts before the queue is told to begin.
pub fn start(modules: Modules, places: Places) -> (Downloads, Events) {
    let Modules {
        engine,
        discovery,
        processes,
        database,
        settings,
        names,
    } = modules;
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
            inherited: inherited(),
            home: places.home,
            scratch: places.scratch,
        },
    }));
    let (events, told) = mpsc::unbounded_channel();
    let downloads = Downloads::new(DownloadsParts {
        store,
        runner,
        names,
        events,
    });
    (downloads, told)
}

/// The events of the downloads (docs/03-architecture.md, Events).
pub fn forward_events(app: &AppHandle, mut told: Events) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        while let Some(event) = told.recv().await {
            // An event that cannot be sent has no page to reach.
            let _ = match event {
                DownloadEvent::Changed(changed) => app.emit(DOWNLOADS_CHANGED_EVENT, changed),
                DownloadEvent::Queue(summary) => app.emit(DOWNLOADS_QUEUE_EVENT, summary),
            };
        }
    });
}
