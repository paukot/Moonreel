// SPDX-License-Identifier: GPL-3.0-or-later

//! Installs and removes Moonreel's own copies of tools, and says what is there
//! (docs/11-platforms-and-packaging.md, Managed installs).

use std::collections::HashMap;
use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use moonreel_common::error::CommandError;
use moonreel_common::install_kind::InstallKind;
use moonreel_updates::Updates;
use serde::Serialize;
use tokio::sync::{mpsc, watch};
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;
use ts_rs::TS;

use crate::discovery::Discovery;
use crate::managed::{ManagedTool, Store};

mod chosen;
mod error;
#[cfg(feature = "managed")]
mod install;
#[cfg(feature = "managed")]
mod running;
mod status;

pub use error::SetupError;
pub use status::{
    ManagedCopy, NoDownload, SetupStatus, SetupTool, SystemCommand, ToolDownload, ToolList,
    ToolOrigin, ToolPlace, ToolStatus,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum SetupPhase {
    /// Looks what has to be downloaded. That can mean to get the signed list first.
    Preparing,
    /// The checksum is taken while the bytes arrive.
    Downloading,
    Unpacking,
    Testing,
    Done,
    Failed,
    Cancelled,
}

/// `moonreel://setup/progress`. The last one of an installation is `done`, `failed` or
/// `cancelled`.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct SetupProgress {
    pub tool: ManagedTool,
    pub phase: SetupPhase,
    /// Of the download, in bytes. Both are 0 before it.
    #[ts(type = "number")]
    pub received: u64,
    #[ts(type = "number")]
    pub total: u64,
    /// Only with `failed`.
    pub error: Option<CommandError>,
}

pub type SetupProgresses = mpsc::UnboundedReceiver<SetupProgress>;

pub struct SetupParts {
    pub updates: Option<Arc<Updates>>,
    /// Has to look into the same store.
    pub discovery: Arc<Discovery>,
    pub store: Store,
    pub kind: InstallKind,
    /// Whether the settings ask for mpv from a Flatpak.
    pub wants_flatpak: Box<dyn Fn() -> bool + Send + Sync>,
    /// The free bytes where the store is.
    pub free_space: fn(&Path) -> io::Result<u64>,
}

struct Run {
    cancel: CancellationToken,
    /// Closed when the installation has ended.
    latest: watch::Receiver<SetupProgress>,
}

pub struct Setup {
    parts: SetupParts,
    runs: Mutex<HashMap<ManagedTool, Run>>,
    /// How the last installation of a tool ended, if badly, until the next one.
    failed: Mutex<HashMap<ManagedTool, CommandError>>,
    /// Held while a copy is put in its place or deleted.
    changing: tokio::sync::Mutex<()>,
    changed: watch::Sender<()>,
    #[cfg_attr(
        not(feature = "managed"),
        expect(dead_code, reason = "nothing is installed")
    )]
    progress: mpsc::UnboundedSender<SetupProgress>,
    tasks: TaskTracker,
    closing: CancellationToken,
}

impl Setup {
    /// Asks nobody and looks for nothing yet.
    pub async fn open(parts: SetupParts) -> (Arc<Self>, SetupProgresses) {
        let (progress, told) = mpsc::unbounded_channel();
        let store = parts.store.clone();
        // Nothing that is deleted here is worth keeping the app closed for.
        let _ = tokio::task::spawn_blocking(move || store.clean_up()).await;
        let setup = Self {
            parts,
            runs: Mutex::default(),
            failed: Mutex::default(),
            changing: tokio::sync::Mutex::default(),
            changed: watch::Sender::new(()),
            progress,
            tasks: TaskTracker::new(),
            closing: CancellationToken::new(),
        };
        (Arc::new(setup), told)
    }

    /// Changes whenever a copy of Moonreel has come or gone, and when every tool was looked for
    /// again: one of the system may have.
    pub fn changed(&self) -> watch::Receiver<()> {
        self.changed.subscribe()
    }

    /// Begins to install the version of the signed list, or joins the installation that runs.
    /// How it ends is told as progress and stays in the status.
    pub fn install(self: &Arc<Self>, tool: ManagedTool) -> Result<(), SetupError> {
        #[cfg(not(feature = "managed"))]
        return Err(SetupError::Unsupported(tool));
        #[cfg(feature = "managed")]
        {
            if !self
                .parts
                .updates
                .as_ref()
                .is_some_and(|updates| updates.trusts_a_list())
            {
                return Err(SetupError::NoList(tool));
            }
            let mut runs = lock(&self.runs);
            if self.closing.is_cancelled() || runs.contains_key(&tool) {
                return Ok(());
            }
            let first = SetupProgress {
                tool,
                phase: SetupPhase::Preparing,
                received: 0,
                total: 0,
                error: None,
            };
            let (sender, latest) = watch::channel(first);
            let cancel = self.closing.child_token();
            runs.insert(
                tool,
                Run {
                    cancel: cancel.clone(),
                    latest,
                },
            );
            drop(runs);
            lock(&self.failed).remove(&tool);
            let running = running::Running::begin(self.clone(), sender);
            self.tasks.spawn(async move {
                let result = install::run(&running, tool, &cancel).await;
                running.end(result);
            });
            Ok(())
        }
    }

    /// Does nothing when no installation of it runs, or when it is over but for the renaming.
    pub fn cancel(&self, tool: ManagedTool) {
        if let Some(run) = lock(&self.runs).get(&tool) {
            run.cancel.cancel();
        }
    }

    /// Deletes Moonreel's own copy. `downloads_run`: also when they would only go on later by
    /// themselves.
    pub async fn remove(&self, tool: ManagedTool, downloads_run: bool) -> Result<(), SetupError> {
        let is_for_downloads = matches!(tool, ManagedTool::YtDlp | ManagedTool::Ffmpeg);
        if is_for_downloads && downloads_run {
            return Err(SetupError::InUse(tool));
        }
        self.cancel(tool);
        let latest = lock(&self.runs).get(&tool).map(|run| run.latest.clone());
        if let Some(mut latest) = latest {
            // Until its sender is dropped.
            while latest.changed().await.is_ok() {}
        }
        let _changing = self.changing.lock().await;
        let store = self.parts.store.clone();
        let removed = tokio::task::spawn_blocking(move || store.remove(tool)).await;
        lock(&self.failed).remove(&tool);
        // Also after an error, which may come after the copy was let go.
        self.look_again(tool).await;
        match removed {
            Ok(removed) => removed.map_err(|error| SetupError::Remove(tool, error)),
            Err(_) => Err(SetupError::Stopped(tool)),
        }
    }

    /// Ends every installation. For the end of the app.
    pub async fn close(&self) {
        self.closing.cancel();
        self.tasks.close();
        self.tasks.wait().await;
    }

    async fn look_again(&self, tool: ManagedTool) {
        for program in tool.programs() {
            self.parts.discovery.forget(*program).await;
        }
        self.changed.send_replace(());
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
