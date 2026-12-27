// SPDX-License-Identifier: GPL-3.0-or-later

//! The queue: one task that owns every job, starts their runs and is the only one to write
//! their state. Whatever happens at the same time reaches it one after the other.

use std::cmp::Reverse;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use moonreel_common::error::CommandError;
use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode};
use moonreel_common::time::unix_now;
use moonreel_storage::{DownloadRow, NewDownload};
use tokio::sync::{mpsc, oneshot};
use tokio::task::{Id, JoinError, JoinSet};
use tokio::time::{Instant, sleep_until};
use tokio_util::sync::CancellationToken;

use crate::DownloadError;
use crate::job::{
    DownloadChanged, DownloadCommand, DownloadItem, DownloadJob, DownloadList, DownloadTarget,
    Enqueued, Event, JobState, QueueSummary, RefusedItem, Tool, describe, error_of, next,
    store_error,
};
use crate::parts;
use crate::progress::Progress;
use crate::retry::{self, InARow};
use crate::store::JobStore;
use crate::worker::{News, Order, Outcome, Runner};

/// The page hears of one job at most this often.
const BETWEEN_EVENTS: Duration = Duration::from_millis(500);

#[derive(Debug, Clone, PartialEq)]
pub enum DownloadEvent {
    Changed(DownloadChanged),
    Queue(QueueSummary),
}

/// What the queue asks about a show.
#[async_trait]
pub trait ShowNames: Send + Sync {
    /// In the language that is set. Empty when nothing is known.
    async fn title(&self, show: AnilistId) -> String;
    /// How long an episode usually is, in seconds.
    async fn episode_length(&self, show: AnilistId) -> Option<f64>;
}

pub struct DownloadsParts {
    pub store: Arc<dyn JobStore>,
    pub runner: Arc<dyn Runner>,
    pub names: Arc<dyn ShowNames>,
    pub events: mpsc::UnboundedSender<DownloadEvent>,
}

type Answer<T> = oneshot::Sender<Result<T, DownloadError>>;

enum Message {
    Enqueue(Vec<(DownloadItem, String)>, Answer<Enqueued>),
    List(Answer<DownloadList>),
    Command(DownloadTarget, DownloadCommand, Answer<DownloadList>),
    Reorder(Vec<i64>, Answer<DownloadList>),
    Moved(Vec<AnilistId>),
    Readdressed(AnilistId, bool),
    SettingsChanged,
    Begin,
    Close(Answer<()>),
}

/// The downloads of the app. Every call is one message to the queue.
pub struct Downloads {
    messages: mpsc::UnboundedSender<Message>,
    names: Arc<dyn ShowNames>,
}

impl Downloads {
    /// Reads the jobs of the last run. None of them starts before [`Self::begin`].
    pub fn new(parts: DownloadsParts) -> Self {
        let (messages, received) = mpsc::unbounded_channel();
        let names = parts.names.clone();
        tokio::spawn(Queue::new(parts).work(received));
        Self { messages, names }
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
        let mut named: Vec<(DownloadItem, String)> = Vec::with_capacity(items.len());
        for item in items {
            let known = named
                .iter()
                .find(|(known, _)| known.anilist_id == item.anilist_id);
            let title = match known {
                Some((_, title)) => title.clone(),
                None => self.names.title(item.anilist_id).await,
            };
            named.push((item, title));
        }
        self.ask(|answer| Message::Enqueue(named, answer)).await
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

    /// The stored jobs of these shows may belong to another show now.
    pub fn moved(&self, shows: &[AnilistId]) {
        self.tell(Message::Moved(shows.to_vec()));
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
    paused_by: Option<CommandError>,
    in_a_row: InARow,
    told: Option<QueueSummary>,
    runs: JoinSet<Outcome>,
    news: mpsc::UnboundedReceiver<(i64, News)>,
    /// Cloned into every run.
    teller: mpsc::UnboundedSender<(i64, News)>,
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
            paused_by: None,
            in_a_row: InARow::default(),
            told: None,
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
                Some((id, news)) = self.news.recv() => self.hear(id, news).await,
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
                let _ = answer.send(done.map(|()| self.list()));
            }
            Message::Reorder(ids, answer) => {
                let done = match self.load().await {
                    Ok(()) => self.reorder(&ids).await,
                    Err(error) => Err(error),
                };
                let _ = answer.send(done.map(|()| self.list()));
            }
            Message::Moved(shows) => self.moved(&shows).await,
            Message::Readdressed(show, by_user) => self.readdressed(show, by_user).await,
            // The next look at the queue reads them.
            Message::SettingsChanged => {}
            Message::Begin => self.has_begun = true,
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
        for id in self.ids(|job| !job.is_listed()) {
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
        if self.told.as_ref() != Some(&summary) {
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
        self.has_begun && !self.is_closing && !self.is_paused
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
            let running = self.jobs.iter().filter(|job| job.run.is_some()).count();
            let has_slot = running < self.parts.store.settings().parallel;
            let next = self
                .jobs
                .iter()
                .find(|job| job.is_due(now) && (has_slot || job.row.downloaded));
            let Some(row) = next.map(|job| job.row.clone()) else {
                return;
            };
            if row.downloaded {
                self.start_finished(row).await;
            } else {
                self.start(row).await;
            }
        }
    }

    /// Goes on behind the download, if the video is still there.
    async fn start_finished(&mut self, mut row: DownloadRow) {
        let id = row.id;
        if parts::has_video(&parts::folder_of(&row.temp_dir, id)).await {
            row.state = next(row.state, Event::StartFinished).unwrap_or(row.state);
        } else {
            row.downloaded = false;
            row.received_bytes = 0;
        }
        self.keep_start(id, row).await;
    }

    async fn start(&mut self, mut row: DownloadRow) {
        let id = row.id;
        let order = Order {
            id,
            created_at: row.created_at,
            temp_dir: row.temp_dir.clone(),
            anilist_id: row.anilist_id,
            episode: row.episode.clone(),
            mode: row.mode,
            quality: row.quality,
            expected: None,
        };
        row.state = next(row.state, Event::Start).unwrap_or(row.state);
        if let Some(job) = self.job(id) {
            job.forget_error(&mut row);
        }
        if !self.keep_start(id, row).await {
            return;
        }

        let stop = CancellationToken::new();
        let (runner, names) = (self.parts.runner.clone(), self.parts.names.clone());
        let (teller, stopped) = (self.teller.clone(), stop.clone());
        let task = self.runs.spawn(async move {
            let expected = names.episode_length(order.anilist_id).await;
            let tell = move |news| {
                // The queue outlives its runs, except in a panic.
                let _ = teller.send((id, news));
            };
            runner
                .run(Order { expected, ..order }, stopped, Box::new(tell))
                .await
        });
        if let Some(job) = self.job(id) {
            job.run = Some(Run {
                task: task.id(),
                stop,
                is_void: false,
            });
        }
    }

    // What a run says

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
        let (task, outcome) = match ended {
            Ok(ended) => ended,
            Err(error) => {
                tracing::error!(panicked = error.is_panic(), "a download was cut off");
                let cut_off = DownloadError::Internal("the run was cut off");
                (error.id(), Outcome::Failed(cut_off))
            }
        };
        // What it said last comes before its end.
        while let Ok((id, news)) = self.news.try_recv() {
            self.hear(id, news).await;
        }
        let is_it = |job: &&mut Job| job.run.as_ref().is_some_and(|run| run.task == task);
        let Some(job) = self.jobs.iter_mut().find(is_it) else {
            return;
        };
        let is_void = job.run.take().is_some_and(|run| run.is_void);
        let (id, is_active) = (job.row.id, job.is_active());
        if !job.is_listed() {
            return self.remove(id).await;
        }
        if is_void {
            // It may have written the record anew before it stopped.
            return disown(&job.row).await;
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
                self.keep(id, row).await;
            }
            // Somebody has given the job another state, and that holds.
            Outcome::Stopped | Outcome::Failed(_) if !is_active => {}
            Outcome::Stopped => {
                self.failed(id, DownloadError::Internal("stopped by nobody"))
                    .await;
            }
            Outcome::Failed(error) => self.failed(id, error).await,
        }
    }

    async fn failed(&mut self, id: i64, error: DownloadError) {
        let is_full = matches!(error, DownloadError::DiskFull);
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
        // A full disk is the fault of no job: it goes on when the queue does.
        let is_again = is_full || (error.retryable && attempts <= retries);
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
        if !is_full {
            row.attempts = attempts;
        }
        if is_again && !is_full {
            let wait = retry::wait(attempts);
            let seconds = i64::try_from(wait.as_secs()).unwrap_or(i64::MAX);
            row.not_before = Some(unix_now().saturating_add(seconds));
            job.due = Some(Instant::now() + wait);
        }
        self.keep(id, row).await;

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
        items: Vec<(DownloadItem, String)>,
    ) -> Result<Enqueued, DownloadError> {
        let listed = self.jobs.iter().filter(|job| job.is_listed());
        let mut known: HashSet<Key> = listed.map(Job::key).collect();
        let temp_dir = self.parts.store.settings().temp_dir;
        let mut wanted = Vec::new();
        let mut refused = Vec::new();
        for (item, title) in items {
            let DownloadItem {
                anilist_id,
                episode,
                mode,
                quality,
                subtitles,
            } = item;
            if !known.insert((anilist_id, episode.clone(), mode)) {
                refused.push(RefusedItem {
                    anilist_id,
                    episode,
                    mode,
                    error: DownloadError::Duplicate.into(),
                });
                continue;
            }
            wanted.push(NewDownload {
                anilist_id,
                title,
                episode,
                mode,
                quality,
                subtitles,
                temp_dir: temp_dir.clone(),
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
                DownloadCommand::MoveToTop => return Ok(()),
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
            DownloadCommand::Retry => Event::Retry,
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
        let mut row = match job.after(event) {
            Some(row) => row,
            // It is in the queue already, but would wait.
            None if event == Event::Retry && is_waiting => job.row.clone(),
            None => return Ok(()),
        };
        store_error(&mut row, None);
        row.not_before = None;
        if matches!(event, Event::Resume | Event::Retry) {
            row.attempts = 0;
        }
        store.save(&row).await?;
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

    /// Takes a cancelled job away with its files. If the files stay, so does the row, and the
    /// next start tries again.
    async fn remove(&mut self, id: i64) {
        let Some(at) = self.jobs.iter().position(|job| job.row.id == id) else {
            return;
        };
        let row = self.jobs.remove(at).row;
        let folder: PathBuf = parts::folder_of(&row.temp_dir, id);
        if let Err(error) = parts::delete(&folder).await {
            tracing::warn!(kind = ?error.kind(), job = id, "a job folder could not be deleted");
            return;
        }
        if let Err(error) = self.parts.store.delete(id).await {
            tracing::error!(%error, job = id, "a cancelled download stays stored");
        }
    }

    // A show has another ID

    async fn moved(&mut self, shows: &[AnilistId]) {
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
            let title = self.parts.names.title(stored.anilist_id).await;
            let Some(job) = self.job(stored.id) else {
                continue;
            };
            let mut row = job.row.clone();
            row.anilist_id = stored.anilist_id;
            if !title.is_empty() {
                row.title = title;
            }
            if row != job.row {
                self.keep(stored.id, row).await;
            }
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
        job.forget_error(&mut row);
        row.downloaded = false;
        row.received_bytes = 0;
        row.total_bytes = None;
        row.tool = None;
        row.quality_actual = None;
        tracing::info!(job = id, "a download starts over from another address");
        disown(&row).await;
        self.keep(id, row).await;
    }

    /// Two jobs for the same episode can come of a correction. The one that is further stays.
    async fn settle_duplicates(&mut self) {
        let mut by_worth: Vec<&Job> = self.jobs.iter().filter(|job| job.is_listed()).collect();
        by_worth.sort_by_key(|job| {
            Reverse((
                job.row.state == JobState::Completed,
                job.row.downloaded,
                job.row.received_bytes,
                job.run.is_some(),
            ))
        });
        let mut known = HashSet::new();
        let doubled = by_worth.into_iter().filter(|job| !known.insert(job.key()));
        let ids: Vec<i64> = doubled
            .filter(|job| job.row.state != JobState::Completed)
            .map(|job| job.row.id)
            .collect();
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
        while let Some(ended) = self.runs.join_next_with_id().await {
            self.ended(ended).await;
        }
        self.flush();
    }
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
