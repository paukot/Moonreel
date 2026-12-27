// SPDX-License-Identifier: GPL-3.0-or-later

//! The playback session: one task that owns everything about what plays
//! (docs/05-player.md, A playback session, step by step).
//!
//! The task only waits in [`Stage::next_input`]. Whatever takes long (the engine, a player that
//! starts) runs beside it, so a command is heard in every state. Dropping such a [`Work`] ends
//! it, and with it the engine's processes.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use moonreel_common::error::{CommandError, ErrorParam};
use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode, QualityPref, StreamLink};
use moonreel_common::redact::mark_show;
use moonreel_common::time::unix_now;
use moonreel_common::toast::{Toast, ToastLevel};
use moonreel_engine::{Engine, EngineError, Resolved, StartedBy, WantedShow, link_choice};
use moonreel_storage::settings::{Backend, ResumePolicy, Settings};
use moonreel_storage::{Position, SegmentKind, StoredSegment};
use moonreel_tools::distro;
use tokio::sync::{mpsc, oneshot, watch};
use tokio::time::{Instant, sleep_until, timeout};
use tokio_util::sync::CancellationToken;
use tokio_util::task::AbortOnDropHandle;

use crate::error::PlayerError;
use crate::extras::ShowExtras;
use crate::media_controls::{MediaKey, MediaPort, now_playing};
use crate::port::{Media, PlayerPort, PortCommand, PortEvent, PortEvents};
use crate::progress::{LocalFile, SessionStore, Sitting};
use crate::rules;
use crate::segments::{self, SkipSegment};
use crate::types::{
    BackendInfo, Capabilities, EpisodeRange, NextOffer, PlaybackRequest, PlayerCommand,
    PlayerEvent, PlayerSnapshot, PlayerState, StartAt, Unavailable, backend_name,
};

const SAVE_EVERY: Duration = Duration::from_secs(5);
/// How often a moving position is told to the page.
const TELL_EVERY: Duration = Duration::from_secs(1);
const LINKS_KEPT: Duration = Duration::from_secs(10 * 60);
/// A stream has to play so many seconds after a failure before another one is tried again. So
/// however it fails, an episode costs the source only so many requests.
const FAILURES_APART: f64 = 2.0 * 60.0;
/// A position that moves on by more seconds than this at once has jumped, not played.
const JUMP: f64 = 5.0;
/// A player that hangs must not take the session with it.
const PORT_ANSWERS: Duration = Duration::from_secs(2);
const LOUDEST: u8 = 100;
/// So close to its target a jump has arrived where it was asked to go.
const NEAR: f64 = 2.0;
/// For how long the user is asked whether they watched an episode.
const ASKS_FOR: Duration = Duration::from_secs(30);

pub struct PlayerParts {
    pub engine: Arc<dyn Engine>,
    /// The back ends of this build.
    pub ports: Vec<Arc<dyn PlayerPort>>,
    pub store: Arc<dyn SessionStore>,
    pub extras: Arc<dyn ShowExtras>,
    /// The system's media keys.
    pub media: Arc<dyn MediaPort>,
}

/// Plays one episode at a time. When it is dropped, the session ends as if it was stopped.
pub struct Player {
    messages: mpsc::UnboundedSender<Message>,
    /// Not a message, which would wait behind the others.
    closing: CancellationToken,
    snapshots: watch::Receiver<Option<PlayerSnapshot>>,
    ports: Vec<Arc<dyn PlayerPort>>,
    store: Arc<dyn SessionStore>,
    last_id: AtomicU64,
}

enum Message {
    Play(u64, PlaybackRequest),
    Command(PlayerCommand),
    Key(MediaKey),
    MarksCleared(Option<AnilistId>),
    Moved {
        from: WantedShow,
        to: AnilistId,
        title: Option<String>,
        done: oneshot::Sender<()>,
    },
}

impl Player {
    /// Needs a Tokio runtime around it.
    pub fn start(parts: PlayerParts) -> (Self, mpsc::UnboundedReceiver<PlayerEvent>) {
        let (messages, inbox) = mpsc::unbounded_channel();
        let (events, told) = mpsc::unbounded_channel();
        let (sender, snapshots) = watch::channel(None);
        let ports = parts.ports.clone();
        let store = parts.store.clone();
        // Weak: the player ends when its handle is dropped, whoever else could send.
        let keys = messages.downgrade();
        parts.media.listen(Arc::new(move |key| {
            if let Some(messages) = keys.upgrade() {
                // Refused when the session's task has ended, and then nothing plays.
                drop(messages.send(Message::Key(key)));
            }
        }));
        let closing = CancellationToken::new();
        let stage = Stage {
            parts,
            inbox,
            closing: closing.clone(),
            player_hangs: false,
            snapshots: sender,
            events,
            session: None,
        };
        tokio::spawn(stage.run());
        let player = Self {
            messages,
            closing,
            snapshots,
            ports,
            store,
            last_id: AtomicU64::new(0),
        };
        (player, told)
    }

    /// Ends the running session and starts another, whose ID this gives. How it goes, errors
    /// included, is told by the snapshots.
    pub fn play(&self, request: PlaybackRequest) -> u64 {
        let id = self.last_id.fetch_add(1, Ordering::Relaxed) + 1;
        self.send(Message::Play(id, request));
        id
    }

    /// A command that means nothing in the present state does nothing.
    pub fn command(&self, command: PlayerCommand) {
        self.send(Message::Command(command));
    }

    /// What was watched of `show`, or of every show, is forgotten: a mark that the session had
    /// stored is stored again.
    pub fn marks_cleared(&self, show: Option<AnilistId>) {
        self.send(Message::MarksCleared(show));
    }

    /// The show `from` is `to` from here on. When this returns, a session that plays it saves
    /// nothing more under the old ID, so that what is stored can be moved.
    pub async fn moved(&self, from: WantedShow, to: AnilistId, title: Option<String>) {
        let (done, is_done) = oneshot::channel();
        self.send(Message::Moved {
            from,
            to,
            title,
            done,
        });
        // An error says that the task has ended, and then it saves nothing at all.
        drop(is_done.await);
    }

    /// The session as it is now: a countdown has the seconds that are left of it.
    pub fn snapshot(&self) -> Option<PlayerSnapshot> {
        let mut snapshot = self.snapshots.borrow().clone()?;
        if let (Some(offer), Some(due)) = (&mut snapshot.next_offer, snapshot.offer_due) {
            offer.seconds = seconds_left(due);
        }
        Some(snapshot)
    }

    /// The session now, and every change of it. None before the first one.
    pub fn snapshots(&self) -> watch::Receiver<Option<PlayerSnapshot>> {
        self.snapshots.clone()
    }

    /// The back ends of this build that can be picked.
    pub async fn backends(&self) -> Vec<BackendInfo> {
        let mut backends = Vec::new();
        for port in self.ports.iter().filter(|port| port.is_listed()) {
            let info = port.info().await;
            let control = port.capabilities().control;
            backends.push(BackendInfo { control, ..info });
        }
        let wanted = self.store.settings().default_backend;
        let used = rules::backends_to_try(wanted).find_map(|backend| {
            let is_it = |info: &BackendInfo| info.backend == backend && info.available;
            backends.iter().position(is_it)
        });
        if let Some(used) = used {
            backends[used].used = true;
        }
        backends
    }

    /// Ends the session as `Stop` does, then every player that Moonreel controls. Returns when
    /// both are done. What was asked for and not begun is left out. Nothing can be played
    /// afterwards.
    pub async fn close(&self) {
        self.closing.cancel();
        // By the end of the task.
        self.messages.closed().await;
    }

    fn send(&self, message: Message) {
        if self.messages.send(message).is_err() {
            tracing::warn!("nothing is played any more");
        }
    }
}

type Work<T> = AbortOnDropHandle<T>;

fn work<T: Send + 'static>(run: impl Future<Output = T> + Send + 'static) -> Work<T> {
    AbortOnDropHandle::new(tokio::spawn(run))
}

/// Ends `work` and waits until nothing of it runs any more.
async fn end<T>(work: Work<T>) {
    work.abort();
    // Cancelled, or done in the meantime. Neither matters.
    drop(work.await);
}

/// A panic in a piece of work fails the session, not the task.
async fn result_of<T>(work: &mut Work<Result<T, CommandError>>) -> Result<T, CommandError> {
    let panicked = |_| Err(CommandError::internal("a step of the session panicked"));
    work.await.unwrap_or_else(panicked)
}

/// Where an episode comes from.
enum Source {
    Stream(Resolved),
    File {
        file: LocalFile,
        /// The episodes that are known without asking the source.
        list: Vec<EpisodeNumber>,
    },
}

enum Phase {
    Resolving(Work<Result<Source, CommandError>>),
    /// The work is there until the player has taken the file.
    Loading(Option<Work<Result<Started, CommandError>>>),
    Playing,
    /// Without an offer the episode list is still awaited.
    Ended(Option<Offer>),
    /// The user is asked whether the episode was watched. No answer by then means no.
    Asking(Instant),
}

struct Offer {
    next: EpisodeNumber,
    due: Instant,
}

/// A player that has taken the file.
struct Started {
    port: Arc<dyn PlayerPort>,
    events: PortEvents,
    /// The first one that should have.
    failed: Option<Backend>,
}

struct Session {
    id: u64,
    show: WantedShow,
    anilist_id: Option<AnilistId>,
    title: String,
    mode: Mode,
    quality: QualityPref,
    /// The one in use, or the one to try first.
    backend: Backend,
    port: Option<Arc<dyn PlayerPort>>,
    events: Option<PortEvents>,
    /// The events are still those of an episode that was left. Only what they say about the
    /// player itself counts, until another file is loaded.
    events_are_old: bool,
    control_lost: bool,
    /// The player of this file was started and cannot be controlled: nothing is heard of it
    /// until it ends.
    launched: bool,
    volume: u8,
    muted: bool,
    speed: f64,
    /// The volume and speed it began with. Only what was changed since is written back: the
    /// settings may have been changed meanwhile.
    began_with: (u8, f64),
    subtitles_visible: bool,
    subtitle_scale: f64,
    /// The episodes to play one after the other, the one on screen among them. Empty without
    /// a range.
    range: Vec<EpisodeNumber>,
    /// The engine's, or for a downloaded episode what is known without it.
    list: Option<Vec<EpisodeNumber>>,
    /// The engine has given its list.
    is_listed: bool,
    listing: Option<Work<Option<Vec<EpisodeNumber>>>>,
    poster: Poster,
    phase: Phase,
    file: File,
    told_not_saved: bool,
    /// Stored progress has changed since the page was last told.
    library_changed: bool,
    told_at: Instant,
}

/// What belongs to the episode, and is new for the next one.
struct File {
    episode: EpisodeNumber,
    /// Until the first link is there. From then on `position` counts.
    start: Option<StartAt>,
    /// Where it was asked to start, until a player says how long it is.
    unproven_start: Option<f64>,
    /// The episode is downloaded, and plays from there: there are no links.
    local: Option<LocalFile>,
    links: Vec<StreamLink>,
    links_since: Instant,
    /// Fresh ones, for another quality of a file that plays on meanwhile.
    new_links: Option<Work<Result<Resolved, CommandError>>>,
    /// The chosen one of `links`.
    link: Option<StreamLink>,
    quality_fallback: bool,
    position: f64,
    duration: Option<f64>,
    buffered_until: Option<f64>,
    paused: bool,
    buffering: bool,
    /// Since the first picture. Nothing is recorded before it.
    sitting: Option<Clock>,
    /// It counts as watched.
    watched: bool,
    /// The store knows.
    watched_stored: bool,
    /// The user had the mark cleared after it counted.
    forgotten: bool,
    /// The seconds of the episode that have played since the stream last failed.
    played_since_failure: Option<f64>,
    save_at: Instant,
    skips: Skips,
}

/// The show's picture, for the system's media panel.
enum Poster {
    NotAsked,
    Asking(Work<Option<PathBuf>>),
    Known(Option<PathBuf>),
}

/// What can be skipped in the file, and what was done about it.
#[derive(Default)]
struct Skips {
    /// As they were answered, whatever cut they are of.
    known: Vec<StoredSegment>,
    asking: Option<Work<Vec<StoredSegment>>>,
    asked: Asked,
    /// Those that fit the file.
    fitting: Vec<SkipSegment>,
    /// Those that the player marks.
    marked: Vec<SkipSegment>,
    offer: Option<SkipSegment>,
    /// Not skipped by themselves any more: that was done once, or the user went there.
    spent: Vec<SegmentKind>,
    /// What is being skipped, until the jump has ended.
    skipping: Option<SkipSegment>,
    /// A jump is under way, so what the position says is not playing.
    jumping: bool,
    /// Where the user's last jump ended. The times may come after it.
    went: Option<f64>,
}

#[derive(Default, Clone, Copy)]
enum Asked {
    #[default]
    Not,
    WithoutLength,
    WithLength,
}

impl Skips {
    /// The player has been given another file, or this one once more.
    fn reload(&mut self) {
        self.marked.clear();
        self.skipping = None;
        self.jumping = false;
    }

    fn spend(&mut self, kind: SegmentKind) {
        if !self.spent.contains(&kind) {
            self.spent.push(kind);
        }
    }

    /// A jump has ended at `position`.
    fn landed(&mut self, position: f64) {
        self.jumping = false;
        let skipped = self.skipping.take();
        if skipped.is_some_and(|skipped| (position - skipped.end).abs() < NEAR) {
            return;
        }
        self.went = Some(position);
    }

    /// Where the user went, nothing is skipped by itself: what they chose to see stays on screen.
    fn spend_where_the_user_went(&mut self) {
        let Some(went) = self.went else { return };
        let there = self.fitting.iter();
        let there: Vec<_> = there
            .filter(|segment| (segment.start..segment.end).contains(&went))
            .map(|segment| segment.kind)
            .collect();
        for kind in there {
            self.spend(kind);
        }
    }
}

/// The time an episode really runs.
struct Clock {
    started_at: i64,
    ran: Duration,
    running_since: Option<Instant>,
}

impl File {
    fn new(episode: EpisodeNumber, start: StartAt) -> Self {
        let now = Instant::now();
        Self {
            episode,
            start: Some(start),
            unproven_start: None,
            local: None,
            links: Vec::new(),
            links_since: now,
            new_links: None,
            link: None,
            quality_fallback: false,
            position: 0.0,
            duration: None,
            buffered_until: None,
            paused: false,
            buffering: false,
            sitting: None,
            watched: false,
            watched_stored: false,
            forgotten: false,
            played_since_failure: None,
            save_at: now + SAVE_EVERY,
            skips: Skips::default(),
        }
    }

    fn move_to(&mut self, position: f64) {
        let moved = position - self.position;
        self.position = position;
        if let Some(played) = &mut self.played_since_failure
            && (0.0..JUMP).contains(&moved)
        {
            *played += moved;
        }
    }

    /// Whether the wanted quality leads to another link than the one in use.
    fn choose(&mut self, quality: QualityPref) -> bool {
        let Some(choice) = link_choice::choose(&self.links, quality) else {
            return false;
        };
        let link = Some(choice.link.clone());
        self.quality_fallback = choice.quality_fallback;
        let is_new = self.link != link;
        self.link = link;
        is_new
    }
}

impl Session {
    fn new(id: u64, request: PlaybackRequest, settings: &Settings) -> Self {
        Self {
            id,
            show: request.show,
            anilist_id: match request.show {
                WantedShow::Anilist(id) => Some(id),
                WantedShow::Local(_) => None,
            },
            title: request.title,
            mode: request.mode,
            quality: request.quality,
            backend: request.backend.unwrap_or(settings.default_backend),
            port: None,
            events: None,
            events_are_old: false,
            control_lost: false,
            launched: false,
            volume: settings.volume,
            muted: false,
            speed: settings.speed,
            began_with: (settings.volume, settings.speed),
            subtitles_visible: settings.subtitles,
            subtitle_scale: settings.subtitle_scale,
            range: Some(request.queue)
                .filter(|queue| queue.contains(&request.episode))
                .unwrap_or_default(),
            list: None,
            is_listed: false,
            listing: None,
            poster: Poster::NotAsked,
            // Replaced at once by the first resolve.
            phase: Phase::Ended(None),
            file: File::new(request.episode, request.start),
            told_not_saved: false,
            library_changed: false,
            told_at: Instant::now(),
        }
    }

    fn state(&self) -> PlayerState {
        match self.phase {
            Phase::Resolving(_) => PlayerState::Resolving,
            Phase::Loading(_) => PlayerState::Loading,
            Phase::Playing if self.file.paused => PlayerState::Paused,
            Phase::Playing if self.file.buffering => PlayerState::Buffering,
            Phase::Playing => PlayerState::Playing,
            Phase::Ended(_) | Phase::Asking(_) => PlayerState::Ended,
        }
    }

    fn is_playing(&self) -> bool {
        matches!(self.phase, Phase::Playing)
    }

    fn neighbour(
        &self,
        which: for<'a> fn(&'a [EpisodeNumber], &EpisodeNumber) -> Option<&'a EpisodeNumber>,
    ) -> Option<EpisodeNumber> {
        which(self.list.as_deref()?, &self.file.episode).cloned()
    }

    fn capabilities(&self) -> Capabilities {
        match &self.port {
            Some(port) if !self.control_lost && !self.launched => port.capabilities(),
            _ => Capabilities::default(),
        }
    }

    fn snapshot(&self) -> PlayerSnapshot {
        let file = &self.file;
        let link = file.link.as_ref();
        let local = file.local.as_ref();
        let qualities = link_choice::qualities(&file.links);
        let offer = match &self.phase {
            Phase::Ended(offer) => offer.as_ref(),
            _ => None,
        };
        PlayerSnapshot {
            session_id: self.id,
            backend: self.backend,
            capabilities: self.capabilities(),
            state: self.state(),
            anilist_id: self.anilist_id,
            title: self.title.clone(),
            episode: file.episode.clone(),
            mode: self.mode,
            is_local_file: local.is_some(),
            position: file.position,
            duration: file.duration,
            buffered_until: file.buffered_until.filter(|_| local.is_none()),
            paused: file.paused,
            volume: self.volume,
            muted: self.muted,
            speed: self.speed,
            subtitles_available: local.map_or_else(
                || link.is_some_and(|link| link.subtitle_url.is_some()),
                |file| file.has_subtitles,
            ),
            subtitles_visible: self.subtitles_visible,
            quality: local
                .map(|file| &file.quality)
                .or(link.map(|link| &link.quality))
                .cloned()
                .unwrap_or_default(),
            qualities: qualities.into_iter().map(String::from).collect(),
            quality_fallback: file.quality_fallback,
            quality_wanted: self.quality,
            start: file.start.unwrap_or(StartAt::Seconds(file.position)),
            next_offer: offer.map(|offer| NextOffer {
                episode: offer.next.clone(),
                seconds: seconds_left(offer.due),
            }),
            offer_due: offer.map(|offer| offer.due),
            asks_if_watched: matches!(self.phase, Phase::Asking(_)),
            segments: file.skips.fitting.clone(),
            skip_offer: file.skips.offer.filter(|_| self.is_playing()),
            has_next: self.neighbour(rules::next).is_some(),
            has_previous: self.neighbour(rules::previous).is_some(),
            range: self
                .range
                .first()
                .zip(self.range.last())
                .map(|(first, last)| EpisodeRange {
                    first: first.clone(),
                    last: last.clone(),
                }),
            error: self.control_lost.then(|| PlayerError::IpcLost.into()),
        }
    }

    /// Counts the time that passed in the state before this.
    fn run_clock(&mut self) {
        let runs = self.state() == PlayerState::Playing;
        let Some(clock) = &mut self.file.sitting else {
            return;
        };
        let now = Instant::now();
        if let Some(since) = clock.running_since.take() {
            clock.ran += now - since;
        }
        clock.running_since = runs.then_some(now);
    }

    /// None while there is nothing to play.
    fn media(&self) -> Option<Media> {
        // As ani-cli titles its player.
        let title = format!("{} Episode {}", self.title, self.file.episode.0);
        let media = match (&self.file.local, &self.file.link) {
            (Some(file), _) => Media::of_file(title, file),
            (None, Some(link)) => Media::of(title, link),
            (None, None) => return None,
        };
        Some(Media {
            show: self.title.clone(),
            episode: self.file.episode.0.clone(),
            start: self.file.position,
            paused: self.file.paused,
            volume: self.volume,
            muted: self.muted,
            speed: self.speed,
            subtitles_visible: self.subtitles_visible,
            subtitle_scale: self.subtitle_scale,
            ..media
        })
    }
}

/// What the task waits for.
enum Input {
    Closing,
    Message(Option<Message>),
    Resolved(Result<Source, CommandError>),
    Started(Result<Started, CommandError>),
    Listed(Option<Vec<EpisodeNumber>>),
    NewLinks(Result<Resolved, CommandError>),
    Segments(Vec<StoredSegment>),
    Poster(Option<PathBuf>),
    Event(PortEvent),
    SaveDue,
    NextDue,
    Unanswered,
}

impl Phase {
    async fn step(&mut self) -> Input {
        match self {
            Self::Resolving(work) => Input::Resolved(result_of(work).await),
            Self::Loading(Some(work)) => {
                let result = result_of(work).await;
                // It must not be awaited a second time.
                *self = Self::Loading(None);
                Input::Started(result)
            }
            Self::Ended(Some(offer)) => {
                sleep_until(offer.due).await;
                Input::NextDue
            }
            Self::Asking(due) => {
                sleep_until(*due).await;
                Input::Unanswered
            }
            Self::Loading(None) | Self::Playing | Self::Ended(None) => std::future::pending().await,
        }
    }
}

struct Stage {
    parts: PlayerParts,
    inbox: mpsc::UnboundedReceiver<Message>,
    closing: CancellationToken,
    /// The player left a command without an answer, and those behind it still wait in the inbox.
    player_hangs: bool,
    snapshots: watch::Sender<Option<PlayerSnapshot>>,
    events: mpsc::UnboundedSender<PlayerEvent>,
    session: Option<Session>,
}

impl Stage {
    async fn run(mut self) {
        loop {
            match self.next_input().await {
                Input::Message(None) => {
                    self.finish(None).await;
                    return;
                }
                Input::Closing => {
                    self.finish(None).await;
                    for port in &self.parts.ports {
                        if timeout(PORT_ANSWERS, port.quit()).await.is_err() {
                            tracing::warn!("the player did not quit in time");
                        }
                    }
                    return;
                }
                Input::Message(Some(Message::Play(id, request))) => self.play(id, request).await,
                Input::Message(Some(Message::Command(command))) => self.command(command).await,
                Input::Message(Some(Message::Key(key))) => self.on_key(key).await,
                Input::Message(Some(Message::MarksCleared(show))) => self.on_marks_cleared(show),
                Input::Message(Some(Message::Moved {
                    from,
                    to,
                    title,
                    done,
                })) => {
                    self.on_moved(from, to, title).await;
                    // Whoever asked may have given up.
                    let _ = done.send(());
                }
                Input::Resolved(Ok(source)) => self.on_resolved(source).await,
                Input::Started(Ok(started)) => self.on_started(started),
                Input::Resolved(Err(error)) | Input::Started(Err(error)) => {
                    if error.code == PlayerError::FileMissing.code()
                        && let Some(session) = &mut self.session
                    {
                        // The file is marked now.
                        session.library_changed = true;
                    }
                    self.finish(Some(error)).await;
                }
                Input::Listed(list) => self.on_listed(list).await,
                Input::NewLinks(result) => self.on_new_links(result).await,
                Input::Segments(answer) => self.on_segments(answer).await,
                Input::Poster(file) => self.on_poster(file),
                Input::Event(event) => self.on_event(event).await,
                Input::SaveDue => {
                    self.save().await;
                }
                Input::NextDue => self.play_offer(StartedBy::Moonreel).await,
                Input::Unanswered => self.finish(None).await,
            }
        }
    }

    async fn next_input(&mut self) -> Input {
        if self.inbox.is_empty() {
            self.player_hangs = false;
        }
        let Some(session) = &mut self.session else {
            return tokio::select! {
                biased;
                () = self.closing.cancelled() => Input::Closing,
                message = self.inbox.recv() => Input::Message(message),
            };
        };
        let saves = session.state() == PlayerState::Playing;
        let save_at = session.file.save_at;
        let Session {
            phase,
            events,
            listing,
            poster,
            file,
            ..
        } = session;
        let new_links = &mut file.new_links;
        let segments = &mut file.skips.asking;
        tokio::select! {
            biased;
            () = self.closing.cancelled() => Input::Closing,
            // The user comes first.
            message = self.inbox.recv() => Input::Message(message),
            input = phase.step() => input,
            list = async { listing.as_mut()?.await.ok()? }, if listing.is_some() => {
                Input::Listed(list)
            }
            Some(result) = async { Some(result_of(new_links.as_mut()?).await) },
                if new_links.is_some() => Input::NewLinks(result),
            event = async { events.as_mut()?.recv().await }, if events.is_some() => {
                Input::Event(event.unwrap_or(PortEvent::Closed))
            }
            () = sleep_until(save_at), if saves => Input::SaveDue,
            // Behind the player: what they bring can wait, and so it never holds up playing.
            // A task that failed answers too, with nothing: it must not be asked a second time.
            Some(answer) = async { Some(segments.as_mut()?.await.unwrap_or_default()) },
                if segments.is_some() => Input::Segments(answer),
            Some(file) = async {
                match poster {
                    Poster::Asking(work) => Some(work.await.unwrap_or_default()),
                    Poster::NotAsked | Poster::Known(_) => None,
                }
            } => Input::Poster(file),
        }
    }

    // Telling

    /// After every change of the session.
    fn publish(&mut self) {
        let Some(session) = &mut self.session else {
            return;
        };
        session.run_clock();
        session.told_at = Instant::now();
        let snapshot = Some(session.snapshot());
        let library_changed = std::mem::take(&mut session.library_changed);
        if let Some(id) = session.anilist_id.filter(|_| library_changed) {
            self.tell(PlayerEvent::LibraryChanged(id));
        }
        self.set_snapshot(snapshot);
    }

    fn set_snapshot(&self, snapshot: Option<PlayerSnapshot>) {
        let cover = match self.session.as_ref().map(|session| &session.poster) {
            Some(Poster::Known(file)) => file.as_deref(),
            _ => None,
        };
        let shown = snapshot.as_ref();
        let media = &self.parts.media;
        media.show(shown.and_then(|snapshot| now_playing(snapshot, cover)));
        self.snapshots.send_if_modified(|current| {
            let changed = *current != snapshot;
            *current = snapshot;
            changed
        });
    }

    fn tell(&self, event: PlayerEvent) {
        // Nobody listens any more when the app ends.
        drop(self.events.send(event));
    }

    fn warn(&self, code: &str, error: Option<CommandError>) {
        self.tell(PlayerEvent::Toast(Toast {
            code: code.into(),
            params: error.map(|error| error.params).unwrap_or_default(),
            level: ToastLevel::Warning,
        }));
    }

    // Steps

    async fn play(&mut self, id: u64, request: PlaybackRequest) {
        self.finish(None).await;
        let settings = self.parts.store.settings();
        tracing::info!(session = id, "a playback session starts");
        tracing::debug!(
            show = %request
                .show
                .anilist_id()
                .map_or_else(|| format!("{:?}", request.show), mark_show),
            episode = %request.episode.0,
            "to play"
        );
        self.session = Some(Session::new(id, request, &settings));
        self.resolve(StartedBy::User);
    }

    async fn on_moved(&mut self, from: WantedShow, to: AnilistId, title: Option<String>) {
        if let Some(session) = &mut self.session
            && session.show == from
        {
            session.show = WantedShow::Anilist(to);
            session.anilist_id = Some(to);
            if let Some(title) = title {
                session.title = title;
            }
            // What was asked about the show it was taken for is of no use.
            session.poster = Poster::NotAsked;
            let skips = &mut session.file.skips;
            (skips.known, skips.asking, skips.asked) = (Vec::new(), None, Asked::Not);
            self.ask_about_show();
            self.follow_segments().await;
            self.publish();
        }
    }

    fn on_marks_cleared(&mut self, show: Option<AnilistId>) {
        if let Some(session) = &mut self.session
            && (show.is_none() || session.anilist_id == show)
        {
            // The next save stores it again, if the episode on screen still counts as watched.
            session.file.forgotten |= session.file.watched;
            session.file.watched_stored = false;
        }
    }

    /// Nothing plays until the file or the links of the episode are there.
    fn resolve(&mut self, by: StartedBy) {
        let Some(session) = &mut self.session else {
            return;
        };
        session.file.new_links = None;
        session.phase = Phase::Resolving(source_of(&self.parts, session, by));
        self.ask_about_show();
        self.publish();
    }

    /// Asks what is not known yet about the show and the episode. Nothing waits for it.
    fn ask_about_show(&mut self) {
        let Some(session) = &mut self.session else {
            return;
        };
        let Some(id) = session.anilist_id else { return };
        if matches!(session.poster, Poster::NotAsked) {
            let extras = self.parts.extras.clone();
            session.poster = Poster::Asking(work(async move { extras.poster(id).await }));
        }
        let duration = session.file.duration;
        let skips = &mut session.file.skips;
        if skips.asking.is_some() {
            return;
        }
        // Once without the file's length, and once with it, which may fit a cut better.
        skips.asked = match (skips.asked, duration) {
            (Asked::Not, None) => Asked::WithoutLength,
            (Asked::Not | Asked::WithoutLength, Some(_)) => Asked::WithLength,
            _ => return,
        };
        let extras = self.parts.extras.clone();
        let episode = session.file.episode.clone();
        skips.asking = Some(work(async move {
            extras.skip_times(id, &episode, duration).await
        }));
    }

    async fn on_segments(&mut self, answer: Vec<StoredSegment>) {
        let Some(session) = &mut self.session else {
            return;
        };
        let skips = &mut session.file.skips;
        skips.asking = None;
        // An empty second answer says nothing against the first.
        if !answer.is_empty() {
            skips.known = answer;
        }
        self.ask_about_show();
        self.follow_segments().await;
        self.check_watched().await;
        self.publish();
    }

    fn on_poster(&mut self, file: Option<PathBuf>) {
        if let Some(session) = &mut self.session {
            session.poster = Poster::Known(file);
            self.publish();
        }
    }

    fn take_links(&mut self, resolved: Resolved) {
        let Some(session) = &mut self.session else {
            return;
        };
        // The page may have asked under an ID of its own choice, which then stays.
        if session.anilist_id.is_none()
            && let Some(id) = resolved.anilist_id
        {
            session.anilist_id = Some(id);
            session.show = WantedShow::Anilist(id);
        }
        let is_unknown = session.anilist_id.is_none();
        let tell_not_saved = is_unknown && !std::mem::replace(&mut session.told_not_saved, true);

        let file = &mut session.file;
        file.local = None;
        file.links = resolved.links;
        file.links_since = Instant::now();
        file.choose(session.quality);
        if tell_not_saved {
            self.warn("player.progress_not_saved", None);
        }
    }

    fn take_file(&mut self, file: LocalFile, list: Vec<EpisodeNumber>) {
        let Some(session) = &mut self.session else {
            return;
        };
        session.library_changed |= file.is_back;
        if !session.is_listed {
            session.list = Some(list);
        }
        session.file.local = Some(file);
        // An address that failed before the episode was downloaded.
        (session.file.links, session.file.link) = (Vec::new(), None);
        session.file.quality_fallback = false;
    }

    async fn on_resolved(&mut self, source: Source) {
        match source {
            Source::Stream(resolved) => self.take_links(resolved),
            Source::File { file, list } => self.take_file(file, list),
        }
        // The ID of a show may only be known now.
        self.ask_about_show();
        let store = &self.parts.store;
        let Some(session) = &mut self.session else {
            return;
        };
        let file = &mut session.file;
        let is_first = file.start.is_some();
        match file.start.take() {
            Some(StartAt::Resume) => {
                if let Some(id) = session.anilist_id
                    && let Some(saved) = store.progress(id, &file.episode).await
                {
                    let threshold = store.settings().watched_threshold;
                    file.position = rules::resume_at(saved.seconds, saved.duration, threshold)
                        .unwrap_or_default();
                }
            }
            Some(StartAt::Seconds(seconds)) => file.position = seconds.max(0.0),
            Some(StartAt::Beginning) | None => {}
        }
        if is_first {
            let length = file.local.as_ref().and_then(|local| local.length);
            file.position = rules::start_within(file.position, length);
            file.unproven_start = Some(file.position);
        }
        self.load().await;
    }

    /// For another quality. Without them the file plays on as it is.
    async fn on_new_links(&mut self, result: Result<Resolved, CommandError>) {
        if let Some(session) = &mut self.session {
            session.file.new_links = None;
        }
        match result {
            Ok(resolved) => {
                self.take_links(resolved);
                self.load().await;
            }
            Err(error) => self.warn(&error.code.clone(), Some(error)),
        }
    }

    /// Hands the file or the chosen link to a player, at the position of the session.
    async fn load(&mut self) {
        self.drop_offer().await;
        let Some(session) = &mut self.session else {
            return;
        };
        let Some(media) = session.media() else {
            // The engine promises at least one.
            return self.finish(Some(EngineError::NoValidSources.into())).await;
        };
        let last = std::mem::replace(&mut session.phase, Phase::Loading(None));
        self.abandon(last).await;
        let Some(session) = &mut self.session else {
            return;
        };
        // What still comes from the last file is of no interest.
        session.events = None;
        session.events_are_old = false;
        session.launched = false;
        session.file.buffering = false;
        session.file.buffered_until = None;
        session.file.skips.reload();
        let ports: Vec<_> = rules::backends_to_try(session.backend)
            .map(|backend| {
                let mut ports = self.parts.ports.iter();
                (backend, ports.find(|port| port.backend() == backend))
            })
            // Of those that are not in this build, only the wanted one is worth a word.
            .filter(|(backend, port)| port.is_some() || *backend == session.backend)
            .map(|(backend, port)| (backend, port.cloned()))
            .collect();
        let wants_flatpak = self.parts.store.settings().mpv_flatpak;
        let start = start_first(ports, media, wants_flatpak);
        session.phase = Phase::Loading(Some(work(start)));
        self.publish();
    }

    /// A player that was about to start may be there by now, with the wrong file. True when that
    /// was so.
    async fn abandon(&self, phase: Phase) -> bool {
        let Phase::Loading(Some(work)) = phase else {
            return false;
        };
        end(work).await;
        // Any of them may have been the one.
        stop(&self.parts.ports).await;
        true
    }

    fn on_started(&mut self, started: Started) {
        let Some(session) = &mut self.session else {
            return;
        };
        let used = started.port.backend();
        tracing::info!(
            session = session.id,
            backend = backend_name(used),
            "the player has the file"
        );
        session.backend = used;
        session.port = Some(started.port);
        session.events = Some(started.events);
        session.control_lost = false;
        session.phase = Phase::Loading(None);
        if let Some(backend) = started.failed {
            let error = PlayerError::BackendStartFailed {
                backend,
                detail: String::new(),
            };
            let error = CommandError::from(error).with_param("used", backend_name(used));
            self.warn(&error.code.clone(), Some(error));
        }
        self.publish();
    }

    async fn on_listed(&mut self, list: Option<Vec<EpisodeNumber>>) {
        let Some(session) = &mut self.session else {
            return;
        };
        session.listing = None;
        // Without an answer, what is known of a downloaded episode stays.
        if list.is_some() {
            session.list = list;
            session.is_listed = true;
        }
        let awaited = matches!(session.phase, Phase::Ended(None));
        self.publish();
        if awaited {
            self.offer_next().await;
        }
    }

    // What the player tells

    async fn on_event(&mut self, event: PortEvent) {
        let Some(session) = &mut self.session else {
            return;
        };
        let is_of_the_player = matches!(
            event,
            PortEvent::Closed
                | PortEvent::ControlLost
                | PortEvent::Volume(_)
                | PortEvent::Muted(_)
                | PortEvent::Speed(_)
                | PortEvent::SubtitlesVisible(_)
        );
        if session.events_are_old && !is_of_the_player {
            return;
        }
        let is_playing = session.is_playing();
        let is_loaded = is_playing || matches!(session.phase, Phase::Loading(None));
        let file = &mut session.file;
        match event {
            PortEvent::Loaded if is_loaded => return self.on_loaded().await,
            PortEvent::EndOfFile if is_playing => {
                return if rules::is_the_end(file.position, file.duration) {
                    self.on_end_of_file().await
                } else {
                    self.on_failure("over before its end".into()).await
                };
            }
            PortEvent::EndOfFile if is_loaded => {
                return self.on_failure("over before it began".into()).await;
            }
            PortEvent::Failed(detail) if is_loaded => return self.on_failure(detail).await,
            PortEvent::NextPressed => return self.command(PlayerCommand::Next).await,
            PortEvent::SkipPressed => return self.command(PlayerCommand::SkipSegment).await,
            PortEvent::CancelNextPressed => {
                return self.command(PlayerCommand::CancelAutoNext).await;
            }
            PortEvent::Closed if session.launched && is_playing => {
                return self.on_launched_over().await;
            }
            PortEvent::Closed => return self.finish(None).await,
            PortEvent::LaunchOnly => {
                session.launched = true;
                // It cannot pause, whatever the player before it did.
                file.paused = false;
                // A range needs a player that says when a file has ended: this episode plays,
                // and the range ends with it.
                let goes_on = rules::next(&session.range, &file.episode).is_some();
                session.range.clear();
                if goes_on {
                    let backend = backend_name(session.backend).into();
                    self.tell(PlayerEvent::Toast(Toast {
                        code: "player.range_ended".into(),
                        params: [("backend".into(), ErrorParam::Text(backend))].into(),
                        level: ToastLevel::Warning,
                    }));
                }
            }

            PortEvent::Position(at) if is_playing => {
                file.move_to(at);
                let offers_change = self.follow_segments().await;
                self.check_watched().await;
                return if offers_change {
                    self.publish()
                } else {
                    self.publish_moving()
                };
            }
            PortEvent::BufferedUntil(at) => {
                file.buffered_until = Some(at);
                return self.publish_moving();
            }
            PortEvent::Seeking if is_playing => {
                file.skips.jumping = true;
                return;
            }
            PortEvent::Seeked(at) if is_playing => {
                file.position = at;
                file.skips.landed(at);
                self.follow_segments().await;
                self.check_watched().await;
                self.save_visibly().await;
            }
            PortEvent::Paused(paused) => {
                let stops = paused && !file.paused;
                file.paused = paused;
                if stops && is_playing {
                    self.save_visibly().await;
                }
                self.follow_segments().await;
            }
            PortEvent::Duration(duration) => {
                file.duration = Some(duration);
                // Players show the end then, or nothing, and report that the episode is over. Asked
                // once: a stream that is replaced goes on where the user has been.
                if let Some(start) = file.unproven_start.take()
                    && rules::start_within(start, file.duration) < start
                {
                    file.position = 0.0;
                    return self.load().await;
                }
                self.ask_about_show();
                self.follow_segments().await;
            }
            PortEvent::Buffering(buffering) => file.buffering = buffering,
            PortEvent::Volume(volume) => session.volume = volume,
            PortEvent::Muted(muted) => session.muted = muted,
            PortEvent::Speed(speed) => session.speed = speed,
            PortEvent::SubtitlesVisible(visible) => session.subtitles_visible = visible,
            PortEvent::ControlLost => {
                tracing::warn!(
                    session = session.id,
                    "the player cannot be reached any more"
                );
                session.control_lost = true;
                self.follow_segments().await;
            }
            // Of a file that is over.
            PortEvent::Loaded
            | PortEvent::Position(_)
            | PortEvent::Seeking
            | PortEvent::Seeked(_)
            | PortEvent::EndOfFile
            | PortEvent::Failed(_) => return,
        }
        self.publish();
    }

    /// For what changes all the time.
    fn publish_moving(&mut self) {
        let due =
            |session: &Session| session.told_at.elapsed() >= TELL_EVERY || session.library_changed;
        if self.session.as_ref().is_some_and(due) {
            self.publish();
        }
    }

    /// The position, the times or the playing have changed: what is on offer and marked
    /// follows, and what the settings skip by themselves is skipped. True when the offer has
    /// changed, which the page hears at once.
    async fn follow_segments(&mut self) -> bool {
        let settings = self.parts.store.settings();
        let Some(session) = &mut self.session else {
            return false;
        };
        let plays = session.is_playing();
        let is_controlled = session.capabilities().control;
        let file = &mut session.file;
        let skips = &mut file.skips;
        let known: &[StoredSegment] = if settings.skip_times {
            &skips.known
        } else {
            &[]
        };
        skips.fitting = segments::usable(known, file.duration);
        skips.spend_where_the_user_went();
        let mark = (plays && skips.marked != skips.fitting).then(|| skips.fitting.clone());
        if let Some(segments) = &mark {
            skips.marked.clone_from(segments);
        }
        if let Some(segments) = mark {
            self.ask_port(PortCommand::Chapters(segments)).await;
        }

        let Some(session) = &mut self.session else {
            return false;
        };
        let file = &mut session.file;
        // Where a jump passes is not where playing has got.
        if file.skips.jumping {
            return false;
        }
        let here = segments::offered(&file.skips.fitting, file.position)
            .filter(|_| plays && is_controlled)
            .filter(|segment| file.skips.skipping != Some(*segment));
        // Looked for among all that hold the position: the one that is offered may be one that is
        // not to be skipped. A jump under way is not cut short by one to an earlier place.
        let skips = &file.skips;
        let by_itself = segments::holding(&skips.fitting, file.position)
            .filter(|_| plays && is_controlled && !file.paused)
            .filter(|segment| skips.skipping.is_none_or(|to| segment.end > to.end))
            .find(|segment| {
                !skips.spent.contains(&segment.kind)
                    && segments::is_skipped_by_itself(segment.kind, &settings)
            });
        if let Some(segment) = by_itself {
            self.skip(segment).await;
            return true;
        }
        let kind = |segment: Option<SkipSegment>| segment.map(|segment| segment.kind);
        let before = std::mem::replace(&mut file.skips.offer, here);
        if kind(before) == kind(here) {
            return false;
        }
        self.ask_port(PortCommand::SkipOffer(kind(here))).await;
        if let Some(segment) = here {
            self.tell(PlayerEvent::SkipOffer(segment));
        }
        true
    }

    /// Takes the offer back, and with it what the player says of it. Before the file that it
    /// was made in is left: nothing after that knows of it.
    async fn drop_offer(&mut self) {
        let session = self.session.as_mut();
        if session.is_some_and(|session| session.file.skips.offer.take().is_some()) {
            self.ask_port(PortCommand::SkipOffer(None)).await;
        }
    }

    /// To the end of `segment`, or of the episode where that is all that is left.
    async fn skip(&mut self, segment: SkipSegment) {
        let Some(session) = &mut self.session else {
            return;
        };
        let duration = session.file.duration;
        session.file.skips.spend(segment.kind);
        self.drop_offer().await;
        if segments::ends_the_file(segment, duration) {
            // The player drops the file, and the rule for its end does the rest.
            self.ask_port(PortCommand::Unload).await;
            return self.on_end_of_file().await;
        }
        if let Some(session) = &mut self.session {
            session.file.skips.skipping = Some(segment);
        }
        if !self.ask_port(PortCommand::SeekTo(segment.end)).await
            && let Some(session) = &mut self.session
        {
            session.file.skips.skipping = None;
        }
    }

    async fn on_loaded(&mut self) {
        let Some(session) = &mut self.session else {
            return;
        };
        session.phase = Phase::Playing;
        let file = &mut session.file;
        file.save_at = Instant::now() + SAVE_EVERY;
        file.sitting.get_or_insert_with(|| Clock {
            started_at: unix_now(),
            ran: Duration::ZERO,
            running_since: None,
        });
        // Only now, so that it does not hold up the picture: the engine asks the source for one
        // thing after the other.
        // Nothing goes on from a player that cannot be controlled.
        if !session.is_listed && session.listing.is_none() && !session.launched {
            let engine = self.parts.engine.clone();
            let (show, mode) = (session.show, session.mode);
            session.listing = Some(work(async move {
                let address = engine.source_ref(show, mode).await.ok()?;
                engine
                    .episodes(show.anilist_id(), &address, mode)
                    .await
                    .ok()
            }));
        }
        self.follow_segments().await;
        self.publish();
    }

    async fn on_end_of_file(&mut self) {
        self.drop_offer().await;
        let Some(session) = &mut self.session else {
            return;
        };
        let file = &mut session.file;
        file.new_links = None;
        // The last position told is a little older.
        let end = file.duration.unwrap_or_default().max(file.position);
        (file.position, file.duration) = (end, Some(end));
        self.mark_watched().await;
        self.end_sitting().await;
        if let Some(session) = &mut self.session {
            session.phase = Phase::Ended(None);
        }
        self.publish();
        self.offer_next().await;
    }

    /// The stream could not be loaded or broke off: its links may have expired.
    async fn on_failure(&mut self, detail: String) {
        self.save_visibly().await;
        self.drop_offer().await;
        let Some(session) = &mut self.session else {
            return;
        };
        let file = &mut session.file;
        if file.local.is_some() {
            // It would be the same file again.
            return self
                .finish(Some(PlayerError::FileFailed { detail }.into()))
                .await;
        }
        // Neither the time nor a load says that the stream is well again: one can load, show
        // nothing and take minutes to fail, every time.
        let again = file
            .played_since_failure
            .is_none_or(|played| played >= FAILURES_APART);
        if again {
            tracing::warn!(
                session = session.id,
                "the stream has failed, resolving again"
            );
            file.played_since_failure = Some(0.0);
            return self.resolve(StartedBy::Moonreel);
        }
        let error = if file.sitting.is_some() {
            PlayerError::StreamFailed { detail }
        } else {
            PlayerError::LoadFailed { detail }
        };
        self.finish(Some(error.into())).await;
    }

    // What comes next

    /// The episode is over: counts down to the next one, or ends the session. In a range the
    /// next one is that of the range, also with auto-next off, and after its last nothing.
    async fn offer_next(&mut self) {
        let settings = self.parts.store.settings();
        let Some(session) = &mut self.session else {
            return;
        };
        let next = if session.range.is_empty() {
            // A downloaded episode waits for no answer that needs a connection.
            let waits = session.file.local.is_none() && session.listing.is_some();
            if settings.auto_next && waits {
                return;
            }
            session
                .neighbour(rules::next)
                .filter(|_| settings.auto_next)
        } else {
            rules::next(&session.range, &session.file.episode).cloned()
        };
        let Some(next) = next else {
            return self.finish(None).await;
        };
        let seconds = settings.auto_next_seconds;
        if seconds == 0 {
            let by = StartedBy::Moonreel;
            return self.change_episode(next, StartAt::Beginning, by).await;
        }
        session.phase = Phase::Ended(Some(Offer {
            next: next.clone(),
            due: Instant::now() + Duration::from_secs(seconds.into()),
        }));
        let offer = NextOffer {
            episode: next,
            seconds,
        };
        self.ask_port(PortCommand::Countdown(Some(offer.clone())))
            .await;
        self.tell(PlayerEvent::NextOffer(offer));
        self.publish();
    }

    async fn play_offer(&mut self, by: StartedBy) {
        if let Some(session) = &self.session
            && let Phase::Ended(Some(offer)) = &session.phase
        {
            let next = offer.next.clone();
            self.change_episode(next, StartAt::Beginning, by).await;
        }
    }

    /// Goes on to an episode the user has picked. The page cannot be asked for a start here, and
    /// one from the beginning would overwrite the position that is kept.
    async fn go_to(&mut self, episode: EpisodeNumber) {
        let start = match self.parts.store.settings().resume {
            ResumePolicy::Never => StartAt::Beginning,
            ResumePolicy::Ask | ResumePolicy::Always => StartAt::Resume,
        };
        self.change_episode(episode, start, StartedBy::User).await;
    }

    /// Goes on to another episode in the same session.
    async fn change_episode(&mut self, episode: EpisodeNumber, start: StartAt, by: StartedBy) {
        self.end_sitting().await;
        self.drop_offer().await;
        let Some(session) = &mut self.session else {
            return;
        };
        tracing::debug!(session = session.id, episode = %episode.0, "another episode");
        let counts_down = matches!(session.phase, Phase::Ended(Some(_)));
        let last = std::mem::replace(&mut session.phase, Phase::Ended(None));
        // Picked by hand outside of it, the range is over.
        if !session.range.contains(&episode) {
            session.range.clear();
        }
        session.file = File::new(episode, start);
        session.events_are_old = true;
        if counts_down {
            self.ask_port(PortCommand::Countdown(None)).await;
        }
        if !self.abandon(last).await {
            self.ask_port(PortCommand::Unload).await;
        }
        self.resolve(by);
    }

    // Commands

    async fn on_key(&mut self, key: MediaKey) {
        let step = f64::from(self.parts.store.settings().seek_small);
        self.command(match key {
            MediaKey::Play => PlayerCommand::Resume,
            MediaKey::Pause => PlayerCommand::Pause,
            MediaKey::Toggle => PlayerCommand::TogglePause,
            MediaKey::Next => PlayerCommand::Next,
            MediaKey::Previous => PlayerCommand::Previous,
            MediaKey::Stop => PlayerCommand::Stop,
            MediaKey::SeekForward => PlayerCommand::SeekBy(step),
            MediaKey::SeekBack => PlayerCommand::SeekBy(-step),
            MediaKey::SeekBy(by) => PlayerCommand::SeekBy(by),
            MediaKey::SeekTo(to) => PlayerCommand::SeekTo(to),
            MediaKey::Volume(volume) => PlayerCommand::SetVolume(volume),
        })
        .await;
    }

    async fn command(&mut self, command: PlayerCommand) {
        let Some(session) = &mut self.session else {
            if command == PlayerCommand::Stop {
                self.dismiss_error();
            }
            return;
        };
        let is_playing = session.is_playing();
        let is_offering = matches!(session.phase, Phase::Ended(Some(_)));
        // A player that cannot be controlled can only be ended.
        if session.launched {
            return self.command_launched(command).await;
        }
        let file = &session.file;
        let to_port = match command {
            PlayerCommand::Stop => return self.finish(None).await,
            PlayerCommand::CancelAutoNext => {
                if matches!(session.phase, Phase::Ended(_)) {
                    self.finish(None).await;
                }
                return;
            }
            PlayerCommand::Next if is_offering => return self.play_offer(StartedBy::User).await,
            PlayerCommand::Next => {
                if let Some(next) = session.neighbour(rules::next) {
                    // Also while its stream is replaced.
                    let was_seen = file.sitting.is_some();
                    if was_seen && rules::next_means_watched(file.position, file.duration) {
                        self.mark_watched().await;
                    }
                    self.go_to(next).await;
                }
                return;
            }
            PlayerCommand::Previous => {
                if let Some(previous) = session.neighbour(rules::previous) {
                    self.go_to(previous).await;
                }
                return;
            }
            PlayerCommand::PlayEpisode(episode) => return self.go_to(episode).await,
            PlayerCommand::Replay if matches!(session.phase, Phase::Ended(_)) => {
                let episode = file.episode.clone();
                let by = StartedBy::User;
                return self.change_episode(episode, StartAt::Beginning, by).await;
            }
            PlayerCommand::SetQuality(quality) => return self.set_quality(quality).await,
            PlayerCommand::SkipSegment => {
                let offer = file.skips.offer.filter(|_| is_playing);
                if let Some(segment) = offer
                    && !self.player_hangs
                {
                    self.skip(segment).await;
                    self.publish();
                }
                return;
            }

            PlayerCommand::Pause if is_playing => PortCommand::Pause(true),
            PlayerCommand::Resume if is_playing => PortCommand::Pause(false),
            PlayerCommand::TogglePause if is_playing => PortCommand::Pause(!file.paused),
            PlayerCommand::Replay if is_playing => PortCommand::SeekTo(0.0),
            PlayerCommand::SeekTo(to) if is_playing => {
                PortCommand::SeekTo(to.min(file.duration.unwrap_or(f64::MAX)).max(0.0))
            }
            PlayerCommand::SeekBy(by) if is_playing => PortCommand::SeekBy(by),
            PlayerCommand::Pause
            | PlayerCommand::Resume
            | PlayerCommand::TogglePause
            | PlayerCommand::Replay
            | PlayerCommand::SeekTo(_)
            | PlayerCommand::SeekBy(_) => return,

            PlayerCommand::SetVolume(volume) => PortCommand::Volume(volume.min(LOUDEST)),
            PlayerCommand::SetMuted(muted) => PortCommand::Muted(muted),
            PlayerCommand::SetSpeed(speed) => PortCommand::Speed(in_range(speed)),
            PlayerCommand::SetSubtitlesVisible(visible) => PortCommand::SubtitlesVisible(visible),
            PlayerCommand::SetSubtitleDelay(delay) => PortCommand::SubtitleDelay(delay),
            PlayerCommand::SetSubtitleScale(scale) => {
                let scale = scale.clamp(0.5, 2.0);
                // No event tells it, and the next file needs it.
                session.subtitle_scale = scale;
                PortCommand::SubtitleScale(scale)
            }
            PlayerCommand::SetAudioDelay(delay) => PortCommand::AudioDelay(delay),
            // Only a player that cannot be controlled leaves the question.
            PlayerCommand::AnswerWatched(_) => return,
        };
        // Only what the user queued is left out: what the session itself sends has to arrive.
        if self.player_hangs {
            tracing::warn!("a command is left out, the player did not answer the one before");
            return;
        }
        self.ask_port(to_port).await;
    }

    async fn command_launched(&mut self, command: PlayerCommand) {
        let Some(session) = &mut self.session else {
            return;
        };
        let asks = matches!(session.phase, Phase::Asking(_));
        match command {
            PlayerCommand::Stop if session.is_playing() => {
                // Its end is not waited for: what it ran is all that can be known.
                if let Some(port) = session.port.clone() {
                    stop(&[port]).await;
                }
                self.on_launched_over().await;
            }
            PlayerCommand::Stop => self.finish(None).await,
            PlayerCommand::AnswerWatched(watched) if asks => {
                if watched {
                    self.mark_watched().await;
                }
                self.finish(None).await;
            }
            _ => {}
        }
    }

    /// A player that cannot be controlled has ended. Where the time it ran does not say that
    /// the episode was watched, the user is asked.
    async fn on_launched_over(&mut self) {
        let counts = self.count_launched().await;
        let Some(session) = &mut self.session else {
            return;
        };
        // Its events have ended, and the end of them must not end the question.
        session.events = None;
        // Nothing can be marked for a show that AniList does not know.
        if counts || session.anilist_id.is_none() {
            return self.finish(None).await;
        }
        self.end_sitting().await;
        if let Some(session) = &mut self.session {
            session.phase = Phase::Asking(Instant::now() + ASKS_FOR);
        }
        self.publish();
    }

    /// Marks the episode of a player that cannot be controlled watched, if it has run long
    /// enough for that. True when it has.
    async fn count_launched(&mut self) -> bool {
        let Some(session) = &mut self.session else {
            return false;
        };
        if !session.launched || !session.is_playing() {
            return false;
        }
        session.run_clock();
        let Some(ran) = session.file.sitting.as_ref().map(|clock| clock.ran) else {
            return false;
        };
        let cut = session.file.skips.known.first();
        let length = cut
            .map(|segment| segment.episode_length)
            .filter(|length| *length > 0.0);
        let length = match (length, session.anilist_id) {
            (None, Some(id)) => self.parts.extras.episode_length(id).await,
            (length, _) => length,
        };
        if !rules::ran_long_enough(ran, length) {
            return false;
        }
        self.mark_watched().await;
        true
    }

    async fn set_quality(&mut self, quality: QualityPref) {
        let Some(session) = &mut self.session else {
            return;
        };
        session.quality = quality;
        if !matches!(session.phase, Phase::Playing | Phase::Loading(_)) {
            // The next links are chosen by it.
            return;
        }
        let file = &mut session.file;
        if file.local.is_some() {
            // It has the one it was downloaded in.
            self.publish();
        } else if file.new_links.is_some() {
            // They are chosen by it.
        } else if file.links_since.elapsed() >= LINKS_KEPT {
            let engine = self.parts.engine.clone();
            let (show, mode) = (session.show, session.mode);
            let episode = file.episode.clone();
            file.new_links = Some(work(async move {
                let links = links_of(&*engine, show, &episode, mode);
                StartedBy::User.run(links).await
            }));
        } else if file.choose(quality) {
            self.load().await;
        } else {
            self.publish();
        }
    }

    /// Whether the player has taken it.
    async fn ask_port(&mut self, command: PortCommand) -> bool {
        let Some(session) = &self.session else {
            return false;
        };
        let is_reached = !session.control_lost && !session.launched;
        let Some(port) = session.port.as_ref().filter(|_| is_reached) else {
            return false;
        };
        let answer = tokio::select! {
            biased;
            // What is not saved yet does not wait for a player.
            () = self.closing.cancelled() => return false,
            answer = timeout(PORT_ANSWERS, port.command(command)) => answer,
        };
        match answer {
            Ok(Ok(())) => return true,
            Ok(Err(error)) => tracing::warn!(%error, "the player refused a command"),
            Err(_) => {
                tracing::warn!("the player did not answer a command");
                self.player_hangs = true;
            }
        }
        false
    }

    // Keeping

    /// Whether there was something to save.
    async fn save(&mut self) -> bool {
        let Some(session) = &mut self.session else {
            return false;
        };
        let mode = session.mode;
        let file = &mut session.file;
        file.save_at = Instant::now() + SAVE_EVERY;
        // Nothing says how far a player that cannot be controlled has got: what was saved of
        // the episode stays.
        if session.launched {
            self.store_watched().await;
            return false;
        }
        let (Some(id), Some(_)) = (session.anilist_id, &file.sitting) else {
            return false;
        };
        let position = Position {
            seconds: file.position,
            duration: file.duration,
            mode,
        };
        let store = &self.parts.store;
        let saved = store.save_position(id, &file.episode, position).await;
        // It may have failed before, or had no ID to go under.
        self.store_watched().await;
        saved
    }

    /// Saves at a moment the page is told of.
    async fn save_visibly(&mut self) {
        if self.save().await
            && let Some(session) = &mut self.session
        {
            session.library_changed = true;
        }
    }

    async fn check_watched(&mut self) {
        let threshold = self.parts.store.settings().watched_threshold;
        let reached = self.session.as_ref().is_some_and(|session| {
            let file = &session.file;
            let (at, duration) = (file.position, file.duration);
            !session.launched
                && !file.watched
                && (rules::reaches_threshold(at, duration, threshold)
                    || segments::in_late_outro(&file.skips.fitting, at, duration))
        });
        if reached {
            self.mark_watched().await;
        }
    }

    async fn mark_watched(&mut self) {
        let Some(session) = &mut self.session else {
            return;
        };
        session.file.watched = true;
        self.store_watched().await;
    }

    async fn store_watched(&mut self) {
        let Some(session) = &mut self.session else {
            return;
        };
        let file = &mut session.file;
        let Some(id) = session.anilist_id else { return };
        if !file.watched || file.watched_stored {
            return;
        }
        let store = &self.parts.store;
        let marked = store
            .mark_watched(id, &file.episode, session.mode, file.forgotten)
            .await;
        file.watched_stored = marked.is_some();
        session.library_changed |= marked == Some(true);
    }

    /// Saves the position and writes the sitting into the history.
    async fn end_sitting(&mut self) {
        self.save_visibly().await;
        let Some(session) = &mut self.session else {
            return;
        };
        session.run_clock();
        let Some(clock) = session.file.sitting.take() else {
            return;
        };
        if let Some(anilist_id) = session.anilist_id {
            let sitting = Sitting {
                anilist_id,
                episode: session.file.episode.clone(),
                started_at: clock.started_at,
                seconds_watched: clock.ran.as_secs_f64(),
                backend: session.backend,
                mode: session.mode,
                was_local: session.file.local.is_some(),
            };
            session.library_changed |= self.parts.store.end_sitting(sitting).await;
        }
    }

    /// Ends the session, for a reason or because it is over.
    async fn finish(&mut self, error: Option<CommandError>) {
        // A player that still runs is left to the time it has run, without a question.
        self.count_launched().await;
        self.end_sitting().await;
        // The player is not asked to take its words back: the stop takes its window, or the
        // player itself, away, and one that hangs would be waited for twice.
        if let Some(session) = &mut self.session {
            session.file.skips.offer = None;
        }
        self.publish();
        let Some(session) = self.session.take() else {
            return;
        };
        let snapshot = PlayerSnapshot {
            state: match error {
                Some(_) => PlayerState::Error,
                None => PlayerState::Idle,
            },
            error,
            capabilities: Capabilities::default(),
            next_offer: None,
            offer_due: None,
            asks_if_watched: false,
            ..session.snapshot()
        };

        drop(session.listing);
        drop(session.poster);
        drop(session.file.new_links);
        drop(session.file.skips);
        // What Moonreel has only started stays open when Moonreel quits, also while it is being
        // started. What it controls is ended by `quit`, which follows then.
        let closing = self.closing.is_cancelled();
        let ports = match session.phase {
            Phase::Loading(Some(work)) => {
                end(work).await;
                // Any of them may have been about to start.
                if closing {
                    Vec::new()
                } else {
                    self.parts.ports.clone()
                }
            }
            phase => {
                // Before the player is asked, which can take a moment: it ends the engine's run.
                drop(phase);
                let stays = closing && session.launched;
                Vec::from_iter(session.port.filter(|_| !stays))
            }
        };
        stop(&ports).await;
        let store = &self.parts.store;
        let settings = store.settings();
        // A player may go further in its own window than the settings do.
        let (volume, speed) = (session.volume.min(LOUDEST), in_range(session.speed));
        let (began_volume, began_speed) = session.began_with;
        // A setting changed while the session ran is the later word, and stays.
        if settings.volume == began_volume && volume != began_volume.min(LOUDEST) {
            store.remember_volume(volume).await;
        }
        if settings.remember_speed
            && settings.speed == began_speed
            && speed != in_range(began_speed)
        {
            store.remember_speed(speed).await;
        }

        let code = snapshot.error.as_ref().map(|error| error.code.as_str());
        tracing::info!(
            session = session.id,
            error = code,
            "the playback session is over"
        );
        self.set_snapshot(Some(snapshot));
    }

    /// The error of the last session has been read.
    fn dismiss_error(&self) {
        self.snapshots.send_if_modified(|current| match current {
            Some(snapshot) if snapshot.state == PlayerState::Error => {
                snapshot.state = PlayerState::Idle;
                snapshot.error = None;
                true
            }
            _ => false,
        });
    }
}

/// As the settings allow it.
fn in_range(speed: f64) -> f64 {
    speed.clamp(0.5, 2.0)
}

/// The downloaded file of the episode, or else its links. Where there is a file the engine is
/// not asked for anything.
fn source_of(
    parts: &PlayerParts,
    session: &Session,
    by: StartedBy,
) -> Work<Result<Source, CommandError>> {
    let (engine, store) = (parts.engine.clone(), parts.store.clone());
    let (show, mode) = (session.show, session.mode);
    let episode = session.file.episode.clone();
    work(async move {
        if let Some(id) = show.anilist_id()
            && let Some(file) = store.local_file(id, &episode, mode).await?
        {
            let list = store.known_episodes(id, &episode, mode).await;
            return Ok(Source::File { file, list });
        }
        let links = by.run(links_of(&*engine, show, &episode, mode)).await?;
        Ok(Source::Stream(links))
    })
}

async fn links_of(
    engine: &dyn Engine,
    show: WantedShow,
    episode: &EpisodeNumber,
    mode: Mode,
) -> Result<Resolved, CommandError> {
    let address = engine.source_ref(show, mode).await?;
    Ok(engine
        .resolve(show.anilist_id(), &address, episode, mode)
        .await?)
}

async fn stop(ports: &[Arc<dyn PlayerPort>]) {
    for port in ports {
        if timeout(PORT_ANSWERS, port.stop()).await.is_err() {
            tracing::warn!("the player did not stop in time");
        }
    }
}

/// Gives the file to the first back end that starts. One that is None is not in this build.
async fn start_first(
    ports: Vec<(Backend, Option<Arc<dyn PlayerPort>>)>,
    media: Media,
    wants_flatpak: bool,
) -> Result<Started, CommandError> {
    let mut failed = None;
    let mut reasons = Vec::new();
    let mut mpv = None;
    for (backend, port) in ports {
        if backend == Backend::Mpv {
            mpv.clone_from(&port);
        }
        let reason = match port {
            Some(port) => match port.load(media.clone()).await {
                Ok(events) => {
                    return Ok(Started {
                        port,
                        events,
                        failed,
                    });
                }
                Err(error) => error.to_string(),
            },
            None => "not in this build".into(),
        };
        let error = PlayerError::BackendStartFailed {
            backend,
            detail: reason,
        };
        tracing::warn!(%error, "trying another player");
        reasons.push(error.to_string());
        failed.get_or_insert(backend);
    }
    let detail = reasons.join("; ");
    let mut error = CommandError::from(PlayerError::NoBackend { detail });
    // What can be done about it is known for mpv alone.
    if let Some(port) = mpv {
        let reason = match port.info().await.reason {
            // With the Flatpak asked for, no other mpv is looked for.
            Some(Unavailable::NotInstalled) if wants_flatpak => "flatpak_missing",
            Some(Unavailable::NotInstalled) => "not_installed",
            Some(Unavailable::TooOld) => "too_old",
            Some(Unavailable::NotSupportedOnOs) => "not_supported",
            None => "not_started",
        };
        error = error.with_param("reason", reason);
        // Installing changes nothing where a copy is there already.
        if reason == "not_installed"
            && let Some(install) = distro::install_command().await
        {
            error = error
                .with_param("command", install.command)
                .with_param("family", install.family);
        }
    }
    Err(error)
}

/// Whole seconds until a countdown ends, rounded up.
fn seconds_left(due: Instant) -> u8 {
    let left = due.saturating_duration_since(Instant::now()).as_millis();
    u8::try_from(left.div_ceil(1000)).unwrap_or(u8::MAX)
}
