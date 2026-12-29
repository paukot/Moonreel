// SPDX-License-Identifier: GPL-3.0-or-later

//! Strictly read-only recursive filesystem watcher for configured local library roots
//! (docs/04-local-library.md, G70).
//!
//! Only watches for create/modify/remove/rename events on video and subtitle files, debounces
//! bursts, and notifies the host so an incremental scan can run. Never touches files on disk.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use tokio::sync::mpsc;

use crate::error::LibraryError;
use crate::parser::{is_subtitle_extension, is_video_extension};

/// Default debounce window before triggering an incremental rescan after filesystem activity.
pub const DEFAULT_DEBOUNCE: Duration = Duration::from_secs(3);

/// Active read-only watcher handle. Dropping it stops all filesystem watches.
pub struct LibraryWatcher {
    watcher: RecommendedWatcher,
    watched: HashSet<PathBuf>,
    _debouncer: tokio::task::JoinHandle<()>,
}

impl LibraryWatcher {
    /// Starts watching `roots` recursively and returns the watcher plus a debounced trigger channel.
    pub fn start(
        roots: &[PathBuf],
        debounce: Duration,
    ) -> Result<(Self, mpsc::UnboundedReceiver<()>), LibraryError> {
        let (raw_tx, mut raw_rx) = mpsc::unbounded_channel::<()>();
        let (out_tx, out_rx) = mpsc::unbounded_channel::<()>();

        let watcher = notify::recommended_watcher(move |res: notify::Result<Event>| {
            let Ok(event) = res else {
                return;
            };
            if is_relevant_event(&event) {
                let _ = raw_tx.send(());
            }
        })
        .map_err(|err| LibraryError::ScanIo(std::io::Error::other(err.to_string())))?;

        let debouncer = tokio::spawn(async move {
            while raw_rx.recv().await.is_some() {
                let sleep = tokio::time::sleep(debounce);
                tokio::pin!(sleep);
                loop {
                    tokio::select! {
                        biased;
                        more = raw_rx.recv() => {
                            if more.is_none() {
                                return;
                            }
                            sleep.as_mut().reset(tokio::time::Instant::now() + debounce);
                        }
                        () = &mut sleep => {
                            if out_tx.send(()).is_err() {
                                return;
                            }
                            break;
                        }
                    }
                }
            }
        });

        let mut handle = Self {
            watcher,
            watched: HashSet::new(),
            _debouncer: debouncer,
        };
        handle.set_roots(roots);
        Ok((handle, out_rx))
    }

    /// Reconciles the currently watched directory set against `roots`.
    pub fn set_roots(&mut self, roots: &[PathBuf]) {
        let desired: HashSet<PathBuf> = roots.iter().filter(|p| p.is_dir()).cloned().collect();

        for old in self
            .watched
            .difference(&desired)
            .cloned()
            .collect::<Vec<_>>()
        {
            if let Err(err) = self.watcher.unwatch(&old) {
                tracing::debug!(path = %old.display(), %err, "unwatch skipped");
            }
            self.watched.remove(&old);
        }

        for new_root in desired
            .difference(&self.watched)
            .cloned()
            .collect::<Vec<_>>()
        {
            match self.watcher.watch(&new_root, RecursiveMode::Recursive) {
                Ok(()) => {
                    self.watched.insert(new_root);
                }
                Err(err) => {
                    tracing::warn!(path = %new_root.display(), %err, "could not watch library root");
                }
            }
        }
    }
}

fn is_relevant_event(event: &Event) -> bool {
    if matches!(event.kind, EventKind::Access(_)) {
        return false;
    }
    event.paths.iter().any(|path| is_relevant_path(path))
}

fn is_relevant_path(path: &Path) -> bool {
    // Ignore hidden files/directories (e.g. `.Trash`, `.stfolder`, `.part`) by leaf name
    // without rejecting roots mounted under hidden ancestor paths like `/tmp/.tmp...` or `~/.local`.
    if path
        .file_name()
        .and_then(|n| n.to_str())
        .is_some_and(|name| name.starts_with('.'))
    {
        return false;
    }
    if path.is_dir() {
        return true;
    }
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    is_video_extension(ext) || is_subtitle_extension(ext)
}
