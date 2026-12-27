// SPDX-License-Identifier: GPL-3.0-or-later

//! What has happened since there was last nothing left to do (docs/06-downloads.md, Batches):
//! whatever was added in between counts to the same batch. It is known only for this run of the
//! app.

use std::collections::{BTreeMap, BTreeSet};

use moonreel_storage::DownloadState;

use crate::job::{DownloadChanged, QueueSummary};
use crate::queue::DownloadEvent;

/// How far the batch is.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BatchProgress {
    /// Jobs that have their file.
    pub done: u32,
    /// Those, the ones that failed and the ones still to do.
    pub total: u32,
    /// Of all of it, what runs counted for as far as it is.
    pub percent: u8,
}

#[derive(Debug, Default)]
pub struct Batch {
    done: u32,
    failed: BTreeSet<i64>,
    /// How far each job that runs is, from 0 to 1.
    under_way: BTreeMap<i64, f64>,
}

impl Batch {
    /// Hears the events of the queue, in the order they come.
    pub fn hear(&mut self, event: &DownloadEvent) {
        match event {
            DownloadEvent::Changed(DownloadChanged { id, patch }) => {
                if matches!(
                    patch.state,
                    DownloadState::Resolving
                        | DownloadState::Downloading
                        | DownloadState::Finishing
                ) {
                    let progress = patch.progress.unwrap_or(0.0);
                    self.under_way.insert(*id, progress.clamp(0.0, 1.0));
                } else {
                    self.under_way.remove(id);
                }
                if patch.state != DownloadState::Failed {
                    self.failed.remove(id);
                }
            }
            DownloadEvent::Queue(queue) => {
                // One that was taken away says nothing more.
                let listed = |id: &i64| queue.order.contains(id);
                self.under_way.retain(|id, _| listed(id));
                self.failed.retain(listed);
                if queue.active == 0 && queue.waiting == 0 {
                    *self = Self::default();
                }
            }
            DownloadEvent::Ended { id, failed } => {
                self.under_way.remove(id);
                if *failed {
                    self.failed.insert(*id);
                } else {
                    self.done = self.done.saturating_add(1);
                }
            }
            DownloadEvent::Library(_) => {}
        }
    }

    pub fn progress(&self, queue: &QueueSummary) -> BatchProgress {
        let failed = u32::try_from(self.failed.len()).unwrap_or(u32::MAX);
        let over = self.done.saturating_add(failed);
        let total = over.saturating_add(queue.active.saturating_add(queue.waiting));
        let so_far = f64::from(over) + self.under_way.values().sum::<f64>();
        let percent = match total {
            0 => 0.0,
            total => (so_far * 100.0 / f64::from(total)).clamp(0.0, 100.0),
        };
        BatchProgress {
            done: self.done,
            total,
            // Between 0 and 100 by the line above.
            percent: percent as u8,
        }
    }
}
