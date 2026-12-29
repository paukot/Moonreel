// SPDX-License-Identifier: GPL-3.0-or-later

//! External mpv, driven over its control socket (docs/05-player.md, External mpv).
//! One mpv serves a session and the ones after it, until it has been idle for a while. A
//! Flatpak whose sandbox does not let the socket through is started once per file instead,
//! and only waited for.

mod client;
mod follower;
mod keys;
mod transport;

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use moonreel_common::host_text;
use moonreel_common::paths::player_socket;
use moonreel_storage::SegmentKind;
use moonreel_storage::settings::{Backend, SettingsStore};
use moonreel_tools::discovery::{Discovery, FLATPAK_MPV, Tool, ToolState};
use moonreel_tools::process::{Arg, Processes, Program, Running};
use moonreel_tools::version::Version;
use serde_json::{Map, Value, json};
use tokio::sync::Mutex;
use tokio::time::{Instant, interval, sleep, timeout};
use tokio_util::task::AbortOnDropHandle;

use self::client::{AskError, Client};
use self::follower::{CANCEL_NEXT, NEXT, OBSERVED, SKIP};
use self::keys::Binding;
use crate::args::{mpv_command_line, mpv_options, mpv_play_command_line};
use crate::launch_only::{self, Launched, SETTLES};
use crate::port::{Media, PlayerPort, PortCommand, PortError, PortEvents};
use crate::segments::{BySort, SkipSegment};
use crate::types::{BackendInfo, Capabilities, NextOffer, Unavailable};

const SOCKET_APPEARS: Duration = Duration::from_secs(5);
const LOOK_AGAIN: Duration = Duration::from_millis(25);
/// Together with `ENDS` less than the 2 s a session waits for a stop.
const PUT_AWAY: Duration = Duration::from_millis(700);
const ENDS: Duration = Duration::from_secs(1);
const FILE_ENDS: Duration = Duration::from_secs(5);
const IDLE: Duration = Duration::from_secs(10 * 60);
/// The key of the countdown's text (docs/14-i18n-and-accessibility.md, Strings used outside
/// the page).
const COUNTDOWN_TEXT: &str = "host.mpv.next_countdown";
/// For how long mpv shows that a segment can be skipped, in milliseconds.
const HINT: u32 = 5000;
/// A chapter that begins this soon after a segment ends takes the place of the empty one.
const TOUCHES: f64 = 0.5;

pub struct MpvParts {
    pub discovery: Arc<Discovery>,
    pub processes: Processes,
    /// The whole environment of mpv.
    pub env: Vec<(OsString, OsString)>,
    pub home: PathBuf,
    /// For the control sockets. Made when missing, and closed to other users.
    pub sockets: PathBuf,
    /// Asked before every episode.
    pub settings: Box<dyn Fn() -> MpvSettings + Send + Sync>,
}

/// What the user has set, for external mpv alone.
#[derive(Debug, Clone)]
pub struct MpvSettings {
    /// Takes the mpv of the Flatpak although there is another one.
    pub flatpak: bool,
    pub extra_args: Vec<String>,
    pub key_next: String,
    pub key_cancel_next: String,
    pub key_skip: String,
    /// The translated countdown. None until a page has sent its texts, and then none is shown.
    pub countdown: Option<String>,
    /// The translated offers to skip, as the countdown.
    pub hints: BySort<Option<String>>,
    /// The translated names of the chapters that segments are written as.
    pub chapter_names: BySort<Option<String>>,
}

impl MpvSettings {
    pub fn of(store: &SettingsStore) -> Self {
        let settings = store.current();
        let texts = &store.internal().host_strings;
        let text = |key: &str| texts.get(key).cloned();
        let mut extra_args = Vec::new();
        if !settings.audio_language.trim().is_empty() {
            extra_args.push(format!("--alang={}", settings.audio_language.trim()));
        }
        if !settings.subtitle_language.trim().is_empty() {
            extra_args.push(format!("--slang={}", settings.subtitle_language.trim()));
        }
        extra_args.push(format!("--sub-color={}", settings.subtitle_color));
        extra_args.push(format!("--sub-border-size={}", settings.subtitle_outline));
        extra_args.extend(settings.mpv_extra_args.iter().cloned());
        Self {
            flatpak: settings.mpv_flatpak,
            extra_args,
            key_next: settings.mpv_key_next.clone(),
            key_cancel_next: settings.mpv_key_cancel_next.clone(),
            key_skip: settings.mpv_key_skip.clone(),
            countdown: text(COUNTDOWN_TEXT),
            hints: BySort {
                intro: text("host.mpv.skip_intro"),
                outro: text("host.mpv.skip_outro"),
                recap: text("host.mpv.skip_recap"),
            },
            chapter_names: BySort {
                intro: text("host.mpv.chapter_intro"),
                outro: text("host.mpv.chapter_outro"),
                recap: text("host.mpv.chapter_recap"),
            },
        }
    }
}

pub struct Mpv {
    parts: MpvParts,
    sockets_made: AtomicU32,
    /// Held while it starts, so that there is never a second one.
    instance: Mutex<Option<Instance>>,
    /// The mpv that could not be reached and only plays its file.
    launched: Mutex<Option<Launched>>,
}

/// What an mpv was started with. Another one is needed when it changes.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Launch {
    /// mpv, or the `flatpak` that runs it.
    program: PathBuf,
    version: Option<Version>,
    flatpak: bool,
    extra_args: Vec<String>,
}

/// What became of a started mpv.
enum Reach {
    Reached(Running, Socket, Box<dyn transport::Stream>),
    /// It ended before it could be reached.
    Ended,
    /// It runs, and makes no socket.
    Silent(Running, PortError),
}

/// A socket file is left behind by an mpv that was killed.
struct Socket(PathBuf);

impl Drop for Socket {
    fn drop(&mut self) {
        // Usually mpv has removed it.
        let _ = std::fs::remove_file(&self.0);
    }
}

/// A running mpv. Dropping it kills the process.
struct Instance {
    launch: Launch,
    client: Arc<Client>,
    process: Running,
    _socket: Socket,
    /// The values mpv had at its start, which are the user's own.
    users_own: HashMap<&'static str, Value>,
    next_key: Option<Binding>,
    skip_key: Option<Binding>,
    /// Whether an offer to skip may still be on the screen.
    hint_shown: bool,
    countdown: Option<Countdown>,
    /// Quits mpv when nothing has played for a while.
    idle: Option<AbortOnDropHandle<()>>,
}

struct Countdown {
    ticks: Option<AbortOnDropHandle<()>>,
    cancel_key: Option<Binding>,
}

impl Mpv {
    pub fn new(parts: MpvParts) -> Self {
        Self {
            parts,
            sockets_made: AtomicU32::new(0),
            instance: Mutex::new(None),
            launched: Mutex::new(None),
        }
    }

    async fn find(&self) -> (ToolState, bool) {
        let wants_flatpak = (self.parts.settings)().flatpak;
        self.parts.discovery.mpv(wants_flatpak, true).await
    }

    /// None for a Flatpak whose sandbox does not let the socket through.
    async fn start(&self, launch: &Launch) -> Result<Option<Instance>, PortError> {
        let mut reach = self.run(launch, &launch.extra_args).await?;
        if matches!(reach, Reach::Ended) && !launch.extra_args.is_empty() {
            tracing::warn!("mpv ended at once, trying it without the extra arguments");
            reach = self.run(launch, &[]).await?;
        }
        let (process, socket, stream) = match reach {
            Reach::Reached(process, socket, stream) => (process, socket, stream),
            Reach::Ended => return Err(PortError("mpv ended at once".into())),
            Reach::Silent(process, error) if launch.flatpak => {
                tracing::warn!(%error, "mpv is started without a control socket");
                // Before another one opens its window.
                let ended = process.ended().clone();
                drop(process);
                drop(timeout(ENDS, ended.cancelled()).await);
                return Ok(None);
            }
            Reach::Silent(_, error) => return Err(error),
        };
        let launch = launch.clone();
        let client = Arc::new(Client::new(stream, process.ended().clone()));
        for (number, name) in OBSERVED.iter().enumerate() {
            client
                .ask(json!(["observe_property", number + 1, name]))
                .await?;
        }
        Ok(Some(Instance {
            launch,
            client,
            process,
            _socket: socket,
            users_own: HashMap::new(),
            next_key: None,
            skip_key: None,
            hint_shown: false,
            countdown: None,
            idle: None,
        }))
    }

    async fn run(&self, launch: &Launch, extra_args: &[String]) -> Result<Reach, PortError> {
        let folder = &self.parts.sockets;
        let not_private = |error| PortError(format!("no folder for the control socket: {error}"));
        transport::private_folder(folder)
            .await
            .map_err(not_private)?;
        // A name of its own for each: an mpv that ends slowly removes its socket late.
        let number = self.sockets_made.fetch_add(1, Ordering::Relaxed);
        let socket = Socket(folder.join(player_socket(std::process::id(), number)));
        // Left by an earlier Moonreel that had the same process number.
        let _ = tokio::fs::remove_file(&socket.0).await;

        let mut args = mpv_command_line(extra_args, launch.version, &socket.0);
        if launch.flatpak {
            // The sandbox sees the folder of the socket only when it is told to.
            let mut shared = OsString::from("--filesystem=");
            shared.push(folder);
            let sandbox = [
                Arg::plain("run"),
                Arg::Plain(shared),
                Arg::plain(FLATPAK_MPV),
            ];
            args.splice(0..0, sandbox);
            // No window before the socket is known to work: another mpv may take its place.
            args.push(Arg::plain("--force-window=no"));
        }
        let started = self.parts.processes.start(self.program(launch, args)).await;
        let process = started.map_err(|error| PortError(error.to_string()))?;
        Ok(match connect(&socket.0, &process).await {
            Ok(Some(stream)) => Reach::Reached(process, socket, stream),
            Ok(None) => Reach::Ended,
            Err(error) => Reach::Silent(process, error),
        })
    }

    fn program(&self, launch: &Launch, args: Vec<Arg>) -> Program {
        Program {
            program: launch.program.clone(),
            args,
            env: self.parts.env.clone(),
            folder: self.parts.home.clone(),
        }
    }

    /// Gives the file to an mpv of the Flatpak on its command line.
    async fn play_without_socket(
        &self,
        launch: &Launch,
        media: &Media,
    ) -> Result<PortEvents, PortError> {
        let mut args = vec![Arg::plain("run"), Arg::plain(FLATPAK_MPV)];
        let own = mpv_play_command_line(&launch.extra_args, launch.version, media);
        args.extend(own);
        let program = self.program(launch, args);
        launch_only::launch(&self.parts.processes, program, SETTLES, &self.launched).await
    }
}

/// Waits until mpv has made its socket. None when mpv ends instead.
async fn connect(
    socket: &Path,
    process: &Running,
) -> Result<Option<Box<dyn transport::Stream>>, PortError> {
    let give_up = Instant::now() + SOCKET_APPEARS;
    loop {
        let error = match transport::connect(socket).await {
            Ok(stream) => return Ok(Some(stream)),
            Err(error) => error,
        };
        if process.ended().is_cancelled() {
            return Ok(None);
        }
        if Instant::now() >= give_up {
            return Err(PortError(format!("no control socket: {error}")));
        }
        sleep(LOOK_AGAIN).await;
    }
}

impl Instance {
    async fn load(
        &mut self,
        media: &Media,
        settings: &MpvSettings,
    ) -> Result<PortEvents, AskError> {
        self.idle = None;
        self.end_countdown().await;
        self.client.unload();

        let options = mpv_options(media);
        if self.users_own.is_empty() {
            let mut users_own = HashMap::new();
            for (name, _) in &options.properties {
                users_own.insert(*name, self.client.get(name).await?);
            }
            self.users_own = users_own;
        }
        // With this option of the user's, mpv undoes at the end of a file what was written while
        // it played.
        if self.client.get("reset-on-next-file").await? != json!([]) {
            self.end_file().await?;
        }
        for (name, value) in &options.properties {
            let Some(value) = value.as_ref().or_else(|| self.users_own.get(name)) else {
                continue;
            };
            match self.client.set(name, value).await {
                Err(AskError::Refused(reason)) => {
                    tracing::warn!(name, reason, "mpv did not take a property");
                }
                result => result?,
            }
        }
        // It was closed when the last session ended.
        self.client.set("force-window", &json!("immediate")).await?;
        if self.next_key.is_none() {
            self.next_key = Binding::new(&self.client, &settings.key_next, NEXT).await;
        }
        if self.skip_key.is_none() {
            self.skip_key = Binding::new(&self.client, &settings.key_skip, SKIP).await;
        }
        self.hint_shown = false;

        // Named, because the places of the arguments differ between versions of mpv.
        let load: Map<String, Value> = options
            .load
            .iter()
            .map(|(name, value)| ((*name).into(), json!(value)))
            .collect();
        self.client
            .load(json!({
                "name": "loadfile", "url": media.url, "flags": "replace", "options": load,
            }))
            .await
    }

    async fn end_file(&self) -> Result<(), AskError> {
        let ended = async {
            self.client.ask(json!(["stop"])).await?;
            // Refused once there is no file, which is after mpv has undone what it undoes.
            // `idle-active` would be true before that.
            loop {
                match self.client.get("path").await {
                    Ok(_) => sleep(LOOK_AGAIN).await,
                    Err(AskError::Refused(_)) => return Ok(()),
                    Err(lost) => return Err(lost),
                }
            }
        };
        timeout(FILE_ENDS, ended)
            .await
            .unwrap_or(Err(AskError::Lost))
    }

    async fn start_countdown(&mut self, offer: &NextOffer, settings: &MpvSettings) {
        self.end_countdown().await;
        let cancel_key = Binding::new(&self.client, &settings.key_cancel_next, CANCEL_NEXT).await;
        let ticks = settings.countdown.clone().map(|text| {
            let ticks = count_down(
                self.client.clone(),
                text,
                offer.clone(),
                settings.key_cancel_next.clone(),
            );
            AbortOnDropHandle::new(tokio::spawn(ticks))
        });
        self.countdown = Some(Countdown { ticks, cancel_key });
    }

    async fn end_countdown(&mut self) {
        let Some(countdown) = self.countdown.take() else {
            return;
        };
        drop(countdown.ticks);
        if let Some(key) = countdown.cancel_key {
            key.give_back(&self.client).await;
        }
        // Fails only without mpv, and then there is no text either.
        drop(self.client.ask(json!(["show-text", "", 1])).await);
    }

    async fn offer_to_skip(&mut self, kind: Option<SegmentKind>, settings: &MpvSettings) {
        // The key in force: the setting may have changed since it was bound, and mpv may have
        // refused its name. Without one there is nothing to say.
        let hint = kind
            .and_then(|kind| settings.hints.of(kind).as_deref())
            .zip(self.skip_key.as_ref());
        let show = match hint {
            Some((hint, key)) => {
                let values = [("key", key.name())];
                json!(["show-text", host_text::fill(hint, &values), HINT])
            }
            None if self.hint_shown => json!(["show-text", "", 1]),
            None => return,
        };
        self.hint_shown = hint.is_some();
        // Fails only without mpv, and then there is no text either.
        drop(self.client.ask(show).await);
    }

    /// Takes the file and the window away. False when mpv itself has to go.
    async fn put_away(&mut self) -> bool {
        self.client.forget();
        let closed = async {
            self.end_countdown().await;
            // In the reverse order of taking them: they may be one and the same key.
            if let Some(key) = self.skip_key.take() {
                key.give_back(&self.client).await;
            }
            if let Some(key) = self.next_key.take() {
                key.give_back(&self.client).await;
            }
            // Before the stop: 0.35 closes the window only together with a file.
            self.client.set("force-window", &json!(false)).await?;
            self.client.ask(json!(["stop"])).await?;
            while self.client.get("vo-configured").await? == json!(true) {
                // The user's `reset-on-next-file` may have undone it at the end of the file.
                self.client.set("force-window", &json!(false)).await?;
                sleep(LOOK_AGAIN).await;
            }
            Ok::<_, AskError>(())
        };
        // An mpv that hangs, or 0.35, which keeps the window when nothing played any more.
        if !matches!(timeout(PUT_AWAY, closed).await, Ok(Ok(()))) {
            return false;
        }
        let client = self.client.clone();
        self.idle = Some(AbortOnDropHandle::new(tokio::spawn(async move {
            sleep(IDLE).await;
            tracing::info!("mpv was idle for long enough");
            drop(client.ask(json!(["quit"])).await);
        })));
        true
    }

    /// Lets mpv end by itself, and kills it when it does not.
    async fn quit(self) {
        let ended = async {
            // The answer may get lost in the end of mpv.
            drop(self.client.ask(json!(["quit"])).await);
            self.process.ended().cancelled().await;
        };
        if timeout(ENDS, ended).await.is_err() {
            tracing::warn!("mpv did not quit");
        }
    }
}

/// A chapter for each segment, and one without a name where no other begins at its end.
fn chapters(segments: &[SkipSegment], names: &BySort<Option<String>>) -> Value {
    let chapter = |time: f64, title: &str| json!({ "time": time, "title": title });
    let mut list = Vec::new();
    for (place, segment) in segments.iter().enumerate() {
        let name = names.of(segment.kind).as_deref().unwrap_or_default();
        list.push(chapter(segment.start, name));
        let is_followed = segments
            .get(place + 1)
            .is_some_and(|next| next.start - segment.end < TOUCHES);
        if !is_followed {
            list.push(chapter(segment.end, ""));
        }
    }
    list.into()
}

/// Shows the text once a second, with what is left.
async fn count_down(client: Arc<Client>, text: String, offer: NextOffer, cancel_key: String) {
    let mut seconds = interval(Duration::from_secs(1));
    for left in (1..=offer.seconds).rev() {
        seconds.tick().await;
        let values = [
            ("episode", offer.episode.0.as_str()),
            ("seconds", &left.to_string()),
            ("key", &cancel_key),
        ];
        // Longer than a second, so that it does not flicker.
        let show = json!(["show-text", host_text::fill(&text, &values), 1500]);
        if client.ask(show).await == Err(AskError::Lost) {
            return;
        }
    }
}

#[async_trait]
impl PlayerPort for Mpv {
    fn backend(&self) -> Backend {
        Backend::Mpv
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            control: true,
            position: true,
            seek: true,
            volume: true,
            speed: true,
            subtitles: true,
            quality_switch: true,
            overlay_ui: false,
            mini_player: false,
        }
    }

    async fn info(&self) -> BackendInfo {
        let (state, _) = self.find().await;
        let reason = match &state {
            ToolState::Found(_) => None,
            ToolState::TooOld { .. } => Some(Unavailable::TooOld),
            ToolState::Missing => Some(Unavailable::NotInstalled),
        };
        let found = match state {
            ToolState::Found(found) | ToolState::TooOld { found, .. } => Some(found),
            ToolState::Missing => None,
        };
        BackendInfo {
            backend: Backend::Mpv,
            available: reason.is_none(),
            path: found
                .as_ref()
                .map(|found| found.path.to_string_lossy().into_owned()),
            version: found
                .and_then(|found| found.version)
                .map(|version| version.to_string()),
            reason,
            // The player fills these in.
            control: false,
            used: false,
        }
    }

    async fn load(&self, media: Media) -> Result<PortEvents, PortError> {
        let settings = (self.parts.settings)();
        let mut instance = self.instance.lock().await;
        // The one before makes way.
        launch_only::close(&self.launched).await;
        let (state, flatpak) = self.find().await;
        let found = match state {
            ToolState::Found(found) => found,
            ToolState::TooOld { .. } => return Err(PortError("mpv is too old".into())),
            ToolState::Missing => return Err(PortError("mpv is not installed".into())),
        };
        let launch = Launch {
            program: found.path,
            version: found.version,
            flatpak,
            extra_args: settings.extra_args.clone(),
        };
        let usable = |mpv: &&mut Instance| mpv.launch == launch && mpv.client.is_open();
        if let Some(mpv) = instance.as_mut().filter(usable) {
            match mpv.load(&media, &settings).await {
                Ok(events) => return Ok(events),
                // The user may have closed it just now.
                Err(error) => tracing::info!(%error, "starting another mpv"),
            }
        }
        *instance = None;
        let loaded = async {
            let Some(mut mpv) = self.start(&launch).await? else {
                return Ok(None);
            };
            let events = mpv.load(&media, &settings).await?;
            Ok::<_, PortError>(Some((mpv, events)))
        };
        let outcome = match loaded.await {
            Ok(Some((mpv, events))) => {
                *instance = Some(mpv);
                Ok(events)
            }
            Ok(None) => self.play_without_socket(&launch, &media).await,
            Err(error) => Err(error),
        };
        if outcome.is_err() {
            // Another copy may do better the next time.
            let tool = if flatpak { Tool::FlatpakMpv } else { Tool::Mpv };
            self.parts.discovery.forget(tool).await;
        }
        outcome
    }

    async fn command(&self, command: PortCommand) -> Result<(), PortError> {
        let mut instance = self.instance.lock().await;
        let Some(mpv) = instance.as_mut() else {
            return Err(PortError("mpv does not run".into()));
        };
        let set = |name: &str, value: Value| json!(["set_property", name, value]);
        let command = match command {
            PortCommand::Pause(paused) => set("pause", json!(paused)),
            PortCommand::SeekTo(to) => json!(["seek", to, "absolute"]),
            PortCommand::SeekBy(by) => json!(["seek", by, "relative"]),
            PortCommand::Volume(volume) => set("volume", json!(volume)),
            PortCommand::Muted(muted) => set("mute", json!(muted)),
            PortCommand::Speed(speed) => set("speed", json!(speed)),
            PortCommand::SubtitlesVisible(visible) => set("sub-visibility", json!(visible)),
            PortCommand::SubtitleDelay(delay) => set("sub-delay", json!(delay)),
            PortCommand::SubtitleScale(scale) => set("sub-scale", json!(scale)),
            PortCommand::AudioDelay(delay) => set("audio-delay", json!(delay)),
            PortCommand::AddSubtitleFile(path) => json!(["sub-add", path, "select"]),
            PortCommand::Countdown(Some(offer)) => {
                let settings = (self.parts.settings)();
                mpv.start_countdown(&offer, &settings).await;
                return Ok(());
            }
            PortCommand::Countdown(None) => {
                mpv.end_countdown().await;
                return Ok(());
            }
            PortCommand::SkipOffer(kind) => {
                let settings = (self.parts.settings)();
                mpv.offer_to_skip(kind, &settings).await;
                return Ok(());
            }
            PortCommand::Chapters(segments) => {
                let names = (self.parts.settings)().chapter_names;
                set("chapter-list", chapters(&segments, &names))
            }
            PortCommand::Unload => {
                mpv.client.unload();
                json!(["stop"])
            }
            PortCommand::SetMiniPlayer(_)
            | PortCommand::SetVideoRect(_)
            | PortCommand::SetAudioTrack(_)
            | PortCommand::SetSubtitleTrack(_)
            | PortCommand::FrameStep
            | PortCommand::FrameBackStep
            | PortCommand::SetLoopFile(_)
            | PortCommand::AbLoop
            | PortCommand::SetAspectRatio(_)
            | PortCommand::SetVideoZoom(_)
            | PortCommand::SetVideoRotate(_)
            | PortCommand::SetDeinterlace(_)
            | PortCommand::SetHardwareDecoding(_)
            | PortCommand::Screenshot
            | PortCommand::RefreshStats => return Ok(()),
        };
        mpv.client.ask(command).await?;
        Ok(())
    }

    async fn stop(&self) {
        launch_only::close(&self.launched).await;
        let mut instance = self.instance.lock().await;
        // Out of its place meanwhile: when nobody waits for this any more, mpv is dropped, and
        // killed with it.
        let Some(mut mpv) = instance.take() else {
            return;
        };
        if mpv.put_away().await {
            *instance = Some(mpv);
        } else {
            mpv.quit().await;
        }
    }

    /// The one that only plays its file stays: the user goes on watching.
    async fn quit(&self) {
        if let Some(mpv) = self.instance.lock().await.take() {
            mpv.quit().await;
        }
    }
}
