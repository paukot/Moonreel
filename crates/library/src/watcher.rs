// SPDX-License-Identifier: GPL-3.0-or-later

//! Strictly read-only recursive filesystem watcher for configured local library roots
//! (docs/04-local-library.md, G70).
//!
//! Only watches for create/modify/remove/rename events on video and subtitle files, gathers
//! them, and notifies the host so an incremental scan can run. Never touches files on disk.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::Duration;

use notify::event::ModifyKind;
use notify::{Event, EventKind, RecommendedWatcher, RecursiveMode, Watcher};
use tokio::sync::mpsc;
use tokio::time::Instant;

use crate::error::LibraryError;
use crate::parser::{is_subtitle_extension, is_video_extension};

/// When a scan follows what happens in the folders.
#[derive(Debug, Clone, Copy)]
pub struct Pace {
    /// Files that came, went or got another name: once nothing has happened for so long.
    pub quiet: Duration,
    /// The same where it is never quiet, counted from the first of them.
    pub quiet_at_most: Duration,
    /// Files that are written to, which a download does without a pause, for hours: counted from
    /// the first of them. Only their size is new.
    pub written: Duration,
}

impl Default for Pace {
    fn default() -> Self {
        Self {
            quiet: Duration::from_secs(3),
            quiet_at_most: Duration::from_secs(30),
            written: Duration::from_secs(5 * 60),
        }
    }
}

/// What happened to a file of the library.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Change {
    /// It came, went or got another name.
    Files,
    /// Something was written to it.
    Contents,
}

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
        pace: Pace,
    ) -> Result<(Self, mpsc::UnboundedReceiver<()>), LibraryError> {
        let (raw_tx, raw_rx) = mpsc::unbounded_channel::<Change>();
        let (out_tx, out_rx) = mpsc::unbounded_channel::<()>();

        let watcher = notify::recommended_watcher(move |res: notify::Result<Event>| {
            let Ok(event) = res else {
                return;
            };
            if let Some(change) = change_of(&event) {
                let _ = raw_tx.send(change);
            }
        })
        .map_err(|err| LibraryError::ScanIo(std::io::Error::other(err.to_string())))?;

        let debouncer = tokio::spawn(gather(raw_rx, out_tx, pace));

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

/// Asks for one scan for all the changes that belong together.
async fn gather(
    mut changes: mpsc::UnboundedReceiver<Change>,
    scans: mpsc::UnboundedSender<()>,
    pace: Pace,
) {
    while let Some(first) = changes.recv().await {
        let now = Instant::now();
        let mut due = match first {
            Change::Files => now + pace.quiet,
            Change::Contents => now + pace.written,
        };
        // From when on files came or went, and so when a scan has to follow at the latest.
        let mut latest = (first == Change::Files).then(|| now + pace.quiet_at_most);
        loop {
            tokio::select! {
                () = tokio::time::sleep_until(due) => break,
                change = changes.recv() => {
                    let now = Instant::now();
                    match change {
                        None => return,
                        Some(Change::Files) if latest.is_none() => {
                            latest = Some(now + pace.quiet_at_most);
                        }
                        Some(_) => {}
                    }
                    if let Some(latest) = latest {
                        due = latest.min(now + pace.quiet);
                    }
                }
            }
        }
        if scans.send(()).is_err() {
            return;
        }
    }
}

/// None for what a scan would not find: files that are read, and those that are no video or subtitle.
fn change_of(event: &Event) -> Option<Change> {
    match event.kind {
        EventKind::Access(_) => None,
        EventKind::Create(_) | EventKind::Remove(_) | EventKind::Modify(ModifyKind::Name(_)) => {
            event
                .paths
                .iter()
                .any(|path| is_relevant_path(path))
                .then_some(Change::Files)
        }
        _ => event
            .paths
            .iter()
            .any(|path| is_media(path))
            .then_some(Change::Contents),
    }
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
    path.is_dir() || is_media(path)
}

fn is_media(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    is_video_extension(ext) || is_subtitle_extension(ext)
}

#[cfg(test)]
#[path = "watcher_test.rs"]
mod watcher_test;
