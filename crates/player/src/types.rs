// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::error::CommandError;
use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode, QualityPref};
use moonreel_common::toast::Toast;
use moonreel_engine::WantedShow;
use moonreel_storage::settings::Backend;

#[derive(Debug, Clone, PartialEq)]
pub struct PlaybackRequest {
    pub show: WantedShow,
    /// The title to display.
    pub title: String,
    pub episode: EpisodeNumber,
    pub mode: Mode,
    pub quality: QualityPref,
    pub start: StartAt,
    /// From "Play with…". Otherwise the setting decides.
    pub backend: Option<Backend>,
}

/// The page has asked the user already, where the settings want that.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum StartAt {
    /// Where the last sitting ended, if that is worth it ([`crate::rules::resume_at`]).
    Resume,
    Beginning,
    Seconds(f64),
}

#[derive(Debug, Clone, PartialEq)]
pub enum PlayerCommand {
    Pause,
    Resume,
    TogglePause,
    SeekTo(f64),
    SeekBy(f64),
    SetVolume(u8),
    SetMuted(bool),
    SetSpeed(f64),
    SetSubtitlesVisible(bool),
    SetSubtitleDelay(f64),
    SetSubtitleScale(f64),
    SetAudioDelay(f64),
    SetQuality(QualityPref),
    Next,
    Previous,
    Replay,
    PlayEpisode(EpisodeNumber),
    CancelAutoNext,
    Stop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayerState {
    Idle,
    Resolving,
    Loading,
    Playing,
    Paused,
    Buffering,
    /// The episode is over and the next one is on offer.
    Ended,
    Error,
}

/// What the page may offer for a back end. A launch-only one has none of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Capabilities {
    pub control: bool,
    pub position: bool,
    pub seek: bool,
    pub volume: bool,
    pub speed: bool,
    pub subtitles: bool,
    pub quality_switch: bool,
    pub overlay_ui: bool,
    pub mini_player: bool,
}

/// The session as the page sees it. The last one stays, as `Idle` or `Error`, until another
/// starts.
#[derive(Debug, Clone, PartialEq)]
pub struct PlayerSnapshot {
    /// The same from one `play` to the next, also when the episode changes.
    pub session_id: u64,
    pub backend: Backend,
    pub capabilities: Capabilities,
    pub state: PlayerState,
    /// None until the first resolve of an unmatched show has named it.
    pub anilist_id: Option<AnilistId>,
    pub title: String,
    pub episode: EpisodeNumber,
    pub mode: Mode,
    pub is_local_file: bool,
    pub position: f64,
    pub duration: Option<f64>,
    pub buffered_until: Option<f64>,
    pub paused: bool,
    pub volume: u8,
    pub muted: bool,
    pub speed: f64,
    pub subtitles_available: bool,
    pub subtitles_visible: bool,
    /// Empty until a link is chosen.
    pub quality: String,
    pub qualities: Vec<String>,
    pub quality_fallback: bool,
    pub has_next: bool,
    pub has_previous: bool,
    /// Why the session ended. With another state than `Error`: what does not work any more.
    pub error: Option<CommandError>,
}

/// The countdown to the next episode has started.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NextOffer {
    pub episode: EpisodeNumber,
    pub seconds: u8,
}

/// What a session tells besides its snapshots.
#[derive(Debug, Clone, PartialEq)]
pub enum PlayerEvent {
    NextOffer(NextOffer),
    /// Stored progress has changed. Not raised for the position saved every few seconds.
    LibraryChanged(AnilistId),
    Toast(Toast),
}

/// As settings, errors and the history name it.
pub fn backend_name(backend: Backend) -> &'static str {
    match backend {
        Backend::Embedded => "embedded",
        Backend::Mpv => "mpv",
        Backend::Iina => "iina",
        Backend::Vlc => "vlc",
        Backend::Syncplay => "syncplay",
        Backend::Custom => "custom",
    }
}
