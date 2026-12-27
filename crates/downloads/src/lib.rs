// SPDX-License-Identifier: GPL-3.0-or-later

//! The download jobs: their queue, its workers and the drivers of yt-dlp and ffmpeg
//! (docs/06-downloads.md).

pub mod drivers;
mod error;
pub mod job;
mod parts;
pub mod progress;
mod queue;
pub mod retry;
mod store;
mod worker;

pub use error::DownloadError;
pub use job::{
    DownloadChanged, DownloadCommand, DownloadItem, DownloadJob, DownloadList, DownloadTarget,
    Enqueued, QueueSummary, RefusedItem,
};
pub use queue::{DownloadEvent, Downloads, DownloadsParts, ShowNames};
pub use store::{JobStore, QueueSettings, StoredJobs};
pub use worker::{Chosen, News, Order, Outcome, Runner, Tell, Worker, WorkerParts};
