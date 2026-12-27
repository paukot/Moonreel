// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used, clippy::panic)]

//! The rules of the queue on a stopped clock. The runs do what a test tells them, and the store
//! is a list, since a database keeps its own time.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode, QualityPref};
use moonreel_common::time::unix_now;
use moonreel_downloads::job::{JobState, Tool};
use moonreel_downloads::progress::Progress;
use moonreel_downloads::{
    Batch, Chosen, Disk, DownloadCommand, DownloadError, DownloadEvent, DownloadItem, DownloadJob,
    DownloadList, DownloadTarget, Downloads, DownloadsParts, FinishOrder, Gate, JobStore, Lengths,
    News, Notice, Order, Outcome, QueueSettings, QueueSummary, Replaced, Runner, ShowNames,
    ShowTitles, StopReason, Tell,
};
use moonreel_engine::EngineError;
use moonreel_storage::settings::SubtitleHandling;
use moonreel_storage::settings::template::Template;
use moonreel_storage::{
    Conflict, DownloadFile, DownloadRow, FileSubtitles, Incomplete, NewDownload, NewFile, Placing,
    StorageError, SubtitleWarning,
};
use tempfile::TempDir;
use tokio::sync::{mpsc, oneshot};
use tokio::time::{Instant, advance};
use tokio_util::sync::CancellationToken;

struct Store {
    rows: Mutex<Vec<DownloadRow>>,
    files: Mutex<Vec<DownloadFile>>,
    settings: Mutex<QueueSettings>,
    /// Nothing can be written, as in a database of a newer version.
    fails: AtomicBool,
    is_unreadable: AtomicBool,
}

impl Store {
    fn result(&self) -> Result<(), StorageError> {
        if self.fails.load(Ordering::Relaxed) {
            return Err(StorageError::NewerSchema { found: 9, known: 7 });
        }
        Ok(())
    }
}

#[async_trait]
impl JobStore for Store {
    fn settings(&self) -> QueueSettings {
        self.settings.lock().unwrap().clone()
    }

    async fn set_paused(&self, paused: bool) -> Result<(), StorageError> {
        self.result()?;
        self.settings.lock().unwrap().paused = paused;
        Ok(())
    }

    async fn requeue(&self) -> Result<(), StorageError> {
        use JobState::*;
        self.result()?;
        for row in self.rows.lock().unwrap().iter_mut() {
            if matches!(row.state, Resolving | Downloading | Finishing) {
                row.state = Queued;
            }
        }
        Ok(())
    }

    async fn read(&self) -> Result<Vec<DownloadRow>, StorageError> {
        if self.is_unreadable.load(Ordering::Relaxed) {
            return Err(StorageError::NewerSchema { found: 9, known: 7 });
        }
        Ok(self.rows.lock().unwrap().clone())
    }

    async fn add(&self, jobs: &[NewDownload]) -> Result<Vec<DownloadRow>, StorageError> {
        self.result()?;
        let mut rows = self.rows.lock().unwrap();
        let first = rows.iter().map(|row| row.id).max().unwrap_or_default() + 1;
        let new: Vec<_> = (first..).zip(jobs).map(|(id, job)| row(id, job)).collect();
        rows.extend(new.clone());
        Ok(new)
    }

    async fn save(&self, row: &DownloadRow) -> Result<(), StorageError> {
        self.result()?;
        let mut rows = self.rows.lock().unwrap();
        let known = rows.iter_mut().find(|known| known.id == row.id).unwrap();
        // As the real one.
        let anilist_id = known.anilist_id;
        *known = DownloadRow {
            anilist_id,
            ..row.clone()
        };
        Ok(())
    }

    async fn complete(&self, row: &DownloadRow, file: &NewFile) -> Result<(), StorageError> {
        self.save(row).await?;
        let mut files = self.files.lock().unwrap();
        let key = |file: &NewFile| (file.anilist_id, file.episode.clone(), file.mode);
        files.retain(|known| key(&known.file) != key(file));
        files.push(known(file.clone()));
        Ok(())
    }

    async fn files(&self) -> Result<Vec<DownloadFile>, StorageError> {
        Ok(self.files.lock().unwrap().clone())
    }

    async fn put_in_order(&self, ids: &[i64]) -> Result<(), StorageError> {
        self.result()?;
        let place = |row: &DownloadRow| ids.iter().position(|id| *id == row.id);
        self.rows.lock().unwrap().sort_by_key(place);
        Ok(())
    }

    async fn delete(&self, id: i64) -> Result<(), StorageError> {
        self.result()?;
        self.rows.lock().unwrap().retain(|row| row.id != id);
        Ok(())
    }
}

fn known(file: NewFile) -> DownloadFile {
    DownloadFile {
        id: 1,
        file,
        missing: false,
        added_at: 5,
    }
}

fn row(id: i64, job: &NewDownload) -> DownloadRow {
    DownloadRow {
        id,
        anilist_id: job.anilist_id,
        title: job.title.clone(),
        episode: job.episode.clone(),
        mode: job.mode,
        quality: job.quality,
        subtitles: job.subtitles,
        state: JobState::Queued,
        tool: None,
        received_bytes: 0,
        total_bytes: None,
        quality_actual: None,
        attempts: 0,
        error_code: None,
        error_params: None,
        not_before: None,
        downloaded: false,
        temp_dir: job.temp_dir.clone(),
        target_path: job.target_path.clone(),
        placing: None,
        subtitle_warning: None,
        was_invalid: false,
        keeps_anyway: false,
        conflict: None,
        created_at: 5,
    }
}

/// A run, in the hands of the test.
struct Going {
    order: Order,
    tell: Tell,
    stop: CancellationToken,
    end: oneshot::Sender<Outcome>,
}

impl Going {
    fn start(&self, tool: Tool) {
        self.start_in(tool, "720p");
    }

    fn start_in(&self, tool: Tool, quality: &str) {
        (self.tell)(News::Started(Some(Chosen {
            tool,
            quality: quality.into(),
        })));
    }

    fn progress(&self, received: u64) {
        (self.tell)(News::Progress(Progress {
            received,
            total: Some(1000),
            fraction: Some(received as f64 / 1000.0),
            speed_bps: Some(10),
            ..Progress::default()
        }));
    }

    fn end(self, outcome: Outcome) {
        self.end.send(outcome).unwrap();
    }

    fn fail(self, error: DownloadError) {
        self.end(Outcome::Failed(error));
    }
}

/// A finish, in the hands of the test.
struct Ending {
    order: FinishOrder,
    gate: Gate,
    stop: CancellationToken,
    end: oneshot::Sender<Outcome>,
}

impl Ending {
    fn target(&self) -> PathBuf {
        self.order.row.target_path.clone().into()
    }

    /// Passes the gate and moves a file of nine bytes to where it belongs.
    async fn put(&self) -> Placing {
        let placing = Placing {
            size_bytes: 9,
            subtitles: FileSubtitles::None,
            sidecar: None,
            incomplete: None,
        };
        assert!((self.gate)(placing.clone()).await.unwrap());
        fs::create_dir_all(self.target().parent().unwrap()).unwrap();
        fs::write(self.target(), "the video").unwrap();
        let row = &self.order.row;
        let folder = Path::new(&row.temp_dir).join(format!("moonreel-{}", row.id));
        fs::remove_file(folder.join("video.mp4")).ok();
        placing
    }

    fn end(self, outcome: Outcome) {
        self.end.send(outcome).unwrap();
    }
}

/// Hands every run to the test. A run whose end is dropped panics.
struct Script {
    runs: mpsc::UnboundedSender<Going>,
    finishes: mpsc::UnboundedSender<Ending>,
    /// A finish that is stopped ends only when the test says so.
    holds: Arc<AtomicBool>,
}

#[async_trait]
impl Runner for Script {
    async fn run(&self, order: Order, stop: CancellationToken, tell: Tell) -> Outcome {
        let (end, ended) = oneshot::channel();
        let going = Going {
            order,
            tell,
            stop,
            end,
        };
        self.runs.send(going).ok();
        ended.await.unwrap()
    }

    async fn finish(&self, order: FinishOrder, stop: CancellationToken, gate: Gate) -> Outcome {
        let (end, ended) = oneshot::channel();
        let ending = Ending {
            order,
            gate,
            stop: stop.clone(),
            end,
        };
        self.finishes.send(ending).ok();
        let holds = self.holds.load(Ordering::Relaxed);
        tokio::select! {
            outcome = ended => outcome.unwrap(),
            () = stop.cancelled(), if !holds => Outcome::Stopped,
        }
    }
}

struct Names;

#[async_trait]
impl ShowNames for Names {
    async fn titles(&self, show: AnilistId) -> ShowTitles {
        // The last two are called the same.
        let title = if show.0 >= 90 {
            "Same".into()
        } else {
            format!("Show {}", show.0)
        };
        ShowTitles {
            title,
            ..ShowTitles::default()
        }
    }

    async fn lengths(&self, _: AnilistId, _: &EpisodeNumber) -> Lengths {
        Lengths {
            exact: None,
            usual: Some(1440.0),
        }
    }
}

struct Room(AtomicU64);

#[async_trait]
impl Disk for Room {
    async fn free(&self, _: &Path) -> Option<u64> {
        Some(self.0.load(Ordering::Relaxed))
    }
}

struct Stage {
    downloads: Downloads,
    store: Arc<Store>,
    runs: mpsc::UnboundedReceiver<Going>,
    finishes: mpsc::UnboundedReceiver<Ending>,
    holds: Arc<AtomicBool>,
    room: Arc<Room>,
    events: mpsc::UnboundedReceiver<DownloadEvent>,
    folder: Arc<TempDir>,
}

fn item(show: u32, episode: u32) -> DownloadItem {
    DownloadItem {
        anilist_id: AnilistId(show),
        episode: EpisodeNumber(episode.to_string()),
        mode: Mode::Sub,
        quality: QualityPref::Best,
        subtitles: SubtitleHandling::Embed,
    }
}

impl Stage {
    /// With the jobs of an earlier run.
    fn with(rows: Vec<DownloadRow>) -> Self {
        let (store, folder) = Self::last_run(rows);
        Self::on(store, folder)
    }

    /// What a run of the app has left behind.
    fn last_run(rows: Vec<DownloadRow>) -> (Arc<Store>, Arc<TempDir>) {
        let folder = Arc::new(TempDir::new().unwrap());
        let temp_dir = folder.path().to_string_lossy().into_owned();
        let settings = QueueSettings {
            parallel: 2,
            retries: 3,
            paused: false,
            temp_dir: temp_dir.clone(),
            folder: folder.path().join("videos").to_string_lossy().into_owned(),
            template: Template::default(),
            least_free: 2_000_000_000,
        };
        let rows = rows.into_iter().map(|row| DownloadRow {
            temp_dir: temp_dir.clone(),
            ..row
        });
        let store = Store {
            rows: Mutex::new(rows.collect()),
            files: Mutex::default(),
            settings: Mutex::new(settings),
            fails: AtomicBool::new(false),
            is_unreadable: AtomicBool::new(false),
        };
        (Arc::new(store), folder)
    }

    fn on(store: Arc<Store>, folder: Arc<TempDir>) -> Self {
        let stage = Self::unbegun(store, folder);
        stage.downloads.begin();
        stage
    }

    /// A queue that was never told to begin.
    fn unbegun(store: Arc<Store>, folder: Arc<TempDir>) -> Self {
        let (going, runs) = mpsc::unbounded_channel();
        let (ending, finishes) = mpsc::unbounded_channel();
        let holds = Arc::new(AtomicBool::new(false));
        let room = Arc::new(Room(AtomicU64::new(u64::MAX)));
        let (events, heard) = mpsc::unbounded_channel();
        let downloads = Downloads::new(DownloadsParts {
            store: store.clone(),
            runner: Arc::new(Script {
                runs: going,
                finishes: ending,
                holds: holds.clone(),
            }),
            names: Arc::new(Names),
            disk: room.clone(),
            events,
        });
        Self {
            downloads,
            store,
            runs,
            finishes,
            holds,
            room,
            events: heard,
            folder,
        }
    }

    async fn with_episodes(count: u32) -> Self {
        let stage = Self::with(Vec::new());
        let items = (1..=count).map(|episode| item(7, episode)).collect();
        stage.downloads.enqueue(items).await.unwrap();
        stage
    }

    async fn list(&self) -> DownloadList {
        self.downloads.list().await.unwrap()
    }

    async fn job(&self, id: i64) -> DownloadJob {
        let list = self.list().await;
        list.jobs.into_iter().find(|job| job.id == id).unwrap()
    }

    async fn state(&self, id: i64) -> JobState {
        self.job(id).await.status.state
    }

    async fn command(&self, id: i64, command: DownloadCommand) -> DownloadList {
        let target = DownloadTarget::Job(id);
        self.downloads.command(target, command).await.unwrap()
    }

    async fn all(&self, command: DownloadCommand) -> DownloadList {
        let done = self.downloads.command(DownloadTarget::All, command).await;
        done.unwrap()
    }

    async fn next_run(&mut self) -> Going {
        self.runs.recv().await.unwrap()
    }

    async fn next_finish(&mut self) -> Ending {
        self.finishes.recv().await.unwrap()
    }

    /// Everything that is under way without the clock has happened.
    async fn settle(&self) {
        for _ in 0..50 {
            tokio::task::yield_now().await;
        }
        self.list().await;
    }

    async fn assert_no_run(&mut self) {
        self.settle().await;
        assert!(self.runs.try_recv().is_err());
    }

    fn stored(&self, id: i64) -> Option<DownloadRow> {
        let rows = self.store.rows.lock().unwrap();
        rows.iter().find(|row| row.id == id).cloned()
    }

    fn put_video(&self, id: i64) {
        let folder = self.folder.path().join(format!("moonreel-{id}"));
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("video.mp4"), "video").unwrap();
    }

    fn has_folder(&self, id: i64) -> bool {
        self.folder.path().join(format!("moonreel-{id}")).exists()
    }
}

const DONE: Outcome = Outcome::Downloaded { bytes: 1000 };

fn engine_error() -> DownloadError {
    DownloadError::Engine(EngineError::Timeout {
        after: Duration::from_secs(45),
    })
}

fn tool_error() -> DownloadError {
    DownloadError::ToolFailed {
        tool: Tool::YtDlp,
        exit_code: Some(1),
        cause: "for the test".into(),
    }
}

fn stored_row(id: i64, state: JobState) -> DownloadRow {
    let job = NewDownload {
        anilist_id: AnilistId(7),
        title: "Show 7".into(),
        episode: EpisodeNumber(id.to_string()),
        mode: Mode::Sub,
        quality: QualityPref::Best,
        subtitles: SubtitleHandling::Embed,
        temp_dir: String::new(),
        target_path: String::new(),
    };
    DownloadRow {
        state,
        ..row(id, &job)
    }
}

#[tokio::test(start_paused = true)]
async fn jobs_start_in_order_and_only_so_many_at_once() {
    let mut stage = Stage::with_episodes(4).await;
    let first = stage.next_run().await;
    let second = stage.next_run().await;
    assert_eq!((first.order.id, second.order.id), (1, 2));
    assert_eq!(first.order.expected, Some(1440.0));
    stage.assert_no_run().await;

    second.start(Tool::YtDlp);
    second.end(DONE);
    let third = stage.next_run().await;
    assert_eq!(third.order.id, 3);
    assert_eq!(stage.state(2).await, JobState::Finishing);

    // A setting that changes is heard at once.
    stage.store.settings.lock().unwrap().parallel = 3;
    stage.downloads.settings_changed();
    assert_eq!(stage.next_run().await.order.id, 4);
}

#[tokio::test(start_paused = true)]
async fn an_episode_is_not_taken_twice() {
    let stage = Stage::with_episodes(1).await;
    let dub = DownloadItem {
        mode: Mode::Dub,
        ..item(7, 1)
    };
    let items = vec![item(7, 1), item(7, 2), item(7, 2), dub];
    let enqueued = stage.downloads.enqueue(items).await.unwrap();
    assert_eq!(enqueued.added.len(), 2);
    let refused: Vec<_> = enqueued
        .refused
        .iter()
        .map(|item| &item.episode.0)
        .collect();
    assert_eq!(refused, ["1", "2"]);
    assert_eq!(enqueued.refused[0].error.code, "downloads.duplicate");

    stage.command(1, DownloadCommand::Cancel).await;
    let again = stage.downloads.enqueue(vec![item(7, 1)]).await.unwrap();
    assert_eq!(again.added.len(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_paused_job_keeps_its_slot_until_its_tool_is_gone() {
    let mut stage = Stage::with_episodes(3).await;
    let first = stage.next_run().await;
    let _second = stage.next_run().await;
    first.start(Tool::YtDlp);
    first.progress(400);
    stage.settle().await;

    let list = stage.command(1, DownloadCommand::Pause).await;
    assert_eq!(list.jobs[0].status.state, JobState::Paused);
    assert_eq!(list.jobs[0].status.speed_bps, None);
    assert!(first.stop.is_cancelled());
    // Said by the tool before it heard of the pause.
    first.progress(500);
    stage.command(1, DownloadCommand::Pause).await;
    stage.command(1, DownloadCommand::Resume).await;
    stage.assert_no_run().await;

    first.end(Outcome::Stopped);
    let again = stage.next_run().await;
    assert_eq!(again.order.id, 1);
    assert!(!again.stop.is_cancelled());
    assert_eq!(stage.stored(1).unwrap().received_bytes, 400);
}

#[tokio::test(start_paused = true)]
async fn a_job_that_ends_while_it_is_paused_goes_on_from_its_end() {
    let mut stage = Stage::with_episodes(1).await;
    let run = stage.next_run().await;
    run.start(Tool::YtDlp);
    stage.settle().await;
    stage.command(1, DownloadCommand::Pause).await;
    stage.put_video(1);
    run.end(DONE);
    stage.settle().await;
    assert_eq!(stage.state(1).await, JobState::Paused);
    assert!(stage.stored(1).unwrap().downloaded);

    stage.command(1, DownloadCommand::Resume).await;
    stage.assert_no_run().await;
    assert_eq!(stage.state(1).await, JobState::Finishing);
}

#[tokio::test(start_paused = true)]
async fn a_failure_that_comes_after_a_pause_does_not_count() {
    let mut stage = Stage::with_episodes(1).await;
    let run = stage.next_run().await;
    stage.command(1, DownloadCommand::Pause).await;
    run.fail(tool_error());
    stage.settle().await;
    let status = stage.job(1).await.status;
    assert_eq!((status.state, status.attempts), (JobState::Paused, 0));
    assert_eq!(status.error, None);
}

#[tokio::test(start_paused = true)]
async fn what_ffmpeg_had_is_not_counted_after_a_pause() {
    let mut stage = Stage::with_episodes(1).await;
    let run = stage.next_run().await;
    run.start(Tool::Ffmpeg);
    run.progress(400);
    stage.settle().await;
    let list = stage.command(1, DownloadCommand::Pause).await;
    let status = &list.jobs[0].status;
    assert_eq!((status.received_bytes, status.progress), (0, None));
}

#[tokio::test(start_paused = true)]
async fn a_cancelled_job_goes_with_its_files_whatever_its_run_says_last() {
    for outcome in [Outcome::Stopped, DONE, Outcome::Failed(tool_error())] {
        let mut stage = Stage::with_episodes(1).await;
        let run = stage.next_run().await;
        run.start(Tool::YtDlp);
        stage.put_video(1);
        let list = stage.command(1, DownloadCommand::Cancel).await;
        assert!(list.jobs.is_empty());
        // Kept until the tool has let go of the files, in case the app ends here.
        assert_eq!(stage.stored(1).unwrap().state, JobState::Cancelled);
        for command in [
            DownloadCommand::Cancel,
            DownloadCommand::Resume,
            DownloadCommand::Retry,
        ] {
            stage.command(1, command).await;
        }
        run.end(outcome);
        while stage.has_folder(1) || stage.stored(1).is_some() {
            stage.settle().await;
        }
        assert!(stage.list().await.jobs.is_empty());
    }
}

#[tokio::test(start_paused = true)]
async fn a_job_that_fails_is_tried_again_with_growing_waits() {
    let mut stage = Stage::with_episodes(1).await;
    for (attempt, wait) in [(1, 30), (2, 120), (3, 600)] {
        let run = stage.next_run().await;
        run.start(Tool::YtDlp);
        run.fail(tool_error());
        let from = Instant::now();
        stage.settle().await;
        let status = stage.job(1).await.status;
        assert_eq!((status.state, status.attempts), (JobState::Queued, attempt));
        assert_eq!(status.error.unwrap().code, "downloads.tool_failed");
        let left = status.retry_at.unwrap() - unix_now();
        assert!((wait - 1..=wait).contains(&left), "{left}");
        stage.assert_no_run().await;

        advance(Duration::from_secs(wait.unsigned_abs() - 1)).await;
        stage.assert_no_run().await;
        assert_eq!(from.elapsed().as_secs(), wait.unsigned_abs() - 1);
        advance(Duration::from_secs(1)).await;
    }
    let run = stage.next_run().await;
    assert_eq!(stage.job(1).await.status.error, None);
    run.fail(tool_error());
    stage.settle().await;
    let status = stage.job(1).await.status;
    assert_eq!((status.state, status.attempts), (JobState::Failed, 4));
    assert_eq!(status.retry_at, None);
    advance(Duration::from_secs(3600)).await;
    stage.assert_no_run().await;

    stage.command(1, DownloadCommand::Retry).await;
    let _run = stage.next_run().await;
    assert_eq!(stage.job(1).await.status.attempts, 0);
}

#[tokio::test(start_paused = true)]
async fn a_waiting_job_lets_others_go_first_and_can_be_hurried() {
    let mut stage = Stage::with_episodes(3).await;
    stage.next_run().await.fail(tool_error());
    let _second = stage.next_run().await;
    assert_eq!(stage.next_run().await.order.id, 3);
    // Ended with a panic, which is a failure that is not tried again.
    stage.settle().await;
    let status = stage.job(3).await.status;
    assert_eq!(status.state, JobState::Failed);
    assert_eq!(status.error.unwrap().code, "app.internal");

    stage.command(1, DownloadCommand::Retry).await;
    assert_eq!(stage.next_run().await.order.id, 1);
}

#[tokio::test(start_paused = true)]
async fn some_failures_are_final() {
    let errors = [
        DownloadError::ToolMissing(Tool::Ffmpeg),
        DownloadError::ProxyUnsupported,
        DownloadError::Engine(EngineError::NoSources { mode: Mode::Dub }),
    ];
    for error in errors {
        let code = error.code();
        let mut stage = Stage::with_episodes(1).await;
        stage.next_run().await.fail(error);
        stage.settle().await;
        let status = stage.job(1).await.status;
        assert_eq!(status.state, JobState::Failed, "{code}");
        assert_eq!(status.error.unwrap().code, code);
    }
}

#[tokio::test(start_paused = true)]
async fn a_full_disk_stops_the_queue_and_blames_no_job() {
    let mut stage = Stage::with_episodes(3).await;
    let first = stage.next_run().await;
    let second = stage.next_run().await;
    first.start(Tool::YtDlp);
    first.fail(DownloadError::DiskFull(None));
    stage.settle().await;

    let list = stage.list().await;
    assert!(list.queue.paused);
    assert_eq!(list.queue.paused_by.unwrap().code, "downloads.disk_full");
    assert_eq!((list.queue.waiting, list.queue.active), (3, 0));
    assert_eq!(list.jobs[0].status.attempts, 0);
    assert!(second.stop.is_cancelled());
    second.end(Outcome::Stopped);
    stage.assert_no_run().await;

    let list = stage.all(DownloadCommand::Resume).await;
    assert_eq!(list.queue.paused_by, None);
    assert_eq!(stage.next_run().await.order.id, 1);
}

#[tokio::test(start_paused = true)]
async fn a_queue_that_pauses_again_at_once_says_so() {
    let mut stage = Stage::with(Vec::new());
    // Nothing is free above the floor, before and after.
    stage.room.0.store(2_000_000_000, Ordering::Relaxed);
    stage.downloads.enqueue(vec![item(7, 1)]).await.unwrap();
    stage.settle().await;
    changes(&mut stage);

    let answered = stage.all(DownloadCommand::Resume).await;
    assert!(!answered.queue.paused);
    stage.settle().await;
    let events = changes(&mut stage);
    let told = summary(&events).expect("the page hears of the pause");
    assert!(told.paused);
    assert_eq!(told.paused_by.as_ref().unwrap().code, "downloads.disk_full");
}

/// What hears the queue learns of a stop only from a queue that went on before it.
#[tokio::test(start_paused = true)]
async fn a_queue_that_stops_before_anything_starts_has_gone_on_first() {
    let mut stage = Stage::with(Vec::new());
    let mut batch = Batch::default();
    let mut heard = |stage: &mut Stage| {
        let events = changes(stage);
        let notices: Vec<_> = events
            .iter()
            .filter_map(|event| batch.hear(event))
            .collect();
        let paused: Vec<_> = events
            .iter()
            .filter_map(|event| match event {
                DownloadEvent::Queue(queue) => Some(queue.paused),
                _ => None,
            })
            .collect();
        (notices, paused)
    };
    // Nothing is free above the floor.
    stage.room.0.store(2_000_000_000, Ordering::Relaxed);
    let stopped = vec![Notice::Stopped(StopReason::DiskFull)];
    stage.settle().await;
    heard(&mut stage);

    stage.downloads.enqueue(vec![item(7, 1)]).await.unwrap();
    stage.settle().await;
    assert_eq!(heard(&mut stage), (stopped.clone(), vec![false, true]));

    // From the tray too, where nothing else says that the answer had the queue going on.
    stage.all(DownloadCommand::Resume).await;
    stage.settle().await;
    assert_eq!(heard(&mut stage), (stopped, vec![false, true]));
}

#[tokio::test(start_paused = true)]
async fn three_jobs_that_the_engine_fails_for_stop_the_queue() {
    let mut stage = Stage::with_episodes(5).await;
    let first = stage.next_run().await;
    let second = stage.next_run().await;
    first.fail(engine_error());
    second.fail(engine_error());
    let third = stage.next_run().await;
    let fourth = stage.next_run().await;
    // The engine works, also when its link is one that cannot be used.
    (fourth.tell)(News::Answered);
    stage.settle().await;
    third.fail(engine_error());
    let fifth = stage.next_run().await;
    fifth.fail(engine_error());
    stage.settle().await;
    assert!(!stage.list().await.queue.paused);

    // The first one again, after its wait.
    advance(Duration::from_secs(30)).await;
    stage.next_run().await.fail(engine_error());
    stage.settle().await;
    let queue = stage.list().await.queue;
    assert!(queue.paused);
    assert_eq!(queue.paused_by.unwrap().code, "engine.timeout");
    // What downloads is none of the engine's business any more.
    assert!(!fourth.stop.is_cancelled());
    assert!(stage.store.settings().paused);
}

#[tokio::test(start_paused = true)]
async fn the_whole_queue_pauses_and_goes_on() {
    let mut stage = Stage::with_episodes(3).await;
    stage.command(3, DownloadCommand::Pause).await;
    let first = stage.next_run().await;
    let second = stage.next_run().await;
    first.start(Tool::YtDlp);
    stage.settle().await;

    let list = stage.all(DownloadCommand::Pause).await;
    assert!(list.queue.paused);
    assert_eq!((list.queue.waiting, list.queue.paused_jobs), (2, 1));
    first.end(Outcome::Stopped);
    second.end(Outcome::Stopped);
    stage.assert_no_run().await;

    // It stays so over a restart.
    stage.downloads.close().await;
    let mut stage = Stage::on(stage.store.clone(), stage.folder.clone());
    stage.assert_no_run().await;
    stage.all(DownloadCommand::Resume).await;
    let _first = stage.next_run().await;
    let _second = stage.next_run().await;
    // This one was paused by itself.
    assert_eq!(stage.state(3).await, JobState::Paused);
}

#[tokio::test(start_paused = true)]
async fn jobs_can_be_put_in_another_order() {
    let stage = Stage::with(Vec::new());
    stage.all(DownloadCommand::Pause).await;
    let items = (1..=4).map(|episode| item(7, episode)).collect();
    stage.downloads.enqueue(items).await.unwrap();
    let order = |list: DownloadList| list.queue.order;

    assert_eq!(
        order(stage.command(3, DownloadCommand::MoveToTop).await),
        [3, 1, 2, 4]
    );
    let list = stage.downloads.reorder(vec![4, 99, 2, 4]).await.unwrap();
    assert_eq!(order(list), [4, 2, 3, 1]);
    let stored: Vec<_> = stage
        .store
        .rows
        .lock()
        .unwrap()
        .iter()
        .map(|row| row.id)
        .collect();
    assert_eq!(stored, [4, 2, 3, 1]);
    assert_eq!(
        order(stage.command(99, DownloadCommand::MoveToTop).await),
        [4, 2, 3, 1]
    );
}

#[tokio::test(start_paused = true)]
async fn a_command_that_cannot_be_stored_changes_nothing() {
    let mut stage = Stage::with_episodes(1).await;
    let run = stage.next_run().await;
    stage.store.fails.store(true, Ordering::Relaxed);
    let target = DownloadTarget::Job(1);
    for command in [DownloadCommand::Pause, DownloadCommand::Cancel] {
        let done = stage.downloads.command(target, command).await;
        assert!(matches!(done, Err(DownloadError::Storage(_))));
    }
    assert_eq!(stage.state(1).await, JobState::Resolving);
    assert!(!run.stop.is_cancelled());
    // What the run brings is kept in mind all the same.
    run.start(Tool::YtDlp);
    run.end(DONE);
    stage.settle().await;
    let list = stage.list().await;
    assert_eq!(list.jobs[0].status.state, JobState::Queued);
    assert!(list.queue.paused_by.is_some());
    // And goes on once it can be stored.
    stage.store.fails.store(false, Ordering::Relaxed);
    stage.all(DownloadCommand::Resume).await;
    assert_eq!(stage.next_finish().await.order.row.id, 1);
    stage.assert_no_run().await;
}

#[tokio::test(start_paused = true)]
async fn after_a_crash_every_job_is_there_once_and_none_seems_to_run() {
    use JobState::*;
    let states = [
        Queued,
        Resolving,
        Downloading,
        Finishing,
        Paused,
        Failed,
        Completed,
        Cancelled,
    ];
    let mut rows: Vec<_> = (1..)
        .zip(states)
        .map(|(id, state)| stored_row(id, state))
        .collect();
    rows[3].downloaded = true;
    rows[5].error_code = Some("downloads.disk_full".into());
    // One whose video is gone.
    rows.push(DownloadRow {
        downloaded: true,
        ..stored_row(9, Finishing)
    });
    let mut stage = Stage::with(rows);
    stage.put_video(4);
    stage.put_video(8);
    stage.store.settings.lock().unwrap().parallel = 9;

    let mut finishes = [stage.next_finish().await, stage.next_finish().await];
    finishes.sort_by_key(|ending| ending.order.row.id);
    let [_whole, gone] = finishes;
    gone.end(Outcome::NothingThere);
    let mut started = Vec::new();
    for _ in 0..4 {
        started.push(stage.next_run().await.order.id);
    }
    started.sort_unstable();
    assert_eq!(started, [1, 2, 3, 9]);
    assert!(stage.runs.try_recv().is_err());
    assert_eq!(stage.state(4).await, Finishing);
    assert_eq!(stage.state(5).await, Paused);
    let failed = stage.job(6).await.status;
    assert_eq!(failed.error.unwrap().code, "downloads.disk_full");
    assert!(stage.stored(7).is_none());
    assert_eq!(stage.list().await.queue.order, [1, 2, 3, 4, 5, 6, 9]);
    assert!(stage.stored(8).is_none() && !stage.has_folder(8));
}

#[tokio::test(start_paused = true)]
async fn a_job_has_its_progress_after_a_restart_too() {
    let paused = |id, received_bytes, total_bytes| DownloadRow {
        received_bytes,
        total_bytes,
        ..stored_row(id, JobState::Paused)
    };
    let stage = Stage::with(vec![
        paused(1, 400, Some(1000)),
        paused(2, 400, None),
        paused(3, 400, Some(300)),
        paused(4, 0, Some(0)),
    ]);
    let jobs = stage.list().await.jobs;
    let progress: Vec<_> = jobs.iter().map(|job| job.status.progress).collect();
    assert_eq!(progress, [Some(0.4), None, Some(1.0), None]);
}

#[tokio::test(start_paused = true)]
async fn jobs_are_shown_but_not_started_when_nothing_can_be_stored() {
    use JobState::*;
    let states = [Downloading, Queued, Paused];
    let rows = (1..).zip(states).map(|(id, state)| stored_row(id, state));
    let stage = Stage::with(rows.collect());
    // The first queue has not looked yet: it needs a turn for that.
    stage.store.fails.store(true, Ordering::Relaxed);
    let mut stage = Stage::on(stage.store.clone(), stage.folder.clone());
    stage.assert_no_run().await;

    let list = stage.list().await;
    let found: Vec<_> = list.jobs.iter().map(|job| job.status.state).collect();
    assert_eq!(found, [Queued, Queued, Paused]);
    assert!(list.queue.paused);
    assert_eq!(list.queue.paused_by.unwrap().code, "storage.newer_schema");
    let same = stage.downloads.enqueue(vec![item(7, 1)]).await.unwrap();
    assert_eq!(same.refused.len(), 1);

    // Once there is room again, the user lets it go on.
    stage.store.fails.store(false, Ordering::Relaxed);
    stage.all(DownloadCommand::Resume).await;
    assert_eq!(stage.next_run().await.order.id, 1);
}

#[tokio::test(start_paused = true)]
async fn a_queue_that_cannot_be_read_is_not_an_empty_one() {
    let stage = Stage::with(vec![stored_row(1, JobState::Queued)]);
    stage.store.is_unreadable.store(true, Ordering::Relaxed);
    let mut stage = Stage::on(stage.store.clone(), stage.folder.clone());
    let downloads = &stage.downloads;

    let unread = |error| matches!(error, DownloadError::Storage(_));
    assert!(unread(downloads.list().await.unwrap_err()));
    assert!(unread(
        downloads.enqueue(vec![item(7, 1)]).await.unwrap_err()
    ));
    let all = (DownloadTarget::All, DownloadCommand::Pause);
    assert!(unread(downloads.command(all.0, all.1).await.unwrap_err()));
    assert!(unread(downloads.reorder(vec![1]).await.unwrap_err()));

    stage.store.is_unreadable.store(false, Ordering::Relaxed);
    let again = downloads.enqueue(vec![item(7, 1)]).await.unwrap();
    assert_eq!((again.added.len(), again.refused.len()), (0, 1));
    assert_eq!(stage.next_run().await.order.id, 1);
}

#[tokio::test(start_paused = true)]
async fn the_page_hears_of_the_queue_once_it_could_be_read() {
    // Nothing starts, so no other change tells of it.
    let stage = Stage::with(vec![stored_row(1, JobState::Paused)]);
    stage.store.is_unreadable.store(true, Ordering::Relaxed);
    let mut stage = Stage::on(stage.store.clone(), stage.folder.clone());
    // The answer comes after the first look at what there is to tell.
    stage.downloads.list().await.unwrap_err();
    assert_eq!(changes(&mut stage), []);

    stage.store.is_unreadable.store(false, Ordering::Relaxed);
    stage.list().await;
    stage.settle().await;
    let events = changes(&mut stage);
    assert_eq!(summary(&events).unwrap().order, [1]);
}

#[tokio::test(start_paused = true)]
async fn a_wait_goes_on_after_a_restart_but_never_for_longer_than_there_are_waits() {
    let waits = |id, seconds| DownloadRow {
        attempts: 1,
        not_before: Some(unix_now() + seconds),
        ..stored_row(id, JobState::Queued)
    };
    // The third one was written by a clock that was wrong.
    let mut stage = Stage::with(vec![waits(1, -50), waits(2, 100), waits(3, 1_000_000)]);
    assert_eq!(stage.next_run().await.order.id, 1);
    stage.assert_no_run().await;
    let from = Instant::now();
    assert_eq!(stage.next_run().await.order.id, 2);
    assert!((98..=100).contains(&from.elapsed().as_secs()));
    assert_eq!(stage.next_run().await.order.id, 3);
    assert_eq!(from.elapsed().as_secs(), 600);
}

#[tokio::test(start_paused = true)]
async fn nothing_starts_before_it_may() {
    let (going, mut runs) = mpsc::unbounded_channel();
    let stage = Stage::with(vec![stored_row(1, JobState::Queued)]);
    let downloads = Downloads::new(DownloadsParts {
        store: stage.store.clone(),
        runner: Arc::new(Script {
            runs: going,
            finishes: mpsc::unbounded_channel().0,
            holds: Arc::default(),
        }),
        disk: Arc::new(Room(AtomicU64::new(u64::MAX))),
        names: Arc::new(Names),
        events: mpsc::unbounded_channel().0,
    });
    assert_eq!(downloads.list().await.unwrap().jobs.len(), 1);
    stage.settle().await;
    assert!(runs.try_recv().is_err());
    downloads.begin();
    assert!(runs.recv().await.is_some());
}

#[tokio::test(start_paused = true)]
async fn the_end_waits_for_the_tools_and_puts_the_jobs_back() {
    let mut stage = Stage::with_episodes(3).await;
    let first = stage.next_run().await;
    let second = stage.next_run().await;
    first.start(Tool::YtDlp);
    stage.settle().await;
    let (stopped, stop) = (first.stop.clone(), second.stop.clone());
    let ((), ()) = tokio::join!(stage.downloads.close(), async {
        stopped.cancelled().await;
        stop.cancelled().await;
        first.end(Outcome::Stopped);
        // Was done in the same moment.
        second.end(DONE);
    });
    let rows = stage.store.rows.lock().unwrap().clone();
    assert!(rows.iter().all(|row| row.state == JobState::Queued));
    assert_eq!(
        rows.iter().map(|row| row.downloaded).collect::<Vec<_>>(),
        [false, true, false]
    );
    // A second time, and a call that comes too late, do no harm.
    stage.downloads.close().await;
    assert!(stage.downloads.enqueue(vec![item(7, 9)]).await.is_err());
}

#[tokio::test(start_paused = true)]
async fn a_corrected_show_takes_its_jobs_along() {
    let mut other = stored_row(3, JobState::Paused);
    other.anilist_id = AnilistId(8);
    other.episode = EpisodeNumber("1".into());
    let rows = vec![
        stored_row(1, JobState::Queued),
        stored_row(2, JobState::Queued),
        other,
    ];
    let mut stage = Stage::with(rows);
    let first = stage.next_run().await;
    let _second = stage.next_run().await;

    // As the storage does it.
    for row in stage.store.rows.lock().unwrap().iter_mut() {
        row.anilist_id = AnilistId(8);
    }
    stage.downloads.moved(&[AnilistId(7), AnilistId(8)], None);
    let list = stage.list().await;

    let shows: Vec<_> = list
        .jobs
        .iter()
        .map(|job| (job.id, job.status.anilist_id.0))
        .collect();
    // The third was the same episode, and had not come as far.
    assert_eq!(shows, [(1, 8), (2, 8)]);
    assert_eq!(list.jobs[0].status.title, "Show 8");
    assert_eq!(stage.stored(1).unwrap().title, "Show 8");
    first.fail(tool_error());
    let again = stage.next_run().await;
    assert_eq!(again.order.anilist_id, AnilistId(8));
}

#[tokio::test(start_paused = true)]
async fn of_two_jobs_for_one_episode_the_one_that_is_further_stays() {
    let far = DownloadRow {
        anilist_id: AnilistId(8),
        received_bytes: 900,
        total_bytes: Some(1000),
        ..stored_row(1, JobState::Paused)
    };
    let new = DownloadRow {
        episode: EpisodeNumber("1".into()),
        ..stored_row(2, JobState::Queued)
    };
    let mut stage = Stage::with(vec![far, new]);
    let run = stage.next_run().await;
    assert_eq!(run.order.id, 2);

    for row in stage.store.rows.lock().unwrap().iter_mut() {
        row.anilist_id = AnilistId(8);
    }
    stage.downloads.moved(&[AnilistId(7), AnilistId(8)], None);

    let jobs = stage.list().await.jobs;
    assert_eq!(jobs.iter().map(|job| job.id).collect::<Vec<_>>(), [1]);
    assert!(run.stop.is_cancelled());
}

/// What a run leaves behind, with the note of what it belongs to.
fn put_parts(stage: &Stage, id: i64) {
    stage.put_video(id);
    let folder = stage.folder.path().join(format!("moonreel-{id}"));
    fs::write(folder.join("parts.json"), "{}").unwrap();
}

fn has_parts(stage: &Stage, id: i64) -> bool {
    let folder = stage.folder.path().join(format!("moonreel-{id}"));
    folder.join("parts.json").exists()
}

#[tokio::test(start_paused = true)]
async fn jobs_start_over_when_the_user_gives_their_show_another_address() {
    let whole = |id, state| DownloadRow {
        downloaded: true,
        received_bytes: 1000,
        total_bytes: Some(1000),
        tool: Some(Tool::YtDlp),
        ..stored_row(id, state)
    };
    let failed = DownloadRow {
        attempts: 4,
        error_code: Some("downloads.tool_failed".into()),
        ..stored_row(4, JobState::Failed)
    };
    let other_show = DownloadRow {
        anilist_id: AnilistId(8),
        ..whole(6, JobState::Paused)
    };
    let mut stage = Stage::with(vec![
        stored_row(1, JobState::Queued),
        stored_row(2, JobState::Queued),
        whole(3, JobState::Paused),
        failed,
        other_show,
    ]);
    let downloading = stage.next_run().await;
    let resolving = stage.next_run().await;
    downloading.start(Tool::YtDlp);
    downloading.progress(400);
    stage.settle().await;
    for id in [1, 2, 3, 4, 6] {
        put_parts(&stage, id);
    }

    stage.downloads.readdressed(AnilistId(7), true);

    let list = stage.list().await;
    let states: Vec<_> = list.jobs.iter().map(|job| job.status.state).collect();
    use JobState::*;
    assert_eq!(states, [Queued, Queued, Paused, Queued, Paused]);
    for id in [1, 2, 3, 4, 6] {
        let is_kept = id == 6;
        assert_eq!(has_parts(&stage, id), is_kept, "{id}");
        let row = stage.stored(id).unwrap();
        assert_eq!(row.downloaded, is_kept, "{id}");
        assert_eq!(row.received_bytes, if is_kept { 1000 } else { 0 }, "{id}");
        assert!(row.error_code.is_none() && row.attempts == 0, "{id}");
    }

    // One of them had just done its work, on the wrong video. The other had begun to write.
    assert!(downloading.stop.is_cancelled() && resolving.stop.is_cancelled());
    put_parts(&stage, 1);
    downloading.end(DONE);
    let again = stage.next_run().await;
    assert_eq!(again.order.id, 1);
    assert!(!has_parts(&stage, 1));
    assert!(!stage.stored(1).unwrap().downloaded);
    resolving.end(Outcome::Stopped);
    assert_eq!(stage.next_run().await.order.id, 2);
}

/// The show 7 is said to be the show 8, which had an address of its own.
#[tokio::test(start_paused = true)]
async fn only_the_jobs_of_the_replaced_address_start_over() {
    let job = |id, show, episode: &str, received_bytes| DownloadRow {
        anilist_id: AnilistId(show),
        episode: EpisodeNumber(episode.into()),
        received_bytes,
        total_bytes: Some(1000),
        ..stored_row(id, JobState::Paused)
    };
    let stage = Stage::with(vec![
        job(1, 7, "1", 100),
        job(2, 7, "2", 100),
        // Further along than the one that comes, but with the wrong video.
        job(3, 8, "1", 900),
        job(4, 8, "4", 900),
    ]);
    stage.list().await;
    for id in 1..=4 {
        put_parts(&stage, id);
    }
    for row in stage.store.rows.lock().unwrap().iter_mut() {
        row.anilist_id = AnilistId(8);
    }
    stage
        .downloads
        .moved(&[AnilistId(7), AnilistId(8)], Some(AnilistId(8)));

    let jobs = stage.list().await.jobs;
    let ids: Vec<_> = jobs.iter().map(|job| job.id).collect();
    assert_eq!(ids, [1, 2, 4]);
    for (id, received) in [(1, 100), (2, 100), (4, 0)] {
        assert_eq!(stage.stored(id).unwrap().received_bytes, received, "{id}");
        assert_eq!(has_parts(&stage, id), received > 0, "{id}");
    }
}

#[tokio::test(start_paused = true)]
async fn a_run_that_finds_out_about_a_wrong_address_goes_on() {
    let mut stage = Stage::with_episodes(2).await;
    let resolving = stage.next_run().await;
    let downloading = stage.next_run().await;
    downloading.start(Tool::YtDlp);
    stage.settle().await;
    put_parts(&stage, 1);

    stage.downloads.readdressed(AnilistId(7), false);
    stage.settle().await;

    assert!(!resolving.stop.is_cancelled());
    assert!(downloading.stop.is_cancelled());
    assert!(!has_parts(&stage, 1));
    resolving.start(Tool::YtDlp);
    resolving.end(DONE);
    stage.settle().await;
    assert!(stage.stored(1).unwrap().downloaded);
}

fn changes(stage: &mut Stage) -> Vec<DownloadEvent> {
    std::iter::from_fn(|| stage.events.try_recv().ok()).collect()
}

fn summary(events: &[DownloadEvent]) -> Option<&QueueSummary> {
    events.iter().rev().find_map(|event| match event {
        DownloadEvent::Queue(summary) => Some(summary),
        DownloadEvent::Changed(_) | DownloadEvent::Library(_) | DownloadEvent::Ended { .. } => None,
    })
}

#[tokio::test(start_paused = true)]
async fn the_page_hears_twice_a_second_and_always_the_last_state() {
    let mut stage = Stage::with_episodes(1).await;
    let run = stage.next_run().await;
    run.start(Tool::YtDlp);
    advance(Duration::from_secs(1)).await;
    stage.settle().await;
    changes(&mut stage);

    let from = Instant::now();
    let mut heard = HashMap::<u64, usize>::new();
    let mut last = None;
    for step in 1..=100 {
        run.progress(step * 10);
        advance(Duration::from_millis(20)).await;
        stage.settle().await;
        for event in changes(&mut stage) {
            let DownloadEvent::Changed(change) = event else {
                panic!("{event:?}")
            };
            *heard.entry(from.elapsed().as_secs()).or_default() += 1;
            last = Some(change.patch.received_bytes);
        }
    }
    assert!(heard.values().all(|count| *count <= 3), "{heard:?}");
    assert!(heard.values().sum::<usize>() <= 5, "{heard:?}");
    run.end(DONE);
    advance(Duration::from_millis(500)).await;
    stage.settle().await;
    let events = changes(&mut stage);
    let DownloadEvent::Changed(change) = events
        .iter()
        .rfind(|event| matches!(event, DownloadEvent::Changed(_)))
        .unwrap()
    else {
        panic!("{events:?}")
    };
    assert!(last.is_some());
    assert_eq!(change.patch.state, JobState::Finishing);
    assert_eq!(change.patch.progress, Some(1.0));
}

#[tokio::test(start_paused = true)]
async fn the_page_hears_when_the_queue_changes() {
    let mut stage = Stage::with_episodes(2).await;
    stage.settle().await;
    let events = changes(&mut stage);
    let queue = summary(&events).unwrap();
    assert_eq!((queue.active, queue.order.as_slice()), (2, &[1, 2][..]));
    stage.settle().await;
    assert_eq!(changes(&mut stage), []);
    stage.all(DownloadCommand::Pause).await;
    stage.settle().await;
    assert!(summary(&changes(&mut stage)).unwrap().paused);
}

#[tokio::test(start_paused = true)]
async fn commands_for_all_jobs_and_the_finished_ones() {
    use JobState::*;
    let states = [Failed, Failed, Queued, Paused, Queued];
    let rows = (1..).zip(states).map(|(id, state)| stored_row(id, state));
    let mut stage = Stage::with(rows.collect());

    for _ in 0..2 {
        let ending = stage.finishing().await;
        let placing = ending.put().await;
        ending.end(Outcome::Placed(placing));
    }
    stage.settle().await;

    let list = stage.all(DownloadCommand::Retry).await;
    assert_eq!((list.queue.failed, list.queue.completed), (0, 2));
    let _runs = (stage.next_run().await, stage.next_run().await);
    // Only for a job that is done.
    let list = stage.command(4, DownloadCommand::ClearFinished).await;
    assert_eq!(list.jobs.len(), 5);
    let list = stage.command(3, DownloadCommand::ClearFinished).await;
    assert_eq!(list.queue.order, [1, 2, 4, 5]);
    let list = stage.all(DownloadCommand::Cancel).await;
    assert_eq!(list.queue.order, [5]);
    let list = stage.all(DownloadCommand::ClearFinished).await;
    assert!(list.jobs.is_empty());
}

// The finish

impl Stage {
    /// Runs job 1 up to its finish.
    async fn finishing(&mut self) -> Ending {
        let run = self.next_run().await;
        run.start(Tool::YtDlp);
        self.put_video(run.order.id);
        run.end(DONE);
        self.next_finish().await
    }

    fn video(&self, path: &str) -> PathBuf {
        self.folder.path().join("videos").join(path)
    }

    fn put_file(&self, path: &str) -> PathBuf {
        let path = self.video(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "of the user").unwrap();
        path
    }

    fn know(&self, episode: &str, path: &Path) -> NewFile {
        let file = NewFile {
            anilist_id: AnilistId(7),
            title: "Show 7".into(),
            episode: EpisodeNumber(episode.into()),
            mode: Mode::Sub,
            path: path.to_string_lossy().into_owned(),
            size_bytes: 11,
            quality: None,
            subtitles: FileSubtitles::None,
            sidecar: None,
            incomplete: None,
        };
        self.store.files.lock().unwrap().push(known(file.clone()));
        file
    }

    async fn error(&self, id: i64) -> Option<String> {
        self.job(id).await.status.error.map(|error| error.code)
    }
}

const SHORT: Incomplete = Incomplete {
    found_s: 60.0,
    expected_s: 1440.0,
};

#[tokio::test(start_paused = true)]
async fn a_downloaded_episode_is_put_in_its_place_and_into_the_library() {
    let mut stage = Stage::with_episodes(1).await;
    let ending = stage.finishing().await;
    assert_eq!(stage.state(1).await, JobState::Finishing);
    assert_eq!(ending.target(), stage.video("Show 7/Show 7 Episode 1.mp4"));
    assert_eq!(ending.order.lengths.usual, Some(1440.0));

    let placing = Placing {
        subtitles: FileSubtitles::Sidecar,
        sidecar: Some("a.en.vtt".into()),
        ..ending.put().await
    };
    assert!(stage.stored(1).unwrap().placing.is_some());
    changes(&mut stage);
    ending.end(Outcome::Placed(placing));
    stage.settle().await;

    let status = stage.job(1).await.status;
    assert_eq!((status.state, status.error), (JobState::Completed, None));
    assert_eq!(status.subtitle_warning, Some(SubtitleWarning::KeptBeside));
    assert!(!stage.has_folder(1));
    assert!(stage.stored(1).unwrap().placing.is_none());
    let files = stage.store.files.lock().unwrap().clone();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].file.quality.as_deref(), Some("720p"));
    assert_eq!(files[0].file.sidecar.as_deref(), Some("a.en.vtt"));
    let told = changes(&mut stage);
    assert!(told.contains(&DownloadEvent::Library(AnilistId(7))));

    // What is completed leaves the list at the next start. The file stays.
    let next = Stage::on(stage.store.clone(), stage.folder.clone());
    assert!(next.list().await.jobs.is_empty());
    assert!(next.store.rows.lock().unwrap().is_empty());
    assert!(next.video("Show 7/Show 7 Episode 1.mp4").exists());
}

#[tokio::test(start_paused = true)]
async fn a_finish_takes_no_slot() {
    let mut stage = Stage::with_episodes(4).await;
    let _finish = stage.finishing().await;
    let runs = [stage.next_run().await, stage.next_run().await];
    assert_eq!([runs[0].order.id, runs[1].order.id], [2, 3]);
    stage.assert_no_run().await;
}

#[tokio::test(start_paused = true)]
async fn a_job_paused_when_its_file_is_there_is_completed() {
    let mut stage = Stage::with_episodes(1).await;
    stage.holds.store(true, Ordering::Relaxed);
    let ending = stage.finishing().await;
    let placing = ending.put().await;
    stage.command(1, DownloadCommand::Pause).await;
    assert!(ending.stop.is_cancelled());
    ending.end(Outcome::Placed(placing));
    stage.settle().await;
    assert_eq!(stage.state(1).await, JobState::Completed);
}

#[tokio::test(start_paused = true)]
async fn a_paused_finish_begins_anew_without_a_download() {
    let mut stage = Stage::with_episodes(1).await;
    let ending = stage.finishing().await;
    stage.command(1, DownloadCommand::Pause).await;
    let placing = Placing {
        size_bytes: 1,
        subtitles: FileSubtitles::None,
        sidecar: None,
        incomplete: None,
    };
    // It is refused, whether or not it has heard of the pause.
    assert!(!(ending.gate)(placing).await.unwrap());
    drop(ending);
    stage.settle().await;
    assert_eq!(stage.state(1).await, JobState::Paused);

    stage.command(1, DownloadCommand::Resume).await;
    assert!(stage.next_finish().await.order.row.placing.is_none());
    stage.assert_no_run().await;
}

#[tokio::test(start_paused = true)]
async fn the_file_of_a_job_that_is_cancelled_or_voided_is_taken_back() {
    for is_cancelled in [true, false] {
        let mut stage = Stage::with_episodes(1).await;
        stage.holds.store(true, Ordering::Relaxed);
        let ending = stage.finishing().await;
        let (target, placing) = (ending.target(), ending.put().await);
        if is_cancelled {
            stage.command(1, DownloadCommand::Cancel).await;
        } else {
            stage.downloads.readdressed(AnilistId(7), true);
            stage.settle().await;
        }
        assert!(!(ending.gate)(placing.clone()).await.unwrap());
        ending.end(Outcome::Placed(placing));
        stage.settle().await;

        assert!(!target.exists());
        assert!(stage.store.files.lock().unwrap().is_empty());
        if is_cancelled {
            assert_eq!(stage.stored(1), None);
        } else {
            assert_eq!(stage.next_run().await.order.id, 1);
            assert!(stage.stored(1).unwrap().placing.is_none());
        }
    }
}

#[tokio::test(start_paused = true)]
async fn what_a_killed_finish_has_left_goes_with_a_cancelled_job() {
    let mut row = stored_row(1, JobState::Cancelled);
    let stage = Stage::with(Vec::new());
    let target = stage.put_file("a.mp4");
    let users = stage.put_file("b.mp4");
    // These were to be replaced by videos of the same size, which are still in their job folders.
    let old = stage.put_file("c.mp4");
    let part = stage.put_file(".moonreel-3.part");
    let short = stage.put_file("d.mp4");
    for id in [1, 2, 3, 4] {
        stage.put_video(id);
    }
    for id in [1, 2] {
        let folder = stage.folder.path().join(format!("moonreel-{id}"));
        fs::remove_file(folder.join("video.mp4")).unwrap();
    }
    row.temp_dir = stage.folder.path().to_string_lossy().into_owned();
    row.target_path = target.to_string_lossy().into_owned();
    row.placing = Some(Placing {
        size_bytes: 11,
        subtitles: FileSubtitles::None,
        sidecar: None,
        incomplete: None,
    });
    // This one has another size than what was to come, so it is not Moonreel's.
    let other = DownloadRow {
        id: 2,
        target_path: users.to_string_lossy().into_owned(),
        placing: row.placing.clone().map(|placing| Placing {
            size_bytes: 12,
            ..placing
        }),
        ..row.clone()
    };
    let replacing = DownloadRow {
        id: 3,
        target_path: old.to_string_lossy().into_owned(),
        conflict: Some(Conflict::Replace),
        ..row.clone()
    };
    let instead_of_short = DownloadRow {
        id: 4,
        target_path: short.to_string_lossy().into_owned(),
        ..row.clone()
    };
    // The first queue must not see them.
    stage.settle().await;
    let rows = [row, other, replacing, instead_of_short];
    stage.store.rows.lock().unwrap().extend(rows);

    let next = Stage::on(stage.store.clone(), stage.folder.clone());
    assert!(next.list().await.jobs.is_empty());
    assert!(!target.exists() && users.exists());
    assert_eq!(
        [old, short, part].map(|path| path.exists()),
        [true, true, false]
    );
}

#[tokio::test(start_paused = true)]
async fn the_folder_of_a_cancelled_job_goes_only_when_its_file_is_settled() {
    let stage = Stage::with(Vec::new());
    stage.settle().await;
    let old = stage.put_file("a.mp4");
    stage.put_video(1);
    let row = DownloadRow {
        temp_dir: stage.folder.path().to_string_lossy().into_owned(),
        target_path: old.to_string_lossy().into_owned(),
        conflict: Some(Conflict::Replace),
        placing: Some(Placing {
            size_bytes: 11,
            subtitles: FileSubtitles::None,
            sidecar: None,
            incomplete: None,
        }),
        ..stored_row(1, JobState::Cancelled)
    };
    stage.store.rows.lock().unwrap().push(row);
    // Without the video in it the old file would pass for the new one at the next start.
    stage.store.fails.store(true, Ordering::Relaxed);
    let next = Stage::on(stage.store.clone(), stage.folder.clone());
    next.settle().await;
    assert!(stage.has_folder(1) && old.exists());

    stage.store.fails.store(false, Ordering::Relaxed);
    let next = Stage::on(stage.store.clone(), stage.folder.clone());
    next.settle().await;
    assert!(!stage.has_folder(1) && old.exists());
    assert_eq!(stage.stored(1), None);
}

#[tokio::test(start_paused = true)]
async fn a_job_is_not_doubled_by_the_video_it_has_just_placed() {
    // The row is of an earlier file of the episode, which the user has deleted.
    for missing in [true, false] {
        let mut stage = Stage::with_episodes(1).await;
        let ending = stage.finishing().await;
        let video = ending.target();
        stage.know("1", &video);
        stage.store.files.lock().unwrap()[0].missing = missing;
        let placing = ending.put().await;

        let mut next = Stage::on(stage.store.clone(), stage.folder.clone());
        // Another job for the episode is still one too many.
        let twin = DownloadRow {
            anilist_id: AnilistId(8),
            episode: EpisodeNumber("1".into()),
            ..stored_row(2, JobState::Paused)
        };
        next.store.rows.lock().unwrap().push(twin);
        assert_eq!(next.list().await.jobs.len(), 2);
        let again = next.next_finish().await;
        assert_eq!(again.order.row.placing, Some(placing.clone()));
        for row in next.store.rows.lock().unwrap().iter_mut() {
            row.anilist_id = AnilistId(7);
        }
        next.downloads.moved(&[AnilistId(7)], None);
        next.settle().await;
        assert!(video.exists());
        assert!(!again.stop.is_cancelled());
        let jobs = next.list().await.jobs;
        assert_eq!(jobs.iter().map(|job| job.id).collect::<Vec<_>>(), [1]);

        again.end(Outcome::Placed(placing));
        next.settle().await;
        assert_eq!(next.state(1).await, JobState::Completed);
    }
}

#[tokio::test(start_paused = true)]
async fn a_taken_name_is_found_before_anything_is_downloaded() {
    let mut stage = Stage::with(Vec::new());
    let target = stage.put_file("Show 7/Show 7 Episode 1.mp4");
    stage.downloads.enqueue(vec![item(7, 1)]).await.unwrap();
    stage.assert_no_run().await;
    let status = stage.job(1).await.status;
    assert_eq!(status.state, JobState::Failed);
    assert_eq!(status.error.unwrap().code, "downloads.file_exists");
    assert_eq!(status.retry_at, None);
    // It answers another failure.
    stage.command(1, DownloadCommand::Keep).await;
    stage.command(1, DownloadCommand::UseSub).await;
    assert_eq!(stage.state(1).await, JobState::Failed);

    // Taken as it is, and never deleted, whatever becomes of the job.
    stage.holds.store(true, Ordering::Relaxed);
    stage.command(1, DownloadCommand::AddToLibrary).await;
    let ending = stage.next_finish().await;
    assert_eq!(ending.order.row.conflict, Some(Conflict::Adopt));
    stage.command(1, DownloadCommand::Cancel).await;
    ending.end(Outcome::Placed(Placing {
        size_bytes: 11,
        subtitles: FileSubtitles::None,
        sidecar: None,
        incomplete: None,
    }));
    stage.assert_no_run().await;
    assert!(target.exists() && stage.stored(1).is_none());

    // The user has other plans for it.
    stage.downloads.enqueue(vec![item(7, 1)]).await.unwrap();
    stage.settle().await;
    let id = stage.list().await.jobs[0].id;
    stage.command(id, DownloadCommand::Replace).await;
    let run = stage.next_run().await;
    run.end(DONE);
    let ending = stage.next_finish().await;
    assert_eq!(ending.order.row.conflict, Some(Conflict::Replace));
    assert_eq!(ending.target(), target);
}

#[tokio::test(start_paused = true)]
async fn a_file_that_was_to_be_added_and_is_gone_is_downloaded() {
    let mut stage = Stage::with(Vec::new());
    stage.put_file("Show 7/Show 7 Episode 1.mp4");
    stage.downloads.enqueue(vec![item(7, 1)]).await.unwrap();
    stage.settle().await;
    stage.command(1, DownloadCommand::AddToLibrary).await;
    let ending = stage.next_finish().await;
    fs::remove_file(ending.target()).unwrap();
    ending.end(Outcome::NothingThere);
    assert_eq!(stage.next_run().await.order.id, 1);
}

#[tokio::test(start_paused = true)]
async fn a_video_that_is_no_good_is_downloaded_once_more_and_then_kept() {
    let mut stage = Stage::with(Vec::new());
    // It is no retry.
    stage.store.settings.lock().unwrap().retries = 0;
    stage.downloads.enqueue(vec![item(7, 1)]).await.unwrap();
    let ending = stage.finishing().await;
    ending.end(Outcome::Failed(DownloadError::OutputInvalid(None)));

    // Without a wait, and from nothing.
    let run = stage.next_run().await;
    let row = stage.stored(1).unwrap();
    assert_eq!((row.downloaded, row.received_bytes), (false, 0));
    assert_eq!(row.attempts, 0);
    run.end(DONE);
    let ending = stage.next_finish().await;
    ending.end(Outcome::Failed(DownloadError::OutputInvalid(None)));
    stage.assert_no_run().await;
    assert_eq!(stage.state(1).await, JobState::Failed);
    assert!(stage.has_folder(1) && stage.stored(1).unwrap().downloaded);

    // Broken is not short.
    stage.command(1, DownloadCommand::Keep).await;
    assert_eq!(stage.state(1).await, JobState::Failed);

    // Retry means from the beginning, with a second chance as well.
    stage.command(1, DownloadCommand::Retry).await;
    for _ in 0..2 {
        stage.next_run().await.end(DONE);
        let ending = stage.next_finish().await;
        ending.end(Outcome::Failed(DownloadError::OutputInvalid(Some(SHORT))));
    }
    stage.settle().await;
    let error = stage.job(1).await.status.error.unwrap();
    assert_eq!(error.code, "downloads.output_invalid");
    assert_eq!(error.params.len(), 2);
    stage.command(1, DownloadCommand::Keep).await;
    let ending = stage.next_finish().await;
    assert!(ending.order.row.keeps_anyway);
    stage.assert_no_run().await;
}

#[tokio::test(start_paused = true)]
async fn a_video_that_takes_the_place_of_another_is_named_by_its_own_quality() {
    enum Dropped {
        Check,
        Retry,
        Correction,
        CorrectionWhileItRuns,
    }
    use Dropped::*;
    for dropped in [Check, Retry, Correction, CorrectionWhileItRuns] {
        let mut stage = Stage::with(Vec::new());
        stage.holds.store(true, Ordering::Relaxed);
        let template = Template::parse("{title} {episode} {quality}.mp4").unwrap();
        stage.store.settings.lock().unwrap().template = template;
        stage.downloads.enqueue(vec![item(7, 1)]).await.unwrap();
        let run = stage.next_run().await;
        run.start_in(Tool::YtDlp, "1080p");
        stage.put_video(1);
        run.end(DONE);
        let ending = stage.next_finish().await;
        let first = stage.video("Show 7 1 1080p.mp4");
        assert_eq!(ending.target(), first);

        let invalid = || Outcome::Failed(DownloadError::OutputInvalid(None));
        match dropped {
            Check => ending.end(invalid()),
            Retry => {
                ending.end(invalid());
                stage.next_run().await.end(DONE);
                stage.next_finish().await.end(invalid());
                stage.settle().await;
                stage.command(1, DownloadCommand::Retry).await;
            }
            Correction => {
                stage.command(1, DownloadCommand::Pause).await;
                ending.end(Outcome::Stopped);
                stage.settle().await;
                stage.downloads.readdressed(AnilistId(7), true);
                stage.settle().await;
                stage.command(1, DownloadCommand::Resume).await;
            }
            CorrectionWhileItRuns => {
                let placing = ending.put().await;
                stage.downloads.readdressed(AnilistId(7), true);
                ending.stop.cancelled().await;
                ending.end(Outcome::Placed(placing));
            }
        }
        let run = stage.next_run().await;
        // The old name was still needed to find it.
        assert!(!first.exists());
        run.start_in(Tool::YtDlp, "720p");
        run.end(DONE);
        let ending = stage.next_finish().await;
        assert_eq!(ending.target(), stage.video("Show 7 1 720p.mp4"));
    }
}

#[tokio::test(start_paused = true)]
async fn the_word_to_replace_a_file_holds_for_that_file_only() {
    let invalid = || Outcome::Failed(DownloadError::OutputInvalid(None));
    for (drops, is_changed) in [
        (invalid(), false),
        (invalid(), true),
        (Outcome::NothingThere, false),
        (Outcome::NothingThere, true),
    ] {
        let mut stage = Stage::with(Vec::new());
        let template = |text: &str| Template::parse(text).unwrap();
        stage.store.settings.lock().unwrap().template = template("{title} {episode} {quality}.mp4");
        stage.downloads.enqueue(vec![item(7, 1)]).await.unwrap();
        let run = stage.next_run().await;
        run.start_in(Tool::YtDlp, "1080p");
        run.end(DONE);
        let ending = stage.next_finish().await;
        let chosen = stage.put_file("Show 7 1 1080p.mp4");
        assert_eq!(ending.target(), chosen);
        let path = chosen.to_string_lossy().into_owned();
        ending.end(Outcome::Failed(DownloadError::FileExists { path }));
        stage.settle().await;

        stage.command(1, DownloadCommand::Replace).await;
        let ending = stage.next_finish().await;
        if is_changed {
            // Another file of the user has the name that the job would get now.
            stage.put_file("other 1.mp4");
            stage.store.settings.lock().unwrap().template = template("other {episode}.mp4");
        }
        ending.end(drops);
        let run = stage.next_run().await;
        run.start_in(Tool::YtDlp, "720p");
        run.end(DONE);
        let ending = stage.next_finish().await;
        assert_eq!(ending.order.row.conflict, Some(Conflict::Replace));
        assert_eq!(ending.target(), chosen);
    }
}

#[tokio::test(start_paused = true)]
async fn no_download_begins_without_room_for_it() {
    let mut stage = Stage::with(Vec::new());
    // The floor of 2 GB and an episode of 600 MB fit, two do not.
    stage.room.0.store(2_700_000_000, Ordering::Relaxed);
    let items = vec![item(7, 1), item(7, 2)];
    let estimate = stage.downloads.estimate(&items).await;
    assert_eq!(
        (estimate.needed_bytes, estimate.fits),
        (1_200_000_000, false)
    );
    assert!(stage.downloads.estimate(&items[..1]).await.fits);

    stage.downloads.enqueue(items).await.unwrap();
    let run = stage.next_run().await;
    stage.assert_no_run().await;
    let queue = stage.list().await.queue;
    assert_eq!((queue.waiting, queue.failed), (1, 0));
    let error = queue.paused_by.unwrap();
    assert_eq!(error.code, "downloads.disk_full");
    assert_eq!(error.params.len(), 2);
    // What runs is not touched.
    assert!(!run.stop.is_cancelled());

    stage.room.0.store(u64::MAX, Ordering::Relaxed);
    stage.all(DownloadCommand::Resume).await;
    assert_eq!(stage.next_run().await.order.id, 2);
}

#[tokio::test(start_paused = true)]
async fn no_two_jobs_have_one_name() {
    let stage = Stage::with(Vec::new());
    let known = stage.put_file("Show 8/Show 8 Episode 1.mp4");
    stage.know("9", &known);
    let dub = |show, episode| DownloadItem {
        mode: Mode::Dub,
        ..item(show, episode)
    };
    let items = vec![
        item(7, 1),
        dub(7, 1),
        item(90, 1),
        item(91, 1),
        dub(91, 1),
        item(8, 1),
    ];
    stage.downloads.enqueue(items).await.unwrap();
    let rows = stage.store.rows.lock().unwrap().clone();
    let names = rows.iter().map(|row| {
        let path = PathBuf::from(&row.target_path);
        path.file_name().unwrap().to_string_lossy().into_owned()
    });
    assert_eq!(
        names.collect::<Vec<_>>(),
        [
            "Show 7 Episode 1.mp4",
            "Show 7 Episode 1 (dub).mp4",
            "Same Episode 1.mp4",
            "Same Episode 1 [91].mp4",
            "Same Episode 1 (dub) [91].mp4",
            "Show 8 Episode 1 [8].mp4",
        ]
    );
}

#[tokio::test(start_paused = true)]
async fn only_a_whole_file_that_is_there_makes_a_download_needless() {
    let stage = Stage::with(Vec::new());
    for episode in ["1", "2", "3", "4", "5"] {
        let path = stage.put_file(&format!("{episode}.mp4"));
        stage.know(episode, &path);
    }
    {
        let mut files = stage.store.files.lock().unwrap();
        // Marked while its drive was away. Now it is back.
        files[1].missing = true;
        files[2].file.incomplete = Some(SHORT);
        files[4].missing = true;
    }
    for gone in ["4.mp4", "5.mp4"] {
        fs::remove_file(stage.video(gone)).unwrap();
    }

    let items = (1..=5).map(|episode| item(7, episode)).collect();
    let enqueued = stage.downloads.enqueue(items).await.unwrap();
    let refused: Vec<_> = enqueued.refused.iter().map(|one| &one.episode.0).collect();
    assert_eq!(refused, ["1", "2"]);
}

#[tokio::test(start_paused = true)]
async fn a_short_file_that_was_kept_makes_room_for_a_new_one_at_the_end() {
    // Also one that is marked as missing, and back since.
    for missing in [false, true] {
        let mut stage = Stage::with(Vec::new());
        let old = stage.put_file("elsewhere/short.mp4");
        let file = stage.know("1", &old);
        stage.store.files.lock().unwrap()[0] = DownloadFile {
            missing,
            ..known(NewFile {
                incomplete: Some(SHORT),
                sidecar: Some("short.en.vtt".into()),
                ..file
            })
        };
        stage.downloads.enqueue(vec![item(7, 1)]).await.unwrap();
        let ending = stage.finishing().await;
        assert_eq!(ending.target(), old);
        let sidecar = Some("short.en.vtt".into());
        assert_eq!(ending.order.replaces, Some(Replaced { sidecar }));
        assert!(old.exists());
    }
}

#[tokio::test(start_paused = true)]
async fn subtitles_of_an_earlier_run_are_not_reported_as_missing() {
    for (subtitles, expected) in [
        (FileSubtitles::Embedded, None),
        (FileSubtitles::Sidecar, Some(SubtitleWarning::KeptBeside)),
        (FileSubtitles::None, Some(SubtitleWarning::FetchFailed)),
    ] {
        let mut stage = Stage::with_episodes(1).await;
        let run = stage.next_run().await;
        (run.tell)(News::Subtitles(Some(SubtitleWarning::FetchFailed)));
        run.start(Tool::YtDlp);
        run.end(DONE);
        let ending = stage.next_finish().await;
        let placing = Placing {
            subtitles,
            ..ending.put().await
        };
        ending.end(Outcome::Placed(placing));
        stage.settle().await;
        assert_eq!(stage.job(1).await.status.subtitle_warning, expected);
    }
}

#[tokio::test(start_paused = true)]
async fn a_replacement_that_was_cut_off_still_takes_the_place_of_the_short_file() {
    let stage = Stage::with(Vec::new());
    let old = stage.put_file("elsewhere/short.mp4");
    let file = stage.know("1", &old);
    stage.store.files.lock().unwrap()[0].file = NewFile {
        incomplete: Some(SHORT),
        ..file
    };
    let placing = Placing {
        size_bytes: 1000,
        subtitles: FileSubtitles::None,
        sidecar: None,
        incomplete: None,
    };
    let row = DownloadRow {
        temp_dir: stage.folder.path().to_string_lossy().into_owned(),
        target_path: old.to_string_lossy().into_owned(),
        downloaded: true,
        placing: Some(placing.clone()),
        ..stored_row(1, JobState::Finishing)
    };
    stage.store.rows.lock().unwrap().push(row);

    let mut next = Stage::on(stage.store.clone(), stage.folder.clone());
    let ending = next.next_finish().await;
    assert_eq!(ending.target(), old);
    assert_eq!(ending.order.row.placing, Some(placing));
    assert_eq!(ending.order.replaces, Some(Replaced::default()));
}

#[tokio::test(start_paused = true)]
async fn the_sub_is_downloaded_for_a_dub_only_when_the_user_says_so() {
    let mut stage = Stage::with(Vec::new());
    let dub = DownloadItem {
        mode: Mode::Dub,
        ..item(7, 1)
    };
    stage.downloads.enqueue(vec![dub]).await.unwrap();
    let run = stage.next_run().await;
    run.fail(DownloadError::Engine(EngineError::NoSources {
        mode: Mode::Dub,
    }));
    stage.settle().await;
    assert_eq!(stage.error(1).await.as_deref(), Some("engine.no_sources"));

    // Not when it is there or on its way.
    stage.downloads.enqueue(vec![item(7, 1)]).await.unwrap();
    let target = DownloadTarget::Job(1);
    let refused = stage
        .downloads
        .command(target, DownloadCommand::UseSub)
        .await;
    assert!(matches!(refused, Err(DownloadError::Duplicate)));
    stage.command(2, DownloadCommand::Cancel).await;
    stage.next_run().await.end(Outcome::Stopped);

    changes(&mut stage);
    stage.command(1, DownloadCommand::UseSub).await;
    advance(Duration::from_secs(1)).await;
    stage.settle().await;
    let told = changes(&mut stage);
    let is_told = told.iter().any(|event| {
        matches!(event, DownloadEvent::Changed(job) if job.id == 1 && job.patch.mode == Mode::Sub)
    });
    assert!(is_told, "{told:?}");
    let run = stage.next_run().await;
    assert_eq!((run.order.id, run.order.mode), (1, Mode::Sub));
}

#[tokio::test(start_paused = true)]
async fn a_file_that_cannot_be_stored_is_not_lost() {
    let mut stage = Stage::with_episodes(1).await;
    let ending = stage.finishing().await;
    let placing = ending.put().await;
    stage.store.fails.store(true, Ordering::Relaxed);
    ending.end(Outcome::Placed(placing.clone()));
    stage.settle().await;
    let list = stage.list().await;
    assert_eq!(list.jobs[0].status.state, JobState::Queued);
    assert!(list.queue.paused_by.is_some());
    assert!(stage.has_folder(1));

    stage.store.fails.store(false, Ordering::Relaxed);
    stage.all(DownloadCommand::Resume).await;
    let ending = stage.next_finish().await;
    assert_eq!(ending.order.row.placing, Some(placing.clone()));
    ending.end(Outcome::Placed(placing));
    stage.settle().await;
    assert_eq!(stage.state(1).await, JobState::Completed);
    assert_eq!(stage.store.files.lock().unwrap().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn a_file_of_the_user_stays_when_it_cannot_be_stored_and_the_job_ends_otherwise() {
    enum End {
        Correction,
        CorrectionWhileItRuns,
        Cancel,
        CancelAfterRestart,
    }
    use End::*;
    for end in [
        Correction,
        CorrectionWhileItRuns,
        Cancel,
        CancelAfterRestart,
    ] {
        let mut stage = Stage::with(Vec::new());
        stage.holds.store(true, Ordering::Relaxed);
        let video = stage.put_file("Show 7/Show 7 Episode 1.mp4");
        let text = stage.put_file("Show 7/Show 7 Episode 1.en.vtt");
        stage.downloads.enqueue(vec![item(7, 1)]).await.unwrap();
        stage.settle().await;
        stage.command(1, DownloadCommand::AddToLibrary).await;
        let placing = Placing {
            size_bytes: 11,
            subtitles: FileSubtitles::Sidecar,
            sidecar: Some("Show 7 Episode 1.en.vtt".into()),
            incomplete: None,
        };
        let ending = stage.next_finish().await;
        stage.store.fails.store(true, Ordering::Relaxed);
        ending.end(Outcome::Placed(placing.clone()));
        stage.settle().await;
        assert!(stage.list().await.queue.paused_by.is_some());
        stage.store.fails.store(false, Ordering::Relaxed);

        match end {
            Correction => stage.downloads.readdressed(AnilistId(7), true),
            CorrectionWhileItRuns => {
                stage.all(DownloadCommand::Resume).await;
                let ending = stage.next_finish().await;
                assert_eq!(ending.order.row.conflict, Some(Conflict::Adopt));
                stage.downloads.readdressed(AnilistId(7), true);
                ending.stop.cancelled().await;
                ending.end(Outcome::Placed(placing));
            }
            Cancel => drop(stage.command(1, DownloadCommand::Cancel).await),
            CancelAfterRestart => {
                stage.command(1, DownloadCommand::Pause).await;
                let next = Stage::on(stage.store.clone(), stage.folder.clone());
                next.command(1, DownloadCommand::Cancel).await;
                stage = next;
            }
        }
        stage.settle().await;
        assert!(video.exists() && text.exists());
    }
}

#[tokio::test(start_paused = true)]
async fn a_finish_that_asks_while_the_app_ends_gets_a_no() {
    let mut stage = Stage::with_episodes(1).await;
    stage.holds.store(true, Ordering::Relaxed);
    let ending = stage.finishing().await;
    let asks = async {
        ending.stop.cancelled().await;
        let placing = Placing {
            size_bytes: 1,
            subtitles: FileSubtitles::None,
            sidecar: None,
            incomplete: None,
        };
        assert!(!(ending.gate)(placing).await.unwrap());
        ending.end(Outcome::Stopped);
    };
    tokio::join!(stage.downloads.close(), asks);
    let row = stage.stored(1).unwrap();
    assert_eq!((row.state, row.downloaded), (JobState::Queued, true));
    assert_eq!(row.placing, None);
}

#[tokio::test(start_paused = true)]
async fn a_retry_goes_to_the_folder_that_was_chosen_since() {
    let mut stage = Stage::with_episodes(1).await;
    let path = String::new();
    let ending = stage.finishing().await;
    ending.end(Outcome::Failed(DownloadError::PermissionDenied { path }));
    stage.settle().await;
    assert_eq!(stage.state(1).await, JobState::Failed);

    let other = stage.folder.path().join("other");
    stage.store.settings.lock().unwrap().folder = other.to_string_lossy().into_owned();
    stage.command(1, DownloadCommand::Retry).await;
    let ending = stage.next_finish().await;
    assert_eq!(ending.target(), other.join("Show 7/Show 7 Episode 1.mp4"));
}

#[tokio::test(start_paused = true)]
async fn a_held_queue_starts_nothing_and_is_not_paused() {
    let mut stage = Stage::with_episodes(3).await;
    let first = stage.next_run().await;
    let second = stage.next_run().await;
    stage.downloads.hold();
    first.stop.cancelled().await;
    second.stop.cancelled().await;
    first.end(Outcome::Stopped);
    second.end(Outcome::Stopped);
    stage.assert_no_run().await;
    let queue = stage.list().await.queue;
    assert_eq!((queue.paused, queue.active, queue.waiting), (false, 0, 3));
    assert!(!stage.store.settings.lock().unwrap().paused);
    // Going on after a pause does not lift it.
    stage.all(DownloadCommand::Resume).await;
    stage.assert_no_run().await;

    stage.downloads.release();
    stage.next_run().await;
    stage.next_run().await;
}

#[tokio::test(start_paused = true)]
async fn a_held_finish_is_done_again_without_a_download() {
    let mut stage = Stage::with_episodes(1).await;
    stage.holds.store(true, Ordering::Relaxed);
    let ending = stage.finishing().await;
    stage.downloads.hold();
    ending.stop.cancelled().await;
    ending.end(Outcome::Stopped);
    stage.assert_no_run().await;
    assert_eq!(stage.state(1).await, JobState::Queued);

    stage.downloads.release();
    stage.next_finish().await;
    stage.assert_no_run().await;
}

/// The host decides from it what a closed window does, also when no job can start yet.
#[tokio::test(start_paused = true)]
async fn the_queue_of_the_last_run_is_heard_of_when_it_begins() {
    let row = DownloadRow {
        not_before: Some(i64::MAX),
        ..stored_row(1, JobState::Queued)
    };
    let mut stage = Stage::with(vec![row]);
    stage.settle().await;
    let events = changes(&mut stage);
    assert_eq!(summary(&events).map(|queue| queue.waiting), Some(1));
}

/// The host goes by it for a closed window: a queue that waits for its start keeps nothing
/// going, though its jobs can be read.
#[tokio::test(start_paused = true)]
async fn a_queue_is_not_heard_of_before_it_begins() {
    let (store, folder) = Stage::last_run(vec![stored_row(1, JobState::Queued)]);
    let mut stage = Stage::unbegun(store, folder);

    assert_eq!(stage.list().await.queue.waiting, 1);
    stage.settle().await;
    assert_eq!(summary(&changes(&mut stage)), None);

    stage.downloads.begin();
    stage.settle().await;
    assert!(summary(&changes(&mut stage)).is_some());
}

/// The counts of a batch rest on it.
#[tokio::test(start_paused = true)]
async fn a_job_that_is_over_is_said_once_before_the_queue_counts_it() {
    let mut stage = Stage::with_episodes(2).await;
    let first = stage.next_run().await;
    let second = stage.next_run().await;
    changes(&mut stage);
    stage.put_video(1);
    first.end(DONE);
    let ending = stage.next_finish().await;
    let placing = ending.put().await;
    ending.end(Outcome::Placed(placing));
    stage.settle().await;
    second.end(Outcome::Failed(DownloadError::PermissionDenied {
        path: String::new(),
    }));
    stage.settle().await;

    let events = changes(&mut stage);
    let ended: Vec<_> = events
        .iter()
        .filter_map(|event| match event {
            DownloadEvent::Ended { id, failed } => Some((*id, *failed)),
            _ => None,
        })
        .collect();
    assert_eq!(ended, [(1, false), (2, true)], "{events:?}");
    let at = |wanted: fn(&DownloadEvent) -> bool| events.iter().rposition(wanted);
    let last_ended = at(|event| matches!(event, DownloadEvent::Ended { .. }));
    let last_queue = at(|event| matches!(event, DownloadEvent::Queue(_)));
    assert!(last_ended < last_queue, "{events:?}");
}
