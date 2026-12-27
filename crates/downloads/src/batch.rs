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
    /// Those, the ones that failed and the ones still to do, without any that is paused by hand
    /// until it goes on.
    pub total: u32,
    /// Of all of it, what runs counted for as far as it is.
    pub percent: u8,
}

/// What to tell the user once the downloads go no further by themselves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    Done { done: u32, failed: u32 },
    Stopped(StopReason),
}

/// Why the queue paused itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    DiskFull,
    Failures,
    Other,
}

impl StopReason {
    fn of(code: &str) -> Self {
        if code == "downloads.disk_full" {
            Self::DiskFull
        } else if code.starts_with("engine.") {
            // Only the engine's failures stop a queue by coming in a row.
            Self::Failures
        } else {
            Self::Other
        }
    }
}

#[derive(Debug, Default)]
pub struct Batch {
    continues: bool,
    done: u32,
    failed: BTreeSet<i64>,
    /// How far each job that runs is, from 0 to 1.
    under_way: BTreeMap<i64, f64>,
    /// How many jobs had been paused by hand before this batch began: those are not part of it.
    paused_before: Option<u32>,
    /// A job has ended since the last summary that went on.
    has_ended: bool,
}

impl Batch {
    /// Hears the events of the queue, in the order they come.
    pub fn hear(&mut self, event: &DownloadEvent) -> Option<Notice> {
        let mut notice = None;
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
                // Fewer than before, when one of them goes on again or is taken away.
                let before = self
                    .paused_before
                    .unwrap_or(u32::MAX)
                    .min(queue.paused_jobs);
                self.paused_before = Some(before);
                // What stops the queue decides: a job of this batch that was paused by hand,
                // where no other has ended since it last went on, is still to be done.
                let waits_for_the_user = queue.paused_jobs > before && !self.has_ended;
                notice = self.notice(queue, waits_for_the_user);
                if queue.continues() {
                    self.has_ended = false;
                }
                if queue.active == 0 && queue.waiting == 0 && !waits_for_the_user {
                    *self = Self::default();
                }
            }
            DownloadEvent::Ended { id, failed } => {
                self.has_ended = true;
                self.under_way.remove(id);
                if *failed {
                    self.failed.insert(*id);
                } else {
                    self.done = self.done.saturating_add(1);
                }
            }
            DownloadEvent::Library(_) => {}
        }
        notice
    }

    fn notice(&mut self, queue: &QueueSummary, waits_for_the_user: bool) -> Option<Notice> {
        let went_on = std::mem::replace(&mut self.continues, queue.continues());
        if !went_on || self.continues {
            return None;
        }
        if queue.paused {
            // By hand, there is nothing to tell the one who did it.
            let error = queue.paused_by.as_ref()?;
            return Some(Notice::Stopped(StopReason::of(&error.code)));
        }
        if waits_for_the_user {
            return None;
        }
        let (done, failed) = (self.done, self.failures());
        (done > 0 || failed > 0).then_some(Notice::Done { done, failed })
    }

    fn failures(&self) -> u32 {
        u32::try_from(self.failed.len()).unwrap_or(u32::MAX)
    }

    pub fn progress(&self, queue: &QueueSummary) -> BatchProgress {
        let failed = self.failures();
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
