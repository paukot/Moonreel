// SPDX-License-Identifier: GPL-3.0-or-later

//! The download jobs: their queue, its workers and the drivers of yt-dlp and ffmpeg
//! (docs/06-downloads.md).

mod batch;
mod disk;
pub mod drivers;
mod error;
mod files;
pub mod job;
mod naming;
mod parts;
pub mod progress;
mod queue;
pub mod retry;
mod store;
mod subtitles;
mod trash;
mod worker;

pub use batch::{Batch, BatchProgress, Notice, StopReason};
pub use disk::{Disk, Estimate, Space, SystemDisk, free_space};
pub use error::DownloadError;
pub use files::{DownloadedFile, Files, Rescan, template_example};
pub use job::{
    DownloadChanged, DownloadCommand, DownloadItem, DownloadJob, DownloadList, DownloadTarget,
    Enqueued, QueueSummary, RefusedItem,
};
pub use naming::{ShowTitles, as_a_file_name};
pub use parts::delete_job_folders;
pub use queue::{DownloadEvent, Downloads, DownloadsParts, ShowNames};
pub use store::{JobStore, QueueSettings, StoredJobs, own_temporary_folder};
pub use trash::{Trash, TrashError};
pub use worker::{
    Chosen, FinishOrder, Gate, Lengths, News, Order, Outcome, Replaced, Runner, Tell, Worker,
    WorkerParts, missing_tool,
};
