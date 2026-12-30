// SPDX-License-Identifier: GPL-3.0-or-later

//! Local-library runtime coordination: bounded thumbnail extraction, single-flight scan locking,
//! and root-configuration change notifications.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use tokio::sync::{Semaphore, watch};

/// Coordinates concurrent local-library background work inside `AppState`.
pub struct LocalRuntime {
    thumb_limit: Arc<Semaphore>,
    scan_in_progress: AtomicBool,
    roots_generation: watch::Sender<u64>,
    /// The setting `library.watch_folders`, as the watcher last heard it.
    watches: AtomicBool,
}

impl Default for LocalRuntime {
    fn default() -> Self {
        Self::new()
    }
}

impl LocalRuntime {
    pub fn new() -> Self {
        Self {
            thumb_limit: Arc::new(Semaphore::new(3)),
            scan_in_progress: AtomicBool::new(false),
            roots_generation: watch::Sender::new(0),
            watches: AtomicBool::new(false),
        }
    }

    /// Bounds concurrent local episode thumbnail extractions.
    pub fn thumb_limit(&self) -> Arc<Semaphore> {
        self.thumb_limit.clone()
    }

    /// Attempts to claim the single active library scan slot, returning an RAII guard that
    /// releases it automatically on drop (including panic or future cancellation).
    pub fn try_begin_scan(&self) -> Option<ScanGuard<'_>> {
        self.scan_in_progress
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .ok()
            .map(|_| ScanGuard {
                flag: &self.scan_in_progress,
            })
    }

    /// Tells the folder watcher when it is switched on or off.
    pub fn set_watches(&self, watches: bool) {
        if self.watches.swap(watches, Ordering::SeqCst) != watches {
            self.notify_roots_changed();
        }
    }

    /// Signals the background folder watcher to reload enabled roots.
    pub fn notify_roots_changed(&self) {
        let next = self.roots_generation.borrow().wrapping_add(1);
        let _ = self.roots_generation.send(next);
    }

    /// Subscribes to library root configuration changes.
    pub fn roots_changes(&self) -> watch::Receiver<u64> {
        self.roots_generation.subscribe()
    }
}

/// RAII guard that releases `LocalRuntime::scan_in_progress` when dropped (including on panic or
/// future cancellation).
pub struct ScanGuard<'a> {
    flag: &'a AtomicBool,
}

impl Drop for ScanGuard<'_> {
    fn drop(&mut self) {
        self.flag.store(false, Ordering::SeqCst);
    }
}
