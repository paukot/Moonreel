// SPDX-License-Identifier: GPL-3.0-or-later
#![allow(clippy::unwrap_used, clippy::panic, dead_code)]

//! A session on a stage: an engine, players and a store that do what a test tells them, and
//! write down what they were asked.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use async_trait::async_trait;
use moonreel_common::ids::{
    AnilistId, EpisodeNumber, LocalId, Mode, QualityPref, SourceRef, SourceRefKind, SourceShow,
    StreamLink,
};
use moonreel_engine::{
    Engine, EngineError, EngineHealth, EngineStatus, Resolved, SearchOpts, StartedBy, WantedShow,
};
use moonreel_player::media_controls::{MediaKey, MediaKeys, MediaPort, NowPlaying};
use moonreel_player::port::{Media, PlayerPort, PortCommand, PortError, PortEvent, PortEvents};
use moonreel_player::{
    BackendInfo, Capabilities, LocalFile, PlaybackRequest, Player, PlayerCommand, PlayerError,
    PlayerEvent, PlayerParts, PlayerSnapshot, PlayerState, SessionStore, ShowExtras, Sitting,
    StartAt, Unavailable, backend_name,
};
use moonreel_storage::settings::{Backend, Settings, SettingsDefaults};
use moonreel_storage::{EpisodeProgress, Position, SegmentKind, StoredSegment};
use tokio::sync::{mpsc, watch};

pub const SHOW: AnilistId = AnilistId(7);
pub const LOCAL: LocalId = LocalId(3);

pub fn episode(number: &str) -> EpisodeNumber {
    EpisodeNumber(number.into())
}

pub fn request(number: &str) -> PlaybackRequest {
    PlaybackRequest {
        show: WantedShow::Anilist(SHOW),
        title: "Big Show".into(),
        episode: episode(number),
        mode: Mode::Sub,
        quality: QualityPref::Best,
        start: StartAt::Beginning,
        backend: None,
        queue: Vec::new(),
    }
}

pub fn link(quality: &str, run: usize) -> StreamLink {
    StreamLink {
        quality: quality.into(),
        server: "secret-server".into(),
        url: format!("https://example.invalid/{run}/{quality}"),
        referer: None,
        origin: None,
        hls: true,
        audio_url: None,
        subtitle_url: None,
    }
}

pub struct EngineState {
    /// Each resolve, as "7 episode mode" or "local 3 …".
    pub resolves: Vec<String>,
    /// Who started each of them.
    pub started_by: Vec<StartedBy>,
    pub lists: usize,
    /// Nothing is reached: every question is an error.
    pub is_offline: bool,
    /// Answers in place of the usual one, in order.
    pub failures: VecDeque<EngineError>,
    pub names_the_show: Option<AnilistId>,
    /// Resolves wait until this is false.
    pub hangs: watch::Sender<bool>,
    pub list_hangs: watch::Sender<bool>,
    /// Runs that were dropped before they ended.
    pub cancelled: usize,
    pub panics: bool,
    pub gives_no_links: bool,
    pub episodes: Result<Vec<EpisodeNumber>, EngineError>,
}

pub struct FakeEngine(pub Mutex<EngineState>);

struct Running<'a>(&'a FakeEngine, bool);

impl Drop for Running<'_> {
    fn drop(&mut self) {
        if !self.1 {
            self.0.0.lock().unwrap().cancelled += 1;
        }
    }
}

#[async_trait]
impl Engine for FakeEngine {
    async fn source_ref(&self, show: WantedShow, _: Mode) -> Result<SourceRef, EngineError> {
        if self.0.lock().unwrap().is_offline {
            let detail = "for the test".into();
            return Err(EngineError::Network { detail });
        }
        let token = match show {
            WantedShow::Anilist(id) => id.0.to_string(),
            WantedShow::Local(id) => format!("local {}", id.0),
        };
        Ok(SourceRef {
            provider: "made-up".into(),
            kind: SourceRefKind::Bridge { token },
        })
    }

    async fn search(&self, _: &str, _: SearchOpts) -> Result<Vec<SourceShow>, EngineError> {
        panic!("a session never searches");
    }

    async fn episodes(
        &self,
        _: Option<AnilistId>,
        _: &SourceRef,
        _: Mode,
    ) -> Result<Vec<EpisodeNumber>, EngineError> {
        // It only looks for what comes after the episode.
        assert_eq!(StartedBy::of_this_work(), StartedBy::Moonreel);
        let mut hangs = {
            let mut state = self.0.lock().unwrap();
            state.lists += 1;
            state.list_hangs.subscribe()
        };
        hangs.wait_for(|hangs| !hangs).await.unwrap();
        self.0.lock().unwrap().episodes.clone()
    }

    async fn refresh_episodes(
        &self,
        _: Option<AnilistId>,
        _: &SourceRef,
        _: Mode,
    ) -> Result<Vec<EpisodeNumber>, EngineError> {
        panic!("a session is content with the kept list");
    }

    async fn resolve(
        &self,
        wanted: Option<AnilistId>,
        show: &SourceRef,
        episode: &EpisodeNumber,
        mode: Mode,
    ) -> Result<Resolved, EngineError> {
        let SourceRefKind::Bridge { token } = &show.kind else {
            panic!("not an address of this engine");
        };
        let known = Some(token).filter(|token| !token.starts_with("local"));
        assert_eq!(wanted.map(|id| id.0.to_string()).as_ref(), known);
        let mut hangs = {
            let mut state = self.0.lock().unwrap();
            state.started_by.push(StartedBy::of_this_work());
            state
                .resolves
                .push(format!("{token} {} {mode:?}", episode.0));
            state.hangs.subscribe()
        };
        let mut running = Running(self, false);
        hangs.wait_for(|hangs| !hangs).await.unwrap();
        running.1 = true;
        let mut state = self.0.lock().unwrap();
        if state.panics {
            drop(state);
            panic!("for the test");
        }
        if let Some(error) = state.failures.pop_front() {
            return Err(error);
        }
        let run = state.resolves.len();
        let mut links = vec![link("1080p", run), link("720p", run)];
        links.retain(|_| !state.gives_no_links);
        Ok(Resolved {
            links,
            anilist_id: state.names_the_show,
            title: None,
        })
    }

    async fn self_test(&self) -> EngineHealth {
        panic!("a session never tests the engine");
    }

    fn status(&self) -> EngineStatus {
        EngineStatus::default()
    }
}

#[derive(Default)]
pub struct PortState {
    pub loads: Vec<Media>,
    /// Commands and stops, in order.
    pub asked: Vec<String>,
    pub events: Option<mpsc::UnboundedSender<PortEvent>>,
    pub does_not_start: bool,
    /// Why `info` says it cannot play here.
    pub unavailable: Option<Unavailable>,
    pub start_hangs: bool,
    pub hangs: bool,
    /// The player is one that cannot be controlled.
    pub launches: bool,
}

pub struct FakePort {
    backend: Backend,
    pub state: Mutex<PortState>,
}

#[async_trait]
impl PlayerPort for FakePort {
    fn backend(&self) -> Backend {
        self.backend
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            control: true,
            position: true,
            ..Capabilities::default()
        }
    }

    async fn info(&self) -> BackendInfo {
        let reason = self.state.lock().unwrap().unavailable;
        BackendInfo {
            backend: self.backend,
            available: reason.is_none(),
            path: None,
            version: None,
            reason,
            control: false,
            used: false,
        }
    }

    async fn load(&self, media: Media) -> Result<PortEvents, PortError> {
        let (sender, events) = mpsc::unbounded_channel();
        let start_hangs = {
            let mut state = self.state.lock().unwrap();
            if state.does_not_start {
                return Err(PortError("no socket".into()));
            }
            state.loads.push(media);
            if state.launches {
                for event in [PortEvent::LaunchOnly, PortEvent::Loaded] {
                    drop(sender.send(event));
                }
            }
            state.events = Some(sender);
            state.start_hangs
        };
        if start_hangs {
            std::future::pending::<()>().await;
        }
        Ok(events)
    }

    async fn command(&self, command: PortCommand) -> Result<(), PortError> {
        let hangs = {
            let mut state = self.state.lock().unwrap();
            state.asked.push(format!("{command:?}"));
            state.hangs
        };
        if hangs {
            std::future::pending::<()>().await;
        }
        Ok(())
    }

    async fn stop(&self) {
        let hangs = {
            let mut state = self.state.lock().unwrap();
            state.asked.push("stop".into());
            state.hangs
        };
        if hangs {
            std::future::pending::<()>().await;
        }
    }

    async fn quit(&self) {
        self.state.lock().unwrap().asked.push("quit".into());
    }
}

pub struct FakeStore {
    pub settings: Mutex<Settings>,
    /// By episode, or by show and episode as in "7 ep 1".
    pub progress: Mutex<HashMap<String, EpisodeProgress>>,
    /// The downloaded episodes, as "1 Sub". One without a file is found to be gone.
    pub files: Mutex<HashMap<String, Option<LocalFile>>>,
    /// The episodes that are known of a downloaded one.
    pub known: Mutex<Vec<EpisodeNumber>>,
    /// The next mark cannot be stored.
    pub refuses_a_mark: Mutex<bool>,
    /// What was written, in order.
    pub written: Mutex<Vec<String>>,
}

impl FakeStore {
    fn write(&self, line: String) {
        self.written.lock().unwrap().push(line);
    }
}

#[async_trait]
impl SessionStore for FakeStore {
    fn settings(&self) -> Arc<Settings> {
        Arc::new(self.settings.lock().unwrap().clone())
    }

    async fn progress(&self, id: AnilistId, episode: &EpisodeNumber) -> Option<EpisodeProgress> {
        let progress = self.progress.lock().unwrap();
        let of_this_show = progress.get(&format!("{} ep {}", id.0, episode.0));
        of_this_show.or_else(|| progress.get(&episode.0)).cloned()
    }

    async fn local_file(
        &self,
        _: AnilistId,
        episode: &EpisodeNumber,
        mode: Mode,
    ) -> Result<Option<LocalFile>, PlayerError> {
        let key = format!("{} {mode:?}", episode.0);
        let mut files = self.files.lock().unwrap();
        if files.get(&key) == Some(&None) {
            files.remove(&key);
            return Err(PlayerError::FileMissing);
        }
        Ok(files.get(&key).cloned().flatten())
    }

    async fn known_episodes(&self, _: AnilistId, _: &EpisodeNumber, _: Mode) -> Vec<EpisodeNumber> {
        self.known.lock().unwrap().clone()
    }

    async fn save_position(&self, id: AnilistId, episode: &EpisodeNumber, at: Position) -> bool {
        self.write(format!("{} ep {} at {}", id.0, episode.0, at.seconds));
        true
    }

    async fn mark_watched(
        &self,
        id: AnilistId,
        episode: &EpisodeNumber,
        _: Mode,
        forgotten: bool,
    ) -> Option<bool> {
        if std::mem::take(&mut *self.refuses_a_mark.lock().unwrap()) {
            return None;
        }
        let again = if forgotten { " again" } else { "" };
        self.write(format!("{} ep {} watched{again}", id.0, episode.0));
        Some(true)
    }

    async fn end_sitting(&self, sitting: Sitting) -> bool {
        let source = if sitting.was_local {
            " from a file"
        } else {
            ""
        };
        self.write(format!(
            "{} ep {} sat {} s in {}{source}",
            sitting.anilist_id.0,
            sitting.episode.0,
            sitting.seconds_watched.round(),
            backend_name(sitting.backend)
        ));
        true
    }

    async fn remember_volume(&self, volume: u8) {
        self.write(format!("volume {volume}"));
    }

    async fn remember_speed(&self, speed: f64) {
        self.write(format!("speed {speed}"));
    }
}

#[derive(Default)]
pub struct ExtrasState {
    /// By episode.
    pub segments: HashMap<String, Vec<StoredSegment>>,
    /// The answer to a question that names the length of the file, where it is another one.
    pub measured: HashMap<String, Vec<StoredSegment>>,
    /// Each question, as "7 2", or "7 2 of 100" with the length of the file.
    pub asked: Vec<String>,
    /// Answers wait until this is false.
    pub hangs: watch::Sender<bool>,
    /// A question fails its task, as a fault in what answers it would.
    pub breaks: bool,
    /// What the catalog says an episode runs, in seconds.
    pub length: Option<f64>,
    pub poster: Option<PathBuf>,
}

#[derive(Default)]
pub struct FakeExtras(pub Mutex<ExtrasState>);

#[async_trait]
impl ShowExtras for FakeExtras {
    async fn skip_times(
        &self,
        show: AnilistId,
        episode: &EpisodeNumber,
        duration: Option<f64>,
    ) -> Vec<StoredSegment> {
        let (answer, breaks, mut hangs) = {
            let mut state = self.0.lock().unwrap();
            let length = duration.map(|of| format!(" of {of}")).unwrap_or_default();
            state
                .asked
                .push(format!("{} {}{length}", show.0, episode.0));
            let measured = duration.and_then(|_| state.measured.get(&episode.0));
            let answer = measured.or_else(|| state.segments.get(&episode.0));
            let answer = answer.cloned().unwrap_or_default();
            (answer, state.breaks, state.hangs.subscribe())
        };
        assert!(!breaks, "made to fail");
        // Fails only without the stage, and then nobody waits.
        drop(hangs.wait_for(|hangs| !hangs).await);
        answer
    }

    async fn episode_length(&self, _: AnilistId) -> Option<f64> {
        self.0.lock().unwrap().length
    }

    async fn poster(&self, _: AnilistId) -> Option<PathBuf> {
        self.0.lock().unwrap().poster.clone()
    }
}

#[derive(Default)]
pub struct FakeMedia {
    pub shown: Mutex<Vec<Option<NowPlaying>>>,
    keys: Mutex<Option<MediaKeys>>,
}

impl MediaPort for FakeMedia {
    fn listen(&self, keys: MediaKeys) {
        *self.keys.lock().unwrap() = Some(keys);
    }

    fn show(&self, now: Option<NowPlaying>) {
        self.shown.lock().unwrap().push(now);
    }
}

/// Times of a file of a hundred seconds, which is what the player of the stage has.
pub fn segment(kind: SegmentKind, start: f64, end: f64) -> StoredSegment {
    StoredSegment {
        kind,
        start,
        end,
        episode_length: 100.0,
    }
}

pub struct Stage {
    pub extras: Arc<FakeExtras>,
    pub media: Arc<FakeMedia>,
    pub player: Player,
    pub engine: Arc<FakeEngine>,
    pub ports: Vec<Arc<FakePort>>,
    pub store: Arc<FakeStore>,
    pub told: mpsc::UnboundedReceiver<PlayerEvent>,
}

impl Stage {
    pub fn new() -> Self {
        Self::with(&[Backend::Mpv])
    }

    pub fn with(backends: &[Backend]) -> Self {
        let engine = Arc::new(FakeEngine(Mutex::new(EngineState {
            resolves: Vec::new(),
            started_by: Vec::new(),
            lists: 0,
            is_offline: false,
            failures: VecDeque::new(),
            names_the_show: None,
            hangs: watch::Sender::new(false),
            list_hangs: watch::Sender::new(false),
            cancelled: 0,
            panics: false,
            gives_no_links: false,
            episodes: Ok(["1", "2", "2.5", "3"].map(episode).to_vec()),
        })));
        let ports: Vec<_> = backends
            .iter()
            .map(|backend| {
                Arc::new(FakePort {
                    backend: *backend,
                    state: Mutex::default(),
                })
            })
            .collect();
        let defaults = SettingsDefaults {
            downloads_folder: Path::new("videos").display().to_string(),
            pre_release: true,
        };
        let store = Arc::new(FakeStore {
            settings: Mutex::new(Settings::defaults(&defaults)),
            progress: Mutex::default(),
            files: Mutex::default(),
            known: Mutex::default(),
            refuses_a_mark: Mutex::default(),
            written: Mutex::default(),
        });
        let extras = Arc::new(FakeExtras::default());
        let media = Arc::new(FakeMedia::default());
        let (player, told) = Player::start(PlayerParts {
            engine: engine.clone(),
            ports: ports.iter().map(|port| port.clone() as _).collect(),
            store: store.clone(),
            extras: extras.clone(),
            media: media.clone(),
        });
        Self {
            extras,
            media,
            player,
            engine,
            ports,
            store,
            told,
        }
    }

    /// Lets everything run that can. The clock is paused, so this waits for no real time, and
    /// moves it by a millisecond.
    pub async fn settle(&self) {
        self.pass(0.001).await;
    }

    /// Time passes, and each timer on the way fires.
    pub async fn pass(&self, seconds: f64) {
        tokio::time::sleep(Duration::from_secs_f64(seconds)).await;
    }

    pub fn now(&self) -> PlayerSnapshot {
        self.player.snapshots().borrow().clone().unwrap()
    }

    pub fn state(&self) -> PlayerState {
        self.now().state
    }

    pub fn error(&self) -> Option<String> {
        self.now().error.map(|error| error.code)
    }

    pub async fn command(&self, command: PlayerCommand) {
        self.player.command(command);
        self.settle().await;
    }

    pub fn engine(&self) -> MutexGuard<'_, EngineState> {
        self.engine.0.lock().unwrap()
    }

    pub fn port(&self) -> MutexGuard<'_, PortState> {
        self.ports[0].state.lock().unwrap()
    }

    pub fn settings(&self) -> MutexGuard<'_, Settings> {
        self.store.settings.lock().unwrap()
    }

    /// Since the last call.
    pub fn written(&self) -> Vec<String> {
        std::mem::take(&mut *self.store.written.lock().unwrap())
    }

    /// Since the last call.
    pub fn asked(&self) -> Vec<String> {
        std::mem::take(&mut self.port().asked)
    }

    /// Since the last call.
    pub fn told(&mut self) -> Vec<PlayerEvent> {
        std::iter::from_fn(|| self.told.try_recv().ok()).collect()
    }

    /// How often the page was told that the library changed, since the last call.
    pub fn library_changes(&mut self) -> usize {
        let told = self.told();
        let is_change = |event: &&PlayerEvent| **event == PlayerEvent::LibraryChanged(SHOW);
        told.iter().filter(is_change).count()
    }

    pub async fn event(&self, event: PortEvent) {
        let sender = self.port().events.clone().unwrap();
        // Refused when the session does not listen to this load any more.
        drop(sender.send(event));
        self.settle().await;
    }

    /// The file plays so many seconds from here on.
    pub async fn plays(&self, seconds: u32) {
        let from = self.now().position;
        for second in 1..=seconds {
            self.pass(1.0).await;
            let at = from + f64::from(second);
            self.event(PortEvent::Position(at)).await;
        }
    }

    /// The file comes to its end.
    pub async fn ends(&self) {
        self.event(PortEvent::Position(99.9)).await;
        self.event(PortEvent::EndOfFile).await;
    }

    /// Starts `request` and lets its file play, a hundred seconds long.
    pub async fn play(&self, request: PlaybackRequest) {
        self.player.play(request);
        self.settle().await;
        self.loaded().await;
    }

    pub fn extras(&self) -> MutexGuard<'_, ExtrasState> {
        self.extras.0.lock().unwrap()
    }

    pub fn knows(&self, episode: &str, segments: &[StoredSegment]) {
        self.extras()
            .segments
            .insert(episode.into(), segments.to_vec());
    }

    /// What the system shows now.
    pub fn shown(&self) -> Option<NowPlaying> {
        self.media.shown.lock().unwrap().last().cloned().flatten()
    }

    pub async fn press(&self, key: MediaKey) {
        let keys = self.media.keys.lock().unwrap().clone().unwrap();
        keys(key);
        self.settle().await;
    }

    /// A jump in the player, whoever asked for it.
    pub async fn jumps(&self, to: f64) {
        self.event(PortEvent::Seeking).await;
        self.event(PortEvent::Position(to)).await;
        self.event(PortEvent::Seeked(to)).await;
    }

    /// The player has loaded the file it was last given.
    pub async fn loaded(&self) {
        self.event(PortEvent::Duration(100.0)).await;
        self.event(PortEvent::Loaded).await;
        assert_eq!(self.state(), PlayerState::Playing);
    }
}
