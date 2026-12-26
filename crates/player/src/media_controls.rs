// SPDX-License-Identifier: GPL-3.0-or-later

//! The media keys and the desktop's media panel (docs/05-player.md, OS media controls): MPRIS
//! on Linux, the system's media transport controls on Windows, Now Playing on macOS. Only a
//! session that Moonreel controls is shown there.

use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use moonreel_common::host_text;
use moonreel_common::ids::EpisodeNumber;
use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig,
    SeekDirection,
};

use crate::types::{PlayerSnapshot, PlayerState};

/// Longer than anything that plays, and far below what the controls can count.
const LONGEST: f64 = 1e9;

#[cfg(test)]
#[path = "media_controls_test.rs"]
mod media_controls_test;

/// What the desktop is told about the session.
#[derive(Debug, Clone, PartialEq)]
pub struct NowPlaying {
    pub title: String,
    pub episode: EpisodeNumber,
    /// The poster's file.
    pub cover: Option<PathBuf>,
    pub duration: Option<f64>,
    pub position: f64,
    pub playing: bool,
    pub volume: u8,
}

/// What was asked for from outside Moonreel's window.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MediaKey {
    Play,
    Pause,
    Toggle,
    Next,
    Previous,
    Stop,
    /// A step of the usual size.
    SeekForward,
    SeekBack,
    /// In seconds, back when negative.
    SeekBy(f64),
    SeekTo(f64),
    Volume(u8),
}

pub type MediaKeys = Arc<dyn Fn(MediaKey) + Send + Sync>;

/// Where a session shows itself to the system.
pub trait MediaPort: Send + Sync {
    /// Where the keys go. Said once, before anything is shown.
    fn listen(&self, keys: MediaKeys);
    /// What plays, or with None that nothing does. Returns at once.
    fn show(&self, now: Option<NowPlaying>);
}

/// Nothing for a session that is over or that Moonreel does not control.
pub fn now_playing(snapshot: &PlayerSnapshot, cover: Option<&Path>) -> Option<NowPlaying> {
    use PlayerState::{Buffering, Error, Idle, Loading, Playing, Resolving};

    if !snapshot.capabilities.control || matches!(snapshot.state, Idle | Error) {
        return None;
    }
    let on_its_way = matches!(snapshot.state, Resolving | Loading | Playing | Buffering);
    Some(NowPlaying {
        title: snapshot.title.clone(),
        episode: snapshot.episode.clone(),
        cover: cover.map(Path::to_owned),
        duration: snapshot.duration,
        position: snapshot.position,
        playing: on_its_way && !snapshot.paused,
        volume: snapshot.volume,
    })
}

enum Update {
    Listen(MediaKeys),
    /// The handle of Moonreel's window.
    Window(isize),
    Show(Option<NowPlaying>),
}

/// The controls of the system. They have a thread of their own, which may wait for them: taking
/// them away does.
pub struct SystemMedia {
    updates: Sender<Update>,
}

impl SystemMedia {
    /// `episode_text` is the translated "Episode {{episode}}", None before a page has sent it.
    pub fn new(episode_text: impl Fn() -> Option<String> + Send + 'static) -> Self {
        let (updates, inbox) = channel();
        let thread = std::thread::Builder::new()
            .name("media-controls".into())
            .spawn(move || run(&inbox, &episode_text));
        if let Err(error) = thread {
            tracing::warn!(%error, "no media controls");
        }
        Self { updates }
    }

    /// Windows ties its media controls to a window.
    pub fn set_window(&self, handle: isize) {
        self.send(Update::Window(handle));
    }

    fn send(&self, update: Update) {
        // Refused without the thread, which has been said.
        drop(self.updates.send(update));
    }
}

impl MediaPort for SystemMedia {
    fn listen(&self, keys: MediaKeys) {
        self.send(Update::Listen(keys));
    }

    fn show(&self, now: Option<NowPlaying>) {
        self.send(Update::Show(now));
    }
}

/// The controls while something is shown in them.
struct Shown {
    controls: MediaControls,
    last: Option<NowPlaying>,
}

fn run(inbox: &Receiver<Update>, episode_text: &dyn Fn() -> Option<String>) {
    let mut keys = None;
    let mut window = None;
    let mut shown: Option<Shown> = None;
    // Once they have failed, they are not tried again: what was missing does not come.
    let mut failed = false;
    for update in inbox {
        let now = match update {
            Update::Listen(listener) => {
                keys = Some(listener);
                continue;
            }
            Update::Window(handle) => {
                window = Some(handle);
                continue;
            }
            Update::Show(now) => now,
        };
        // Dropping them takes Moonreel out of the system's list.
        let Some(now) = now else {
            shown = None;
            continue;
        };
        if failed {
            continue;
        }
        let published = match &mut shown {
            Some(shown) => publish(shown, now, episode_text),
            None => open(keys.clone(), window).and_then(|controls| {
                let controls = Shown {
                    controls,
                    last: None,
                };
                publish(shown.insert(controls), now, episode_text)
            }),
        };
        if let Err(why) = published {
            tracing::info!(why, "no media controls, playback goes on without them");
            shown = None;
            failed = true;
        }
    }
}

fn open(keys: Option<MediaKeys>, window: Option<isize>) -> Result<MediaControls, String> {
    // Without a session bus, souvlaki panics in a thread of its own instead of saying so.
    #[cfg(all(unix, not(target_os = "macos")))]
    // Its error names the bus's socket, a path that is not for the log.
    drop(zbus::blocking::Connection::session().map_err(|_| "there is no session bus to reach")?);

    // Without a window, souvlaki panics on Windows.
    if cfg!(windows) && window.is_none() {
        return Err("there is no window to tie them to".into());
    }
    // One name for each process: a name that is taken panics too.
    let name = format!("moonreel.instance{}", std::process::id());
    let config = PlatformConfig {
        dbus_name: &name,
        display_name: "Moonreel",
        hwnd: window.map(|handle| handle as *mut c_void),
    };
    let mut controls = MediaControls::new(config).map_err(|error| format!("{error:?}"))?;
    controls
        .attach(move |event| {
            if let (Some(keys), Some(key)) = (&keys, key_of(&event)) {
                keys(key);
            }
        })
        .map_err(|error| format!("{error:?}"))?;
    Ok(controls)
}

/// Says what has changed since the last time.
fn publish(
    shown: &mut Shown,
    now: NowPlaying,
    episode_text: &dyn Fn() -> Option<String>,
) -> Result<(), String> {
    let last = shown.last.as_ref();
    if last == Some(&now) {
        return Ok(());
    }
    let is_new = last.is_none_or(|last| {
        (&last.title, &last.episode, &last.cover, last.duration)
            != (&now.title, &now.episode, &now.cover, now.duration)
    });
    if is_new {
        let episode = episode_text()
            .map(|text| host_text::fill(&text, &[("episode", now.episode.0.as_str())]));
        let cover = now.cover.as_deref().and_then(address_of);
        let metadata = MediaMetadata {
            title: Some(&now.title),
            artist: episode.as_deref(),
            album: None,
            cover_url: cover.as_deref(),
            duration: now.duration.and_then(length),
        };
        shown
            .controls
            .set_metadata(metadata)
            .map_err(|error| format!("{error:?}"))?;
    }
    let progress = length(now.position).map(MediaPosition);
    let playback = if now.playing {
        MediaPlayback::Playing { progress }
    } else {
        MediaPlayback::Paused { progress }
    };
    shown
        .controls
        .set_playback(playback)
        .map_err(|error| format!("{error:?}"))?;
    // Only MPRIS has a volume of the player's own.
    #[cfg(all(unix, not(target_os = "macos")))]
    if last.is_none_or(|last| last.volume != now.volume) {
        shown
            .controls
            .set_volume(f64::from(now.volume) / 100.0)
            .map_err(|error| format!("{error:?}"))?;
    }
    shown.last = Some(now);
    Ok(())
}

/// Nothing for a number that is no length of time.
fn length(seconds: f64) -> Option<Duration> {
    // Not `min`, which would take the limit for a number that is none.
    let capped = if seconds > LONGEST { LONGEST } else { seconds };
    Duration::try_from_secs_f64(capped).ok()
}

/// How souvlaki takes a picture's file.
fn address_of(file: &Path) -> Option<String> {
    // Its Windows half takes what follows the scheme as a path.
    if cfg!(windows) {
        return Some(format!("file://{}", file.display()));
    }
    url::Url::from_file_path(file).ok().map(String::from)
}

/// What Moonreel does nothing for, such as a request to quit, is None.
fn key_of(event: &MediaControlEvent) -> Option<MediaKey> {
    let signed = |direction: SeekDirection, by: Duration| match direction {
        SeekDirection::Forward => by.as_secs_f64(),
        SeekDirection::Backward => -by.as_secs_f64(),
    };
    Some(match *event {
        MediaControlEvent::Play => MediaKey::Play,
        MediaControlEvent::Pause => MediaKey::Pause,
        MediaControlEvent::Toggle => MediaKey::Toggle,
        MediaControlEvent::Next => MediaKey::Next,
        MediaControlEvent::Previous => MediaKey::Previous,
        MediaControlEvent::Stop => MediaKey::Stop,
        MediaControlEvent::Seek(SeekDirection::Forward) => MediaKey::SeekForward,
        MediaControlEvent::Seek(SeekDirection::Backward) => MediaKey::SeekBack,
        MediaControlEvent::SeekBy(direction, by) => MediaKey::SeekBy(signed(direction, by)),
        MediaControlEvent::SetPosition(MediaPosition(to)) => MediaKey::SeekTo(to.as_secs_f64()),
        // Not negative and at most a hundred.
        #[expect(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        MediaControlEvent::SetVolume(volume) => {
            MediaKey::Volume((volume.clamp(0.0, 1.0) * 100.0).round() as u8)
        }
        _ => return None,
    })
}
