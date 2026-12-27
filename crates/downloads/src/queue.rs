// SPDX-License-Identifier: GPL-3.0-or-later

//! The queue: one task that owns every job, starts their runs and is the only one to write
//! their state. Whatever happens at the same time reaches it one after the other.

use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use moonreel_common::error::CommandError;
use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode};
use moonreel_common::time::unix_now;
use moonreel_storage::settings::SubtitleHandling;
use moonreel_storage::{
    Conflict, DownloadFile, DownloadRow, FileSubtitles, NewDownload, NewFile, Placing,
    SubtitleWarning,
};
use tokio::fs;
use tokio::sync::{mpsc, oneshot};
use tokio::task::{Id, JoinError, JoinSet};
use tokio::time::{Instant, sleep_until};
use tokio_util::sync::CancellationToken;

use crate::DownloadError;
use crate::disk::{Disk, Estimate, Space, estimate};
use crate::job::{
    DownloadChanged, DownloadCommand, DownloadItem, DownloadJob, DownloadList, DownloadTarget,
    Enqueued, Event, JobState, QueueSummary, RefusedItem, Tool, describe, error_of, next,
    store_error,
};
use crate::naming::{self, ShowTitles, Subject};
use crate::parts;
use crate::progress::Progress;
use crate::retry::{self, InARow};
use crate::store::{JobStore, QueueSettings};
use crate::worker::{
    FinishOrder, Lengths, News, Order, Outcome, Replaced, Runner, size_of, take_back,
};

/// The page hears of one job at most this often.
const BETWEEN_EVENTS: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, PartialEq)]
pub enum DownloadEvent {
    Changed(DownloadChanged),
    Queue(QueueSummary),
    /// The files of this show are others now.
    Library(AnilistId),
    /// This job has its file, or has failed for good. It comes before the summary that counts it.
    Ended {
        id: i64,
        failed: bool,
    },
}

/// What the queue asks about a show.
#[async_trait]
pub trait ShowNames: Send + Sync {
    async fn titles(&self, show: AnilistId) -> ShowTitles;
    /// As far as it is stored: nobody is asked.
    async fn lengths(&self, show: AnilistId, episode: &EpisodeNumber) -> Lengths;
}

pub struct DownloadsParts {
    pub store: Arc<dyn JobStore>,
    pub runner: Arc<dyn Runner>,
    pub names: Arc<dyn ShowNames>,
    pub disk: Arc<dyn Disk>,
    pub events: mpsc::UnboundedSender<DownloadEvent>,
}

type Answer<T> = oneshot::Sender<Result<T, DownloadError>>;

enum Message {
    Enqueue(Vec<(DownloadItem, ShowTitles)>, Answer<Enqueued>),
    List(Answer<DownloadList>),
    Command(DownloadTarget, DownloadCommand, Answer<DownloadList>),
    Reorder(Vec<i64>, Answer<DownloadList>),
    Moved(Vec<AnilistId>, Option<AnilistId>),
    Readdressed(AnilistId, bool),
    SettingsChanged,
    Begin,
    Hold(bool),
    Close(Answer<()>),
}

/// The downloads of the app. Every call is one message to the queue.
pub struct Downloads {
    messages: mpsc::UnboundedSender<Message>,
    names: Arc<dyn ShowNames>,
    store: Arc<dyn JobStore>,
    disk: Arc<dyn Disk>,
}

impl Downloads {
    /// Reads the jobs of the last run. None of them starts before [`Self::begin`].
    pub fn new(parts: DownloadsParts) -> Self {
        let (messages, received) = mpsc::unbounded_channel();
        let (names, store, disk) = (parts.names.clone(), parts.store.clone(), parts.disk.clone());
        tokio::spawn(Queue::new(parts).work(received));
        Self {
            messages,
            names,
            store,
            disk,
        }
    }

    async fn ask<T>(&self, message: impl FnOnce(Answer<T>) -> Message) -> Result<T, DownloadError> {
        let gone = DownloadError::Internal("the queue has ended");
        let (answer, answered) = oneshot::channel();
        // Fails like the answer when the queue is gone.
        let _ = self.messages.send(message(answer));
        answered.await.unwrap_or(Err(gone))
    }

    fn tell(&self, message: Message) {
        // Nothing is left to tell once the queue has closed.
        let _ = self.messages.send(message);
    }

    pub async fn enqueue(&self, items: Vec<DownloadItem>) -> Result<Enqueued, DownloadError> {
        let mut named: Vec<(DownloadItem, ShowTitles)> = Vec::with_capacity(items.len());
        for item in items {
            let known = named
                .iter()
                .find(|(known, _)| known.anilist_id == item.anilist_id);
            let titles = match known {
                Some((_, titles)) => titles.clone(),
                None => self.names.titles(item.anilist_id).await,
            };
            named.push((item, titles));
        }
        self.ask(|answer| Message::Enqueue(named, answer)).await
    }

    /// About how much room these episodes take, and whether it is there.
    pub async fn estimate(&self, items: &[DownloadItem]) -> Estimate {
        let mut needed_bytes: u64 = 0;
        for item in items {
            let lengths = self.names.lengths(item.anilist_id, &item.episode).await;
            let length = lengths.exact.or(lengths.usual);
            needed_bytes = needed_bytes.saturating_add(estimate(item.quality, length));
        }
        let settings = self.store.settings();
        let unfinished = self.disk.free(Path::new(&settings.temp_dir)).await;
        let finished = self.disk.free(Path::new(&settings.folder)).await;
        let free_bytes = unfinished.into_iter().chain(finished).min();
        let with_floor = needed_bytes.saturating_add(settings.least_free);
        Estimate {
            needed_bytes,
            free_bytes,
            fits: free_bytes.is_none_or(|free| free >= with_floor),
        }
    }

    pub async fn list(&self) -> Result<DownloadList, DownloadError> {
        self.ask(Message::List).await
    }

    /// One that means nothing in the state a job is in changes nothing.
    pub async fn command(
        &self,
        target: DownloadTarget,
        command: DownloadCommand,
    ) -> Result<DownloadList, DownloadError> {
        self.ask(|answer| Message::Command(target, command, answer))
            .await
    }

    /// Unknown IDs mean nothing, and jobs that are not named go to the end.
    pub async fn reorder(&self, ids: Vec<i64>) -> Result<DownloadList, DownloadError> {
        self.ask(|answer| Message::Reorder(ids, answer)).await
    }

    /// The stored jobs of these shows may belong to another show now. The jobs that `replaced`
    /// had before start over, because it has another address: not those that have come to it.
    pub fn moved(&self, shows: &[AnilistId], replaced: Option<AnilistId>) {
        self.tell(Message::Moved(shows.to_vec(), replaced));
    }

    /// What came from the address of this show was another show's. Its jobs start over, but for
    /// the completed ones, whose files are the user's.
    pub fn readdressed(&self, show: AnilistId, by_user: bool) {
        self.tell(Message::Readdressed(show, by_user));
    }

    pub fn settings_changed(&self) {
        self.tell(Message::SettingsChanged);
    }

    /// From now on jobs start.
    pub fn begin(&self) {
        self.tell(Message::Begin);
    }

    /// Stops what runs and starts nothing until [`Self::release`]. This is not a pause: the queue
    /// does not count as paused, and the next start of the app knows nothing of it.
    pub fn hold(&self) {
        self.tell(Message::Hold(true));
    }

    pub fn release(&self) {
        self.tell(Message::Hold(false));
    }

    /// Returns when no tool is left. What ran goes on at the next start.
    pub async fn close(&self) {
        // An error means that it has closed already.
        let _ = self.ask(Message::Close).await;
    }
}

struct Run {
    task: Id,
    stop: CancellationToken,
    /// Whatever it brings is no good any more.
    is_void: bool,
    /// It puts a file in its place, and takes no slot from those that download.
    is_finish: bool,
}

/// What a run says to the queue.
enum Said {
    News(News),
    /// The next step would touch the folder of the user.
    MayPlace(Placing, oneshot::Sender<bool>),
}

struct Job {
    row: DownloadRow,
    live: Progress,
    error: Option<CommandError>,
    /// When it may start, after a failure.
    due: Option<Instant>,
    /// Stays until the tool has ended, also when the job has another state by then.
    run: Option<Run>,
    told: Option<Instant>,
    /// The page does not know the last change yet.
    is_news: bool,
}

type Key = (AnilistId, EpisodeNumber, Mode);

impl Job {
    fn new(row: DownloadRow) -> Self {
        let left = row.not_before.map(|at| {
            let seconds = u64::try_from(at.saturating_sub(unix_now())).unwrap_or_default();
            Duration::from_secs(seconds).min(retry::longest_wait())
        });
        Self {
            live: Progress::default(),
            error: error_of(&row),
            due: left.map(|left| Instant::now() + left),
            run: None,
            told: None,
            is_news: false,
            row,
        }
    }

    fn key(&self) -> Key {
        let row = &self.row;
        (row.anilist_id, row.episode.clone(), row.mode)
    }

    fn is_listed(&self) -> bool {
        self.row.state != JobState::Cancelled
    }

    /// Nothing is left to download.
    fn is_fetched(&self) -> bool {
        self.row.downloaded || self.row.conflict == Some(Conflict::Adopt)
    }

    fn is_open(&self) -> bool {
        !matches!(self.row.state, JobState::Completed | JobState::Cancelled)
    }

    fn is_active(&self) -> bool {
        use JobState::*;
        matches!(self.row.state, Resolving | Downloading | Finishing)
    }

    fn is_due(&self, now: Instant) -> bool {
        self.row.state == JobState::Queued
            && self.run.is_none()
            && self.due.is_none_or(|due| due <= now)
    }

    fn describe(&self) -> DownloadJob {
        describe(&self.row, &self.live, self.error.as_ref())
    }

    /// The row after `event`, or None where it means nothing.
    fn after(&self, event: Event) -> Option<DownloadRow> {
        let state = next(self.row.state, event)?;
        let mut row = self.row.clone();
        row.state = state;
        if !row.downloaded && row.tool == Some(Tool::Ffmpeg) && self.is_active() {
            // What ffmpeg has written is of no use to a later run.
            row.received_bytes = 0;
        }
        Some(row)
    }

    fn put(&mut self, row: DownloadRow) {
        if row.state != JobState::Downloading {
            self.live.speed_bps = None;
            self.live.eta_seconds = None;
        }
        if row.received_bytes == 0 {
            self.live = Progress::default();
        }
        self.row = row;
        self.is_news = true;
    }

    fn forget_error(&mut self, row: &mut DownloadRow) {
        store_error(row, None);
        row.not_before = None;
        self.error = None;
        self.due = None;
    }

    fn stop(&self) {
        if let Some(run) = &self.run {
            run.stop.cancel();
        }
    }
}

struct Queue {
    parts: DownloadsParts,
    jobs: Vec<Job>,
    /// Whether `jobs` is what is stored. The first look may have failed.
    is_loaded: bool,
    has_begun: bool,
    is_closing: bool,
    is_paused: bool,
    /// See [`Downloads::hold`].
    is_held: bool,
    paused_by: Option<CommandError>,
    in_a_row: InARow,
    told: Option<QueueSummary>,
    /// What a command was answered since the last event. The page has that as well, so it can
    /// be out of date where no event was.
    answered: Option<QueueSummary>,
    runs: JoinSet<Outcome>,
    news: mpsc::UnboundedReceiver<(i64, Said)>,
    /// Cloned into every run.
    teller: mpsc::UnboundedSender<(i64, Said)>,
}

impl Queue {
    fn new(parts: DownloadsParts) -> Self {
        let (teller, news) = mpsc::unbounded_channel();
        Self {
            is_paused: parts.store.settings().paused,
            parts,
            jobs: Vec::new(),
            is_loaded: false,
            has_begun: false,
            is_closing: false,
            is_held: false,
            paused_by: None,
            in_a_row: InARow::default(),
            told: None,
            answered: None,
            runs: JoinSet::new(),
            news,
            teller,
        }
    }

    async fn work(mut self, mut messages: mpsc::UnboundedReceiver<Message>) {
        match self.load().await {
            // A page that opens now asks for the list.
            Ok(()) => self.told = Some(self.summary()),
            Err(error) => tracing::error!(%error, "the downloads could not be read"),
        }
        loop {
            self.start_due().await;
            let wake = [self.flush(), self.next_due()].into_iter().flatten().min();
            tokio::select! {
                message = messages.recv() => match message {
                    Some(Message::Close(answer)) => {
                        self.close().await;
                        let _ = answer.send(Ok(()));
                        return;
                    }
                    Some(message) => self.handle(message).await,
                    None => return self.close().await,
                },
                Some((id, said)) = self.news.recv() => self.hear_said(id, said).await,
                Some(ended) = self.runs.join_next_with_id() => self.ended(ended).await,
                () = sleep_until(wake.unwrap_or_else(Instant::now)), if wake.is_some() => {}
            }
        }
    }

    async fn handle(&mut self, message: Message) {
        // Whoever asked may have gone. The change holds all the same.
        match message {
            Message::Enqueue(items, answer) => {
                let _ = answer.send(match self.load().await {
                    Ok(()) => self.enqueue(items).await,
                    Err(error) => Err(error),
                });
            }
            Message::List(answer) => {
                let _ = answer.send(self.load().await.map(|()| self.list()));
            }
            Message::Command(target, command, answer) => {
                let done = match self.load().await {
                    Ok(()) => self.command(target, command).await,
                    Err(error) => Err(error),
                };
                let list = done.map(|()| self.list());
                self.answered = list.as_ref().ok().map(|list| list.queue.clone());
                let _ = answer.send(list);
            }
            Message::Reorder(ids, answer) => {
                let done = match self.load().await {
                    Ok(()) => self.reorder(&ids).await,
                    Err(error) => Err(error),
                };
                let _ = answer.send(done.map(|()| self.list()));
            }
            Message::Moved(shows, replaced) => self.moved(&shows, replaced).await,
            Message::Readdressed(show, by_user) => self.readdressed(show, by_user).await,
            // The next look at the queue reads them.
            Message::SettingsChanged => {}
            Message::Begin => {
                self.has_begun = true;
                // The host has heard nothing of the jobs that were read.
                self.told = None;
                self.sweep();
            }
            Message::Hold(held) => {
                self.is_held = held;
                if held {
                    self.back_to_queue().await;
                }
            }
            Message::Close(_) => {}
        }
    }

    // What the jobs are

    /// Reads the jobs of the last run, unless that is done. As long as it fails nobody is told
    /// that there are none.
    async fn load(&mut self) -> Result<(), DownloadError> {
        if self.is_loaded {
            return Ok(());
        }
        let mut rows = self.parts.store.read().await?;
        self.is_loaded = true;
        for row in &mut rows {
            // Nothing runs yet, whatever the rows say.
            row.state = next(row.state, Event::Requeue).unwrap_or(row.state);
        }
        self.jobs = rows.into_iter().map(Job::new).collect();
        // They can be seen without it. Before one of them starts, its row is written again.
        if let Err(error) = self.parts.store.requeue().await {
            tracing::error!(%error, "the downloads could not be put back into the queue");
        }
        // The files of completed ones are in the library.
        for id in self.ids(|job| !job.is_open()) {
            self.remove(id).await;
        }
        self.settle_duplicates().await;
        Ok(())
    }

    fn ids(&self, wanted: impl Fn(&Job) -> bool) -> Vec<i64> {
        let found = self.jobs.iter().filter(|job| wanted(job));
        found.map(|job| job.row.id).collect()
    }

    fn job(&mut self, id: i64) -> Option<&mut Job> {
        self.jobs.iter_mut().find(|job| job.row.id == id)
    }

    fn summary(&self) -> QueueSummary {
        let mut summary = QueueSummary {
            paused: self.is_paused,
            paused_by: self.paused_by.clone(),
            ..QueueSummary::default()
        };
        for job in self.jobs.iter().filter(|job| job.is_listed()) {
            summary.count(job.row.id, job.row.state);
        }
        summary
    }

    fn list(&self) -> DownloadList {
        let listed = self.jobs.iter().filter(|job| job.is_listed());
        DownloadList {
            jobs: listed.map(Job::describe).collect(),
            queue: self.summary(),
        }
    }

    /// Tells the page what it may hear now, and gives the time of the next look.
    fn flush(&mut self) -> Option<Instant> {
        if !self.is_loaded {
            return None;
        }
        let now = Instant::now();
        let mut later = None;
        for job in self.jobs.iter_mut().filter(|job| job.is_news) {
            if !job.is_listed() {
                continue;
            }
            let from = job.told.map_or(now, |told| told + BETWEEN_EVENTS);
            if from > now {
                later = Some(later.map_or(from, |later: Instant| later.min(from)));
                continue;
            }
            job.told = Some(now);
            job.is_news = false;
            let patch = job.describe().status;
            let id = job.row.id;
            send(
                &self.parts,
                DownloadEvent::Changed(DownloadChanged { id, patch }),
            );
        }
        let summary = self.summary();
        let outdated = self.answered.take().is_some_and(|said| said != summary);
        if outdated || self.told.as_ref() != Some(&summary) {
            self.told = Some(summary.clone());
            send(&self.parts, DownloadEvent::Queue(summary));
        }
        later
    }

    /// Writes what a run has brought. When that fails the queue goes on with what it knows: the
    /// next start of the app then does the last step again.
    async fn keep(&mut self, id: i64, row: DownloadRow) {
        if let Err(error) = self.parts.store.save(&row).await {
            tracing::error!(%error, job = id, "the state of a download could not be stored");
        }
        if let Some(job) = self.job(id) {
            job.put(row);
        }
    }

    // Starting

    /// Stores that a job starts. When that fails it does not, and the queue pauses itself: what
    /// the job brings could not be stored either, and the next one would fare no better.
    async fn keep_start(&mut self, id: i64, row: DownloadRow) -> bool {
        if let Err(error) = self.parts.store.save(&row).await {
            tracing::error!(%error, job = id, "a download cannot be stored, so none starts");
            self.pause_for(DownloadError::from(error).into()).await;
            return false;
        }
        if let Some(job) = self.job(id) {
            job.put(row);
        }
        true
    }

    async fn pause_for(&mut self, error: CommandError) {
        tracing::warn!(code = error.code, "the queue pauses itself");
        self.is_paused = true;
        self.paused_by = Some(error);
        if let Err(error) = self.parts.store.set_paused(true).await {
            tracing::error!(%error, "the pause of the queue could not be stored");
        }
    }

    fn may_start(&self) -> bool {
        self.has_begun && !self.is_closing && !self.is_paused && !self.is_held
    }

    fn next_due(&self) -> Option<Instant> {
        let now = Instant::now();
        let waiting = self
            .jobs
            .iter()
            .filter(|job| job.row.state == JobState::Queued);
        let dues = waiting.filter_map(|job| job.due.filter(|due| *due > now));
        self.may_start().then(|| dues.min()).flatten()
    }

    async fn start_due(&mut self) {
        while self.may_start() {
            let now = Instant::now();
            // One whose tool is still ending counts: it is not over yet.
            let is_download = |job: &&Job| job.run.as_ref().is_some_and(|run| !run.is_finish);
            let running = self.jobs.iter().filter(is_download).count();
            let has_slot = running < self.parts.store.settings().parallel;
            let next = self
                .jobs
                .iter()
                .find(|job| job.is_due(now) && (has_slot || job.is_fetched()));
            let Some(job) = next else { return };
            let (id, is_fetched) = (job.row.id, job.is_fetched());
            if is_fetched {
                self.start_finish(id).await;
            } else {
                self.start(id).await;
            }
        }
    }

    /// The known files. The queue pauses itself when they cannot be read, as for any other trouble
    /// with what is stored.
    async fn files(&mut self) -> Option<Vec<DownloadFile>> {
        match self.parts.store.files().await {
            Ok(files) => Some(files),
            Err(error) => {
                tracing::error!(%error, "the downloaded files could not be read");
                self.pause_for(DownloadError::from(error).into()).await;
                None
            }
        }
    }

    async fn start(&mut self, id: i64) {
        let Some(files) = self.files().await else {
            return;
        };
        let Some(job) = self.job(id) else { return };
        let mut row = job.row.clone();
        let lengths = self.parts.names.lengths(row.anilist_id, &row.episode).await;
        let length = lengths.exact.or(lengths.usual);
        let replaces;
        (row.target_path, replaces) = self.target_of(&row, &files).await;
        if let Err(space) = self.has_room(&row, length).await {
            let error = DownloadError::DiskFull(Some(space));
            return self.pause_for(error.into()).await;
        }
        let order = Order {
            id,
            created_at: row.created_at,
            temp_dir: row.temp_dir.clone(),
            anilist_id: row.anilist_id,
            episode: row.episode.clone(),
            mode: row.mode,
            quality: row.quality,
            subtitles: row.subtitles,
            expected: length,
        };
        row.state = next(row.state, Event::Start).unwrap_or(row.state);
        let target = PathBuf::from(&row.target_path);
        // Said now, and not when an hour of downloading is done.
        let is_taken = replaces.is_none()
            && row.conflict.is_none()
            && !naming::is_open(&row.target_path)
            && fs::symlink_metadata(&target).await.is_ok();
        if let Some(job) = self.job(id) {
            job.forget_error(&mut row);
        }
        if !self.keep_start(id, row).await {
            return;
        }
        if is_taken {
            let path = target.to_string_lossy().into_owned();
            return self.failed(id, DownloadError::FileExists { path }).await;
        }

        let stop = CancellationToken::new();
        let runner = self.parts.runner.clone();
        let (teller, stopped) = (self.teller.clone(), stop.clone());
        let tell = move |news| {
            // The queue outlives its runs, except in a panic.
            let _ = teller.send((id, Said::News(news)));
        };
        let task = self
            .runs
            .spawn(async move { runner.run(order, stopped, Box::new(tell)).await });
        self.runs_now(id, task.id(), stop, false);
    }

    /// Goes on behind the download.
    async fn start_finish(&mut self, id: i64) {
        let Some(files) = self.files().await else {
            // Also for one that has just been downloaded.
            if let Some(row) = self.job(id).and_then(|job| job.after(Event::Requeue)) {
                self.keep(id, row).await;
            }
            return;
        };
        let Some(job) = self.job(id) else { return };
        let mut row = job.row.clone();
        let (path, mut replaces) = self.target_of(&row, &files).await;
        if row.placing.is_some() {
            // Cut off while it was put in its place, which stays the same. The short file that it
            // takes the place of may be there still.
            replaces = replaces.filter(|_| path == row.target_path);
        } else {
            row.target_path = path;
            if row.conflict.is_none() && replaces.is_none() && naming::is_open(&row.target_path) {
                let named = naming::with_quality(&row.target_path, row.quality_actual.as_deref());
                let taken = self.taken(&row, &files);
                let owner = |key: &str| taken.get(key).copied();
                row.target_path = naming::apart(&named, row.anilist_id, row.mode, owner);
            }
        }
        row.state = next(row.state, Event::StartFinished).unwrap_or(row.state);
        if let Some(job) = self.job(id) {
            job.forget_error(&mut row);
        }
        if !self.keep_start(id, row.clone()).await {
            // As above.
            if let Some(job) = self.job(id)
                && let Some(row) = job.after(Event::Requeue)
            {
                job.put(row);
            }
            return;
        }
        let lengths = self.parts.names.lengths(row.anilist_id, &row.episode).await;
        let order = FinishOrder {
            row,
            lengths,
            replaces,
        };
        let stop = CancellationToken::new();
        let runner = self.parts.runner.clone();
        let (teller, stopped) = (self.teller.clone(), stop.clone());
        let gate = move |placing| {
            let (answer, answered) = oneshot::channel();
            // Without a queue the answer never comes, which means no.
            let _ = teller.send((id, Said::MayPlace(placing, answer)));
            answered
        };
        let task = self
            .runs
            .spawn(async move { runner.finish(order, stopped, Box::new(gate)).await });
        self.runs_now(id, task.id(), stop, true);
    }

    fn runs_now(&mut self, id: i64, task: Id, stop: CancellationToken, is_finish: bool) {
        if let Some(job) = self.job(id) {
            job.run = Some(Run {
                task,
                stop,
                is_void: false,
                is_finish,
            });
        }
    }

    /// Where the file of a job goes, as things are now. With what it takes the place of when the
    /// user has kept a file of the episode that is too short.
    async fn target_of(
        &self,
        row: &DownloadRow,
        files: &[DownloadFile],
    ) -> (String, Option<Replaced>) {
        if row.conflict.is_some() {
            // The user has decided about this very file.
            return (row.target_path.clone(), None);
        }
        let own = files.iter().find(|known| is_of(known, row));
        if let Some(own) = own.filter(|own| own.file.incomplete.is_some())
            && is_there(own).await
        {
            let sidecar = own.file.sidecar.clone();
            return (own.file.path.clone(), Some(Replaced { sidecar }));
        }
        let path = if row.target_path.is_empty() {
            let titles = self.parts.names.titles(row.anilist_id).await;
            let subject = Subject {
                titles: &titles,
                show: row.anilist_id,
                episode: &row.episode,
                mode: row.mode,
            };
            path_in(&self.parts.store.settings(), subject)
        } else {
            row.target_path.clone()
        };
        let taken = self.taken(row, files);
        let owner = |key: &str| taken.get(key).copied();
        (naming::apart(&path, row.anilist_id, row.mode, owner), None)
    }

    /// The names that the other jobs and the known files have.
    fn taken(&self, row: &DownloadRow, files: &[DownloadFile]) -> HashMap<String, AnilistId> {
        let jobs = self
            .jobs
            .iter()
            .filter(|job| job.is_open() && job.row.id != row.id && !job.row.target_path.is_empty());
        let jobs = jobs.map(|job| (naming::key(&job.row.target_path), job.row.anilist_id));
        let files = files.iter().filter(|known| !is_of(known, row));
        let files = files.map(|known| (naming::key(&known.file.path), known.file.anilist_id));
        jobs.chain(files).collect()
    }

    /// Whether there is room for a job beside those that run, both where it is downloaded and where
    /// it goes then.
    async fn has_room(&self, row: &DownloadRow, length: Option<f64>) -> Result<(), Space> {
        let floor = self.parts.store.settings().least_free;
        let left = |row: &DownloadRow, length| {
            let whole = row
                .total_bytes
                .unwrap_or_else(|| estimate(row.quality, length));
            whole.saturating_sub(row.received_bytes)
        };
        let own = left(row, length);
        let running = self.jobs.iter().filter(|job| job.run.is_some());
        let others: u64 = running.map(|job| left(&job.row, None)).sum();
        let target = Path::new(&row.target_path);
        for (folder, needed) in [
            (Path::new(&row.temp_dir), floor + own + others),
            (target.parent().unwrap_or(target), floor + own),
        ] {
            if let Some(free) = self.parts.disk.free(folder).await
                && free < needed
            {
                return Err(Space { free, needed });
            }
        }
        Ok(())
    }

    /// Clears away the folders of jobs that no database knows any more.
    fn sweep(&self) {
        let known = self.ids(|_| true);
        let mut folders: HashSet<String> = self
            .jobs
            .iter()
            .map(|job| job.row.temp_dir.clone())
            .collect();
        folders.insert(self.parts.store.settings().temp_dir);
        if !self.is_loaded {
            // Then nobody knows which jobs there are.
            return;
        }
        // Beside the queue, for a folder may be on a slow disk. Cut off by the end of the app it does
        // the rest the next time.
        tokio::spawn(async move {
            for folder in folders {
                parts::sweep(Path::new(&folder), &known).await;
            }
        });
    }

    // What a run says

    async fn hear_said(&mut self, id: i64, said: Said) {
        match said {
            Said::News(news) => self.hear(id, news).await,
            Said::MayPlace(placing, answer) => {
                let may = self.may_place(id, placing).await;
                // A run that is gone does nothing any more.
                let _ = answer.send(may);
            }
        }
    }

    /// The gate of the finish. What the user has said since then holds: a job that was paused,
    /// cancelled or voided puts nothing into the folder.
    async fn may_place(&mut self, id: i64, placing: Placing) -> bool {
        let store = self.parts.store.clone();
        let Some(job) = self.job(id) else {
            return false;
        };
        let is_wanted = job
            .run
            .as_ref()
            .is_some_and(|run| run.is_finish && !run.is_void && !run.stop.is_cancelled());
        if !is_wanted || job.row.state != JobState::Finishing {
            return false;
        }
        let mut row = job.row.clone();
        row.placing = Some(placing);
        match store.save(&row).await {
            Ok(()) => {
                job.row = row;
                true
            }
            Err(error) => {
                tracing::error!(%error, job = id, "a file cannot be stored, so it is not placed");
                if let Some(row) = job.after(Event::Requeue) {
                    job.put(row);
                }
                self.pause_for(DownloadError::from(error).into()).await;
                false
            }
        }
    }

    async fn hear(&mut self, id: i64, news: News) {
        let Some(job) = self.job(id) else { return };
        match news {
            News::Answered => self.in_a_row.end(),
            News::Started(chosen) => {
                let Some(mut row) = job.after(Event::LinksFound) else {
                    return;
                };
                if let Some(chosen) = chosen {
                    if chosen.tool == Tool::Ffmpeg {
                        row.received_bytes = 0;
                    }
                    row.total_bytes = None;
                    row.tool = Some(chosen.tool);
                    row.quality_actual = Some(chosen.quality);
                }
                self.keep(id, row).await;
            }
            News::Subtitles(warning) => {
                if job.is_active() && job.row.subtitle_warning != warning {
                    let mut row = job.row.clone();
                    row.subtitle_warning = warning;
                    self.keep(id, row).await;
                }
            }
            News::Progress(progress) if job.row.state == JobState::Downloading => {
                job.row.received_bytes = progress.received;
                job.row.total_bytes = progress.total;
                job.live = progress;
                job.is_news = true;
            }
            // Said before the job was paused, and heard after.
            News::Progress(_) => {}
        }
    }

    async fn ended(&mut self, ended: Result<(Id, Outcome), JoinError>) {
        let was_cut_off = ended.is_err();
        let (task, outcome) = match ended {
            Ok(ended) => ended,
            Err(error) => {
                tracing::error!(panicked = error.is_panic(), "a download was cut off");
                let cut_off = DownloadError::Internal("the run was cut off");
                (error.id(), Outcome::Failed(cut_off))
            }
        };
        // What it said last comes before its end.
        while let Ok((id, said)) = self.news.try_recv() {
            self.hear_said(id, said).await;
        }
        let is_it = |job: &&mut Job| job.run.as_ref().is_some_and(|run| run.task == task);
        let Some(job) = self.jobs.iter_mut().find(is_it) else {
            return;
        };
        let Some(run) = job.run.take() else { return };
        if !matches!(outcome, Outcome::Placed(_)) && !was_cut_off {
            // It has taken back what it had begun.
            job.row.placing = None;
        }
        let (id, is_active) = (job.row.id, job.is_active());
        if !job.is_listed() {
            return self.remove(id).await;
        }
        if run.is_void {
            undo(&mut job.row).await;
            // It may have written the record anew before it stopped.
            disown(&job.row).await;
            let mut row = job.row.clone();
            self.drop_video(&mut row).await;
            return self.keep(id, row).await;
        }
        match outcome {
            Outcome::Downloaded { bytes } => {
                // Also when the job was paused in the same moment. It then goes on from here.
                let mut row = job.row.clone();
                if row.state == JobState::Resolving {
                    row.state = JobState::Downloading;
                }
                row.state = next(row.state, Event::Downloaded).unwrap_or(row.state);
                row.downloaded = true;
                row.received_bytes = bytes;
                row.total_bytes = Some(bytes);
                let goes_on = row.state == JobState::Finishing;
                self.keep(id, row).await;
                if goes_on {
                    self.start_finish(id).await;
                }
            }
            Outcome::Placed(placing) => self.placed(id, placing).await,
            Outcome::NothingThere => {
                let mut row = job.after(Event::Requeue).unwrap_or_else(|| job.row.clone());
                if row.conflict == Some(Conflict::Adopt) {
                    row.conflict = None;
                } else {
                    self.drop_video(&mut row).await;
                }
                self.keep(id, row).await;
            }
            // Somebody has given the job another state, and that holds.
            Outcome::Stopped | Outcome::Failed(_) if !is_active => {
                let row = job.row.clone();
                self.keep(id, row).await;
            }
            Outcome::Stopped => {
                self.failed(id, DownloadError::Internal("stopped by nobody"))
                    .await;
            }
            Outcome::Failed(error) => self.failed(id, error).await,
        }
    }

    /// The file is where it belongs. Also when the job was paused at the last moment: there is
    /// nothing left to go on with.
    async fn placed(&mut self, id: i64, placing: Placing) {
        let store = self.parts.store.clone();
        let Some(job) = self.job(id) else { return };
        let adopted = job.row.conflict == Some(Conflict::Adopt);
        let mut row = job.row.clone();
        job.forget_error(&mut row);
        row.state = next(row.state, Event::Placed).unwrap_or(row.state);
        row.downloaded = true;
        row.received_bytes = placing.size_bytes;
        row.total_bytes = Some(placing.size_bytes);
        row.placing = None;
        row.conflict = None;
        if adopted {
            row.quality_actual = None;
            row.subtitle_warning = None;
        } else if placing.subtitles != FileSubtitles::None {
            // They may be those of an earlier run, when the last one could not fetch them.
            let is_beside = row.subtitles == SubtitleHandling::Embed
                && placing.subtitles == FileSubtitles::Sidecar;
            row.subtitle_warning = is_beside.then_some(SubtitleWarning::KeptBeside);
        }
        let file = NewFile {
            anilist_id: row.anilist_id,
            title: row.title.clone(),
            episode: row.episode.clone(),
            mode: row.mode,
            path: row.target_path.clone(),
            size_bytes: placing.size_bytes,
            quality: row.quality_actual.clone(),
            subtitles: placing.subtitles,
            sidecar: placing.sidecar.clone(),
            incomplete: placing.incomplete,
        };
        if let Err(error) = store.complete(&row, &file).await {
            tracing::error!(%error, job = id, "a finished file could not be stored");
            // The next finish sees that the file is there, and only this is done again.
            let mut row = job.after(Event::Requeue).unwrap_or_else(|| job.row.clone());
            // A file that was adopted is the user's own. Marked as placed, it could be taken back.
            row.placing = (!adopted).then_some(placing);
            job.put(row);
            return self.pause_for(DownloadError::from(error).into()).await;
        }
        let show = row.anilist_id;
        let folder = parts::folder_of(&row.temp_dir, id);
        job.put(row);
        // Last, so that until then a repeat finds what it needs.
        if let Err(error) = parts::delete(&folder).await {
            tracing::warn!(kind = ?error.kind(), job = id, "a job folder could not be deleted");
        }
        send(&self.parts, DownloadEvent::Library(show));
        send(&self.parts, DownloadEvent::Ended { id, failed: false });
    }

    async fn failed(&mut self, id: i64, error: DownloadError) {
        let is_full = matches!(error, DownloadError::DiskFull(_));
        let is_invalid = matches!(error, DownloadError::OutputInvalid(_));
        let error = CommandError::from(error);
        tracing::warn!(
            job = id,
            code = error.code,
            detail = error.detail,
            "a download failed"
        );
        let retries = self.parts.store.settings().retries;
        let Some(job) = self.job(id) else { return };
        let attempts = job.row.attempts.saturating_add(1);
        // The same file would be found again, so this one goes. Not one of the user's.
        // This is no retry, so it happens once however many of them the user wants.
        let is_afresh =
            is_invalid && !job.row.was_invalid && job.row.conflict != Some(Conflict::Adopt);
        // A full disk is the fault of no job: it goes on when the queue does.
        let is_again = is_full || is_afresh || (error.retryable && attempts <= retries);
        let event = if is_again {
            Event::Requeue
        } else {
            Event::GiveUp
        };
        let Some(mut row) = job.after(event) else {
            return;
        };
        store_error(&mut row, Some(&error));
        job.error = Some(error.clone());
        if !is_full && !is_afresh {
            row.attempts = attempts;
        }
        if is_afresh {
            row.was_invalid = true;
            self.drop_video(&mut row).await;
            disown(&row).await;
        } else if is_again && !is_full {
            let wait = retry::wait(attempts);
            let seconds = i64::try_from(wait.as_secs()).unwrap_or(i64::MAX);
            row.not_before = Some(unix_now().saturating_add(seconds));
            job.due = Some(Instant::now() + wait);
        }
        self.keep(id, row).await;
        if event == Event::GiveUp {
            send(&self.parts, DownloadEvent::Ended { id, failed: true });
        }

        let stops = self.in_a_row.failed(id, &error.code);
        if is_full || stops {
            self.pause_for(error).await;
        }
        if is_full {
            // The others would only fail as well.
            self.back_to_queue().await;
        }
    }

    // What the user wants

    async fn enqueue(
        &mut self,
        items: Vec<(DownloadItem, ShowTitles)>,
    ) -> Result<Enqueued, DownloadError> {
        let files = self.parts.store.files().await?;
        let settings = self.parts.store.settings();
        let open = self.jobs.iter().filter(|job| job.is_open());
        let mut known: HashSet<Key> = open.map(Job::key).collect();
        let mut taken: HashMap<String, AnilistId> = HashMap::new();
        for job in self.jobs.iter().filter(|job| job.is_open()) {
            taken.insert(naming::key(&job.row.target_path), job.row.anilist_id);
        }
        let of_files: HashMap<Key, &DownloadFile> =
            files.iter().map(|known| (key_of(known), known)).collect();
        let names_of_files: HashMap<String, &DownloadFile> = files
            .iter()
            .map(|known| (naming::key(&known.file.path), known))
            .collect();

        let mut wanted = Vec::new();
        let mut refused = Vec::new();
        for (item, titles) in items {
            let DownloadItem {
                anilist_id,
                episode,
                mode,
                quality,
                subtitles,
            } = item;
            let key = (anilist_id, episode.clone(), mode);
            let is_there = match of_files.get(&key) {
                Some(file) => is_whole(file).await,
                None => false,
            };
            if is_there || !known.insert(key.clone()) {
                refused.push(RefusedItem {
                    anilist_id,
                    episode,
                    mode,
                    error: DownloadError::Duplicate.into(),
                });
                continue;
            }
            let subject = Subject {
                titles: &titles,
                show: anilist_id,
                episode: &episode,
                mode,
            };
            let owner = |name: &str| {
                let of_file = names_of_files
                    .get(name)
                    .filter(|known| key_of(known) != key)
                    .map(|known| known.file.anilist_id);
                taken.get(name).copied().or(of_file)
            };
            let target_path = naming::apart(&path_in(&settings, subject), anilist_id, mode, owner);
            taken.insert(naming::key(&target_path), anilist_id);
            wanted.push(NewDownload {
                anilist_id,
                title: titles.title,
                episode,
                mode,
                quality,
                subtitles,
                temp_dir: settings.temp_dir.clone(),
                target_path,
            });
        }
        let rows = if wanted.is_empty() {
            Vec::new()
        } else {
            self.parts.store.add(&wanted).await?
        };
        let new: Vec<Job> = rows.into_iter().map(Job::new).collect();
        let added = new.iter().map(Job::describe).collect();
        self.jobs.extend(new);
        Ok(Enqueued { added, refused })
    }

    async fn command(
        &mut self,
        target: DownloadTarget,
        command: DownloadCommand,
    ) -> Result<(), DownloadError> {
        let ids = match target {
            DownloadTarget::Job(id) => vec![id],
            DownloadTarget::All => match command {
                DownloadCommand::Pause => return self.pause_all().await,
                DownloadCommand::Resume => return self.resume_all().await,
                DownloadCommand::MoveToTop
                | DownloadCommand::AddToLibrary
                | DownloadCommand::Replace
                | DownloadCommand::UseSub
                | DownloadCommand::Keep => return Ok(()),
                DownloadCommand::Cancel => self.ids(|job| job.row.state != JobState::Completed),
                DownloadCommand::Retry | DownloadCommand::ClearFinished => self.ids(Job::is_listed),
            },
        };
        for id in ids {
            self.command_one(id, command).await?;
        }
        Ok(())
    }

    /// Stores first, so that a command that failed has changed nothing.
    async fn command_one(
        &mut self,
        id: i64,
        command: DownloadCommand,
    ) -> Result<(), DownloadError> {
        let store = self.parts.store.clone();
        let Some(job) = self.job(id) else {
            return Ok(());
        };
        let state = job.row.state;
        let event = match command {
            DownloadCommand::Pause => Event::Pause,
            DownloadCommand::Resume => Event::Resume,
            DownloadCommand::Cancel => Event::Cancel,
            DownloadCommand::Retry
            | DownloadCommand::AddToLibrary
            | DownloadCommand::Replace
            | DownloadCommand::UseSub
            | DownloadCommand::Keep => Event::Retry,
            DownloadCommand::MoveToTop => {
                let others = self.ids(|job| job.row.id != id);
                let order: Vec<i64> = std::iter::once(id).chain(others).collect();
                return self.reorder(&order).await;
            }
            DownloadCommand::ClearFinished => {
                if state == JobState::Completed {
                    store.delete(id).await?;
                    self.jobs.retain(|job| job.row.id != id);
                }
                return Ok(());
            }
        };
        let is_waiting = state == JobState::Queued && job.due.is_some();
        let had = job.row.clone();
        let mut row = match job.after(event) {
            Some(row) => row,
            // It is in the queue already, but would wait.
            None if command == DownloadCommand::Retry && is_waiting => job.row.clone(),
            None => return Ok(()),
        };
        if event == Event::Retry && !self.answer(&mut row, command).await? {
            return Ok(());
        }
        store_error(&mut row, None);
        row.not_before = None;
        if matches!(event, Event::Resume | Event::Retry) {
            row.attempts = 0;
        }
        store.save(&row).await?;
        let is_afresh = had.downloaded && !row.downloaded || had.mode != row.mode;
        if row.temp_dir != had.temp_dir {
            if let Err(error) = parts::delete(&parts::folder_of(&had.temp_dir, id)).await {
                tracing::warn!(kind = ?error.kind(), job = id, "a job folder could not be deleted");
            }
        } else if is_afresh {
            disown(&row).await;
        }
        let Some(job) = self.job(id) else {
            return Ok(());
        };
        job.forget_error(&mut row);
        job.put(row);
        if matches!(event, Event::Pause | Event::Cancel) {
            job.stop();
        }
        if event == Event::Cancel && job.run.is_none() {
            self.remove(id).await;
        }
        Ok(())
    }

    /// What the user has said about a failure, put into the row that is tried again. False when it
    /// does not answer this failure.
    async fn answer(
        &self,
        row: &mut DownloadRow,
        command: DownloadCommand,
    ) -> Result<bool, DownloadError> {
        let code = row.error_code.clone().unwrap_or_default();
        let is_taken = code == "downloads.file_exists";
        let was_adopted = row.conflict == Some(Conflict::Adopt);
        match command {
            DownloadCommand::AddToLibrary if is_taken => row.conflict = Some(Conflict::Adopt),
            DownloadCommand::Replace if is_taken || was_adopted => {
                row.conflict = Some(Conflict::Replace);
            }
            DownloadCommand::Keep => {
                let error = error_of(row).filter(|_| code == "downloads.output_invalid");
                if !error.is_some_and(|error| error.params.contains_key("found_s")) {
                    return Ok(false);
                }
                row.keeps_anyway = true;
            }
            DownloadCommand::UseSub if row.mode == Mode::Dub => {
                self.use_sub(row).await?;
            }
            DownloadCommand::Retry => {
                row.conflict = None;
                row.keeps_anyway = false;
                if code == "downloads.output_invalid" {
                    row.was_invalid = false;
                    if !was_adopted {
                        forget_download(row);
                        row.target_path = self.named(row).await?;
                    }
                }
                if code == "downloads.permission_denied" {
                    // The user may have chosen other folders since then.
                    row.target_path = self.named(row).await?;
                    if !row.downloaded {
                        row.temp_dir = self.parts.store.settings().temp_dir;
                    }
                }
            }
            _ => return Ok(false),
        }
        Ok(true)
    }

    async fn use_sub(&self, row: &mut DownloadRow) -> Result<(), DownloadError> {
        let key = (row.anilist_id, row.episode.clone(), Mode::Sub);
        let files = self.parts.store.files().await?;
        let is_there = match files.iter().find(|known| key_of(known) == key) {
            Some(file) => is_whole(file).await,
            None => false,
        };
        if is_there
            || self
                .jobs
                .iter()
                .any(|job| job.is_open() && job.key() == key)
        {
            return Err(DownloadError::Duplicate);
        }
        row.mode = Mode::Sub;
        row.conflict = None;
        row.keeps_anyway = false;
        row.was_invalid = false;
        forget_download(row);
        row.target_path = self.named(row).await?;
        Ok(())
    }

    /// The video of a job is no good. The next one can have another quality, so the name is open
    /// again as well. Not before what lies under the old one was taken back.
    async fn drop_video(&self, row: &mut DownloadRow) {
        forget_download(row);
        match self.named(row).await {
            Ok(path) => row.target_path = path,
            Err(error) => tracing::error!(%error, job = row.id, "a download keeps its old name"),
        }
    }

    /// The name of a job as it would get it now. What the user has decided about a file holds for
    /// that file, so with a decision the name stays.
    async fn named(&self, row: &DownloadRow) -> Result<String, DownloadError> {
        if row.conflict.is_some() {
            return Ok(row.target_path.clone());
        }
        let files = self.parts.store.files().await?;
        let unnamed = DownloadRow {
            target_path: String::new(),
            ..row.clone()
        };
        Ok(self.target_of(&unnamed, &files).await.0)
    }

    async fn pause_all(&mut self) -> Result<(), DownloadError> {
        self.parts.store.set_paused(true).await?;
        self.is_paused = true;
        self.paused_by = None;
        self.back_to_queue().await;
        Ok(())
    }

    async fn resume_all(&mut self) -> Result<(), DownloadError> {
        self.parts.store.set_paused(false).await?;
        self.is_paused = false;
        self.paused_by = None;
        self.in_a_row.end();
        Ok(())
    }

    /// Stops everything that runs, to go on later.
    async fn back_to_queue(&mut self) {
        for id in self.ids(Job::is_active) {
            let Some(job) = self.job(id) else { continue };
            job.stop();
            if let Some(row) = job.after(Event::Requeue) {
                self.keep(id, row).await;
            }
        }
    }

    async fn reorder(&mut self, ids: &[i64]) -> Result<(), DownloadError> {
        let place = |id: i64| {
            ids.iter()
                .position(|known| *known == id)
                .unwrap_or(ids.len())
        };
        let mut order = self.ids(|_| true);
        order.sort_by_key(|id| place(*id));
        self.parts.store.put_in_order(&order).await?;
        self.jobs.sort_by_key(|job| place(job.row.id));
        Ok(())
    }

    /// Takes a job away with what it has in its folder. If the files stay, so does the row, and the
    /// next start tries again.
    async fn remove(&mut self, id: i64) {
        let Some(at) = self.jobs.iter().position(|job| job.row.id == id) else {
            return;
        };
        let mut row = self.jobs.remove(at).row;
        if row.state != JobState::Completed {
            let was_placing = row.placing.is_some();
            undo(&mut row).await;
            // Before the video goes: without it a file that was to be replaced would pass for the
            // new one if the app ended now.
            if was_placing && let Err(error) = self.parts.store.save(&row).await {
                tracing::error!(%error, job = id, "the files of a download stay");
                return;
            }
        }
        let folder: PathBuf = parts::folder_of(&row.temp_dir, id);
        if let Err(error) = parts::delete(&folder).await {
            tracing::warn!(kind = ?error.kind(), job = id, "a job folder could not be deleted");
            return;
        }
        if let Err(error) = self.parts.store.delete(id).await {
            tracing::error!(%error, job = id, "a download that is over stays stored");
        }
    }

    // A show has another ID

    async fn moved(&mut self, shows: &[AnilistId], replaced: Option<AnilistId>) {
        // Its own jobs are only known until the rows are read again, and they must not win over
        // those that have come to it.
        for id in self.ids(|job| Some(job.row.anilist_id) == replaced) {
            self.start_over(id, true).await;
        }
        let rows = match self.parts.store.read().await {
            Ok(rows) => rows,
            Err(error) => {
                tracing::error!(%error, "the downloads could not be read again");
                return;
            }
        };
        for stored in rows {
            let is_named = shows.contains(&stored.anilist_id);
            let Some(job) = self.job(stored.id) else {
                continue;
            };
            if !is_named && job.row.anilist_id == stored.anilist_id {
                continue;
            }
            let title = self.parts.names.titles(stored.anilist_id).await.title;
            let Some(job) = self.job(stored.id) else {
                continue;
            };
            let mut row = job.row.clone();
            row.anilist_id = stored.anilist_id;
            if !title.is_empty() {
                row.title = title;
            }
            if row == job.row {
                continue;
            }
            // A finish that is under way goes on with the name it was given.
            let is_finishing = job.run.as_ref().is_some_and(|run| run.is_finish);
            let keeps_name = is_finishing || row.placing.is_some();
            if job.is_open() && !keeps_name {
                match self.named(&row).await {
                    Ok(path) => row.target_path = path,
                    Err(error) => tracing::error!(%error, "a download keeps its old name"),
                }
            }
            self.keep(stored.id, row).await;
        }
        self.settle_duplicates().await;
    }

    async fn readdressed(&mut self, show: AnilistId, by_user: bool) {
        if let Err(error) = self.load().await {
            tracing::error!(%error, "the downloads could not be read");
            return;
        }
        // The rows say which jobs went along to another show.
        let rows = match self.parts.store.read().await {
            Ok(rows) => rows,
            Err(error) => {
                tracing::error!(%error, "the downloads could not be read again");
                return;
            }
        };
        for row in rows.iter().filter(|row| row.anilist_id == show) {
            self.start_over(row.id, by_user).await;
        }
    }

    async fn start_over(&mut self, id: i64, by_user: bool) {
        let Some(job) = self.job(id) else { return };
        // What a resolve reveals, a run that resolves sees for itself. Started again for it, a job
        // could go on for ever.
        let goes_on = job.row.state == JobState::Resolving && !by_user;
        let mut row = if goes_on {
            job.row.clone()
        } else {
            let Some(row) = job.after(Event::StartOver) else {
                return;
            };
            if let Some(run) = &mut job.run {
                run.is_void = true;
                run.stop.cancel();
            }
            DownloadRow { attempts: 0, ..row }
        };
        let has_run = job.run.is_some();
        let is_void = job.run.as_ref().is_some_and(|run| run.is_void);
        job.forget_error(&mut row);
        row.tool = None;
        row.quality_actual = None;
        row.subtitle_warning = None;
        row.was_invalid = false;
        row.keeps_anyway = false;
        row.conflict = None;
        if !has_run {
            // Left by a run that was cut off. One that goes on now is undone at its end.
            undo(&mut row).await;
        }
        if is_void {
            // The rest at the end of the run.
            forget_download(&mut row);
        } else {
            self.drop_video(&mut row).await;
        }
        tracing::info!(job = id, "a download starts over from another address");
        disown(&row).await;
        self.keep(id, row).await;
    }

    /// Two jobs for the same episode can come of a correction. The one that is further stays, and
    /// none where the episode is there already.
    async fn settle_duplicates(&mut self) {
        let mut known = HashSet::new();
        match self.parts.store.files().await {
            Ok(files) => {
                for file in &files {
                    let mut jobs = self.jobs.iter().filter(|job| job.is_open());
                    // The others are not looked at: each look at a slow disk holds up the queue.
                    let matters = jobs.clone().any(|job| is_of(file, &job.row));
                    // What a job has just placed there itself, it only has to index.
                    let is_own = jobs.any(|job| has_placed(&job.row, file));
                    if matters && !is_own && is_whole(file).await {
                        known.insert(key_of(file));
                    }
                }
            }
            Err(error) => tracing::error!(%error, "the downloaded files could not be read"),
        }
        let mut by_worth: Vec<&Job> = self.jobs.iter().filter(|job| job.is_open()).collect();
        by_worth.sort_by_key(|job| {
            Reverse((
                job.row.placing.is_some(),
                job.row.downloaded,
                job.row.received_bytes,
                job.run.is_some(),
            ))
        });
        let doubled = by_worth.into_iter().filter(|job| !known.insert(job.key()));
        let ids: Vec<i64> = doubled.map(|job| job.row.id).collect();
        for id in ids {
            tracing::info!(job = id, "a download is there twice, so this one goes");
            if let Err(error) = self.command_one(id, DownloadCommand::Cancel).await {
                tracing::error!(%error, job = id, "a doubled download stays");
            }
        }
    }

    // The end

    async fn close(&mut self) {
        self.is_closing = true;
        self.back_to_queue().await;
        // A finish may be waiting for its answer.
        while !self.runs.is_empty() {
            tokio::select! {
                Some((id, said)) = self.news.recv() => self.hear_said(id, said).await,
                Some(ended) = self.runs.join_next_with_id() => self.ended(ended).await,
            }
        }
        self.flush();
    }
}

fn key_of(known: &DownloadFile) -> Key {
    let file = &known.file;
    (file.anilist_id, file.episode.clone(), file.mode)
}

fn is_of(known: &DownloadFile, row: &DownloadRow) -> bool {
    let file = &known.file;
    (file.anilist_id, &file.episode, file.mode) == (row.anilist_id, &row.episode, row.mode)
}

/// Whether the file of a row in the index is the one that this very job was about to place.
fn has_placed(row: &DownloadRow, known: &DownloadFile) -> bool {
    row.placing.is_some()
        && is_of(known, row)
        && naming::key(&row.target_path) == naming::key(&known.file.path)
}

/// Whether the episode need not be downloaded. One that the user kept too short may be.
async fn is_whole(known: &DownloadFile) -> bool {
    known.file.incomplete.is_none() && is_there(known).await
}

/// Asks the disk. The mark that a file is missing is only as new as the last look at the library,
/// and a drive may have come or gone since.
async fn is_there(known: &DownloadFile) -> bool {
    size_of(Path::new(&known.file.path)).await.is_some()
}

fn path_in(settings: &QueueSettings, subject: Subject<'_>) -> String {
    let path = naming::path_of(&settings.template, subject);
    let path = Path::new(&settings.folder).join(path);
    path.to_string_lossy().into_owned()
}

fn forget_download(row: &mut DownloadRow) {
    row.downloaded = false;
    row.received_bytes = 0;
    row.total_bytes = None;
}

/// Takes away what a job has put into the folder of the user. A file that was adopted is the
/// user's own.
async fn undo(row: &mut DownloadRow) {
    if row.conflict != Some(Conflict::Adopt) {
        take_back(row).await;
    }
    row.placing = None;
}

async fn disown(row: &DownloadRow) {
    let folder = parts::folder_of(&row.temp_dir, row.id);
    if let Err(error) = parts::disown(&folder).await {
        tracing::error!(kind = ?error.kind(), job = row.id, "parts of another show stay");
    }
}

fn send(parts: &DownloadsParts, event: DownloadEvent) {
    // The page may be gone already when the app ends.
    let _ = parts.events.send(event);
}
