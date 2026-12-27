// SPDX-License-Identifier: GPL-3.0-or-later

//! What a job is, which states it can go through, and how the page sees it.

use std::collections::BTreeMap;

use moonreel_common::error::CommandError;
use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode, QualityPref};
use moonreel_storage::settings::SubtitleHandling;
use moonreel_storage::{DownloadRow, DownloadState, DownloadTool, SubtitleWarning};
pub use moonreel_storage::{DownloadState as JobState, DownloadTool as Tool};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::progress::{Progress, part};
use crate::retry;

/// What can happen to a job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Event {
    /// A slot is free.
    Start,
    /// Its turn has come, and an earlier run has downloaded it already.
    StartFinished,
    LinksFound,
    Downloaded,
    /// The file is in its place.
    Placed,
    /// What there is of it is no good. One that is paused stays so.
    StartOver,
    /// Back to the queue: to be tried again, or because the queue or the app stops.
    Requeue,
    GiveUp,
    Pause,
    Resume,
    Retry,
    Cancel,
}

/// The table of docs/06-downloads.md, States. None where the event means nothing: then nothing
/// happens, so a command that comes twice or too late does no harm.
pub fn next(state: JobState, event: Event) -> Option<JobState> {
    use JobState::*;
    let is_active = matches!(state, Resolving | Downloading | Finishing);
    match (state, event) {
        (Queued, Event::Start) => Some(Resolving),
        (Queued, Event::StartFinished) => Some(Finishing),
        // Twice when yt-dlp leaves the stream to ffmpeg.
        (Resolving | Downloading, Event::LinksFound) => Some(Downloading),
        (Downloading, Event::Downloaded) => Some(Finishing),
        // It was paused or put back when the file was all but there.
        (Finishing | Paused | Queued, Event::Placed) => Some(Completed),
        (_, Event::Requeue) if is_active => Some(Queued),
        (_, Event::GiveUp) if is_active => Some(Failed),
        (_, Event::Pause) if is_active || state == Queued => Some(Paused),
        (Paused, Event::Resume) | (Failed, Event::Retry) => Some(Queued),
        (Completed | Cancelled, Event::Cancel | Event::StartOver) => None,
        (Paused, Event::StartOver) => Some(Paused),
        (_, Event::StartOver) => Some(Queued),
        (_, Event::Cancel) => Some(Cancelled),
        _ => None,
    }
}

/// One episode to download, as the page asks for it. A show without an AniList ID is given one
/// first, by `catalog_identify`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize, TS)]
#[ts(export)]
pub struct DownloadItem {
    pub anilist_id: AnilistId,
    pub episode: EpisodeNumber,
    pub mode: Mode,
    pub quality: QualityPref,
    pub subtitles: SubtitleHandling,
}

/// What `downloads_enqueue` answers.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct Enqueued {
    pub added: Vec<DownloadJob>,
    pub refused: Vec<RefusedItem>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct RefusedItem {
    pub anilist_id: AnilistId,
    pub episode: EpisodeNumber,
    pub mode: Mode,
    pub error: CommandError,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum DownloadTarget {
    All,
    Job(i64),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum DownloadCommand {
    /// For all of them: nothing more is started, and what runs goes back into the queue.
    Pause,
    /// For all of them: the queue goes on. A job that was paused by itself stays so.
    Resume,
    Cancel,
    Retry,
    /// Means nothing for all of them.
    MoveToTop,
    /// Takes completed jobs off the list. Their files stay.
    ClearFinished,
    /// After `downloads.file_exists`: the file that has the name is the episode.
    AddToLibrary,
    /// After `downloads.file_exists`: the file that has the name goes to the trash. Where there is
    /// none it is overwritten.
    Replace,
    /// For a dub that failed: downloads the sub instead.
    UseSub,
    /// After `downloads.output_invalid` with its two lengths: the file is kept as it is, and marked
    /// as incomplete.
    Keep,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct DownloadJob {
    pub id: i64,
    pub episode: EpisodeNumber,
    pub quality: QualityPref,
    pub subtitles: SubtitleHandling,
    #[serde(flatten)]
    #[ts(flatten)]
    pub status: DownloadStatus,
}

/// The part of a job that changes.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct DownloadStatus {
    /// Changes when a wrong match is corrected, and the title with it.
    pub anilist_id: AnilistId,
    /// Of the show, in the language that was set when the job was added.
    pub title: String,
    /// Changes when the sub is taken for a dub that failed.
    pub mode: Mode,
    pub state: DownloadState,
    /// Known once it downloads. A job of ffmpeg starts over after a pause.
    pub tool: Option<DownloadTool>,
    /// 0 to 1. None when nothing says how much there is.
    pub progress: Option<f64>,
    pub received_bytes: u64,
    /// Often an estimate.
    pub total_bytes: Option<u64>,
    pub fragments_done: Option<u32>,
    pub fragments_total: Option<u32>,
    pub speed_bps: Option<u64>,
    pub eta_seconds: Option<u64>,
    pub quality_actual: Option<String>,
    pub subtitle_warning: Option<SubtitleWarning>,
    /// How often it has failed since the user last asked for it.
    pub attempts: u32,
    /// Why it failed. On a job in the queue, why it has to be tried again.
    pub error: Option<CommandError>,
    /// When it is tried again, in Unix seconds.
    pub retry_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct DownloadChanged {
    pub id: i64,
    pub patch: DownloadStatus,
}

/// What `downloads_list` answers, in the order of the queue.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct DownloadList {
    pub jobs: Vec<DownloadJob>,
    pub queue: QueueSummary,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct QueueSummary {
    pub paused: bool,
    /// Why the queue has paused itself, in this run of the app.
    pub paused_by: Option<CommandError>,
    /// In the queue, waiting for a retry included.
    pub waiting: u32,
    pub active: u32,
    pub paused_jobs: u32,
    pub failed: u32,
    pub completed: u32,
    /// The IDs of all jobs.
    pub order: Vec<i64>,
}

impl QueueSummary {
    /// Whether there is something left to download without the user doing anything: a job runs,
    /// or one waits, for a retry too, in a queue that is not paused.
    pub fn continues(&self) -> bool {
        self.active > 0 || (self.waiting > 0 && !self.paused)
    }

    pub(crate) fn count(&mut self, id: i64, state: DownloadState) {
        self.order.push(id);
        *match state {
            DownloadState::Queued => &mut self.waiting,
            DownloadState::Resolving | DownloadState::Downloading | DownloadState::Finishing => {
                &mut self.active
            }
            DownloadState::Paused => &mut self.paused_jobs,
            DownloadState::Failed => &mut self.failed,
            DownloadState::Completed => &mut self.completed,
            // Not on the list any more.
            DownloadState::Cancelled => return,
        } += 1;
    }
}

pub(crate) fn describe(
    row: &DownloadRow,
    live: &Progress,
    error: Option<&CommandError>,
) -> DownloadJob {
    DownloadJob {
        id: row.id,
        episode: row.episode.clone(),
        quality: row.quality,
        subtitles: row.subtitles,
        status: DownloadStatus {
            anilist_id: row.anilist_id,
            title: row.title.clone(),
            mode: row.mode,
            state: row.state,
            tool: row.tool,
            progress: if row.downloaded {
                Some(1.0)
            } else {
                // After a restart there is only what was stored.
                let bytes = |bytes: u64| bytes as f64;
                let received = Some(row.received_bytes).filter(|received| *received > 0);
                let stored = || part(received.map(bytes), row.total_bytes.map(bytes));
                live.fraction.or_else(stored)
            },
            received_bytes: row.received_bytes,
            total_bytes: row.total_bytes,
            fragments_done: live.fragments_done,
            fragments_total: live.fragments_total,
            speed_bps: live.speed_bps,
            eta_seconds: live.eta_seconds,
            quality_actual: row.quality_actual.clone(),
            subtitle_warning: row.subtitle_warning,
            attempts: row.attempts,
            error: error.cloned(),
            retry_at: row.not_before,
        },
    }
}

/// The stored error of a job, without the detail, which is not stored.
pub(crate) fn error_of(row: &DownloadRow) -> Option<CommandError> {
    let code = row.error_code.as_deref()?;
    let params = row.error_params.as_deref();
    let params = params.and_then(|text| serde_json::from_str::<BTreeMap<_, _>>(text).ok());
    let mut error = CommandError::new(code);
    error.params = params.unwrap_or_default();
    error.retryable = retry::is_worth_it(code);
    Some(error)
}

pub(crate) fn store_error(row: &mut DownloadRow, error: Option<&CommandError>) {
    row.error_code = error.map(|error| error.code.clone());
    row.error_params = error.and_then(|error| serde_json::to_string(&error.params).ok());
}
