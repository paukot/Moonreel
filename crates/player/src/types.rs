// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::error::CommandError;
use moonreel_common::ids::{AnilistId, EpisodeNumber, Mode, QualityPref, WantedShow};
use moonreel_common::toast::Toast;
use moonreel_storage::settings::Backend;
use serde::{Deserialize, Serialize};
use tokio::time::Instant;
use ts_rs::TS;

use crate::segments::SkipSegment;

#[derive(Debug, Clone, PartialEq, Deserialize, TS)]
#[ts(export)]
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
    /// The episodes of a range to play one after the other, `episode` among them. Empty
    /// without a range.
    #[serde(default)]
    pub queue: Vec<EpisodeNumber>,
    /// Optional exact `local_files.id` to play (used for alternate episode cuts/variants,
    /// playable extras, and direct playback of unmatched local files).
    #[serde(default)]
    #[ts(optional)]
    pub file_id: Option<i64>,
}

/// An episode that waits to be played in this session, of whatever show.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct QueueItem {
    pub show: WantedShow,
    /// The show's title to display.
    pub title: String,
    pub episode: EpisodeNumber,
    pub mode: Mode,
    /// The exact `local_files.id`, as in [`PlaybackRequest`].
    #[serde(default)]
    pub file_id: Option<i64>,
}

/// A place in the queue. The same episode can wait twice, so each has a number of its own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct QueueEntry {
    pub id: u32,
    pub item: QueueItem,
}

/// When the session is to end by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum SleepTimer {
    /// With the episode that plays.
    Episode,
    /// In so many minutes. Of a timer that runs: those that are left, rounded up.
    Minutes(u16),
}

/// How a session that nobody stopped has ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum Ending {
    /// The episode was played to its end, and nothing follows by itself.
    Finished,
    /// The time of the sleep timer ran out.
    Asleep,
}

/// The range of episodes a session plays.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct EpisodeRange {
    pub first: EpisodeNumber,
    pub last: EpisodeNumber,
}

/// The page has asked the user already, where the settings want that.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum StartAt {
    /// Where the last sitting ended, if that is worth it ([`crate::rules::resume_at`]).
    Resume,
    Beginning,
    Seconds(f64),
}

/// Pixel rectangle of the embedded video stage inside the app window.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct VideoRect {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

/// An audio, video, or subtitle track reported by the embedded player.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct TrackInfo {
    pub id: i64,
    /// `"video"`, `"audio"`, or `"sub"`.
    pub kind: String,
    pub title: Option<String>,
    pub lang: Option<String>,
    pub codec: Option<String>,
    pub selected: bool,
}

/// A chapter marker embedded in the media file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct ChapterInfo {
    pub index: usize,
    pub title: String,
    pub time: f64,
}

/// Live technical playback metrics reported by the embedded player.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MediaStats {
    pub width: Option<i64>,
    pub height: Option<i64>,
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
    pub fps: Option<f64>,
    pub hwdec: Option<String>,
    pub dropped_frames: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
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
    /// To the end of the segment that is on offer.
    SkipSegment,
    Next,
    Previous,
    Replay,
    PlayEpisode(EpisodeNumber),
    CancelAutoNext,
    /// These come next, before what waits already.
    QueueNext(Vec<QueueItem>),
    /// These come after everything that waits.
    QueueLast(Vec<QueueItem>),
    /// Plays the entry with this ID now.
    QueuePlay(u32),
    QueueRemove(u32),
    QueueClear,
    /// None turns it off.
    SetSleepTimer(Option<SleepTimer>),
    Stop,
    /// The answer to whether the episode was watched, which a player that cannot be controlled
    /// leaves open.
    AnswerWatched(bool),
    /// Embedded back end only: shrinks the video surface to the 320x180 corner tile or expands it.
    SetMiniPlayer(bool),
    /// Embedded back end only: bounds the video surface to a DOM stage rectangle, or `None` for full-window.
    SetVideoRect(Option<VideoRect>),
    /// Embedded back end only: selects an audio track by mpv track id, or `None` to disable audio.
    SetAudioTrack(Option<i64>),
    /// Embedded back end only: selects a subtitle track by mpv track id, or `None` to disable subtitles.
    SetSubtitleTrack(Option<i64>),
    /// Embedded back end only: advances playback by one video frame and pauses.
    FrameStep,
    /// Embedded back end only: steps playback backward by one video frame and pauses.
    FrameBackStep,
    /// Embedded back end only: loops the current file indefinitely when enabled.
    SetLoopFile(bool),
    /// Embedded back end only: cycles mpv's A-B loop points (set A -> set B -> clear).
    AbLoop,
    /// Embedded back end only: overrides aspect ratio (`"-1"` for Auto, `"16:9"`, `"4:3"`, `"21:9"`, `"1:1"`).
    SetAspectRatio(String),
    /// Embedded back end only: sets `video-zoom` (0.0 = default).
    SetVideoZoom(f64),
    /// Embedded back end only: sets `video-rotate` in degrees (0, 90, 180, 270).
    SetVideoRotate(i64),
    /// Embedded back end only: toggles software/hardware deinterlacing.
    SetDeinterlace(bool),
    /// Embedded back end only: toggles hardware video decoding at runtime.
    SetHardwareDecoding(bool),
    /// Embedded back end only: saves a PNG screenshot with subtitles to Pictures/Moonreel.
    Screenshot,
    /// Embedded back end only: re-reads live media stats (fps, dropped frames, hwdec).
    RefreshStats,
    /// Loads an external subtitle file (`.ass`, `.srt`, `.vtt`) into the active player.
    AddSubtitleFile(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, TS)]
#[ts(export)]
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
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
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
    /// What the session asks for, which the user changes while it runs.
    pub quality_wanted: QualityPref,
    /// What another `play` of this episode asks for to go on from here: the start of this one
    /// until the links are there, the position reached after that.
    pub start: StartAt,
    /// The countdown to the next episode, while it runs.
    pub next_offer: Option<NextOffer>,
    /// The player has ended, and the user is asked whether the episode was watched.
    pub asks_if_watched: bool,
    /// What can be skipped in this file, in its order. Known once its length is.
    pub segments: Vec<SkipSegment>,
    /// The one of them that plays and can be skipped now.
    pub skip_offer: Option<SkipSegment>,
    /// When it ends, for the seconds that are left whenever the snapshot is read.
    #[serde(skip)]
    #[ts(skip)]
    pub offer_due: Option<Instant>,
    pub has_next: bool,
    pub has_previous: bool,
    pub range: Option<EpisodeRange>,
    /// What waits, the next one first.
    pub queue: Vec<QueueEntry>,
    pub sleep: Option<SleepTimer>,
    /// Null while the session runs, and after one that was stopped or failed.
    pub ending: Option<Ending>,
    /// Why the session ended. With another state than `Error`: what does not work any more.
    pub error: Option<CommandError>,
    /// Tracks reported by the embedded player (audio, subtitle, video).
    pub tracks: Vec<TrackInfo>,
    /// Chapters embedded in the media file.
    pub chapters: Vec<ChapterInfo>,
    pub audio_delay: f64,
    pub subtitle_delay: f64,
    pub subtitle_scale: f64,
    pub loop_file: bool,
    pub deinterlace: bool,
    pub hwdec_active: bool,
    pub aspect_ratio: String,
    pub video_zoom: f64,
    pub video_rotate: i64,
    pub stats: Option<MediaStats>,
}

impl PlayerSnapshot {
    /// Whether the session goes on without Moonreel's window: its player has one of its own.
    /// While the first player is not there yet, closing the window means to give up.
    pub fn outlives_the_window(&self) -> bool {
        let is_over = matches!(self.state, PlayerState::Idle | PlayerState::Error);
        // An error in a session that goes on is a player that cannot be reached any more.
        !is_over && (self.capabilities.control || self.error.is_some())
    }

    /// Whether the end of the app cuts the session off, also while its first episode is being
    /// opened. A player that was only launched goes on.
    pub fn ends_with_the_app(&self) -> bool {
        matches!(self.state, PlayerState::Resolving | PlayerState::Loading)
            || self.outlives_the_window()
    }
}

/// A back end of this build, and whether it could play here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct BackendInfo {
    pub backend: Backend,
    pub available: bool,
    pub path: Option<String>,
    pub version: Option<String>,
    /// Null when it is available.
    pub reason: Option<Unavailable>,
    /// It can be controlled: without that there is no seek, no next episode and no range.
    pub control: bool,
    /// It is the one a play would use now, as the settings are.
    pub used: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum Unavailable {
    NotInstalled,
    /// `path` and `version` name the copy that was found.
    TooOld,
    /// Embedded `libmpv` or its OpenGL surface failed to initialize.
    InitFailed,
}

/// The countdown to the next episode has started.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct NextOffer {
    pub episode: EpisodeNumber,
    pub seconds: u8,
    /// The entry of the queue it comes from. Null for the next one of the same show.
    pub queued: Option<QueueItem>,
}

/// What a session tells besides its snapshots.
#[derive(Debug, Clone, PartialEq)]
pub enum PlayerEvent {
    NextOffer(NextOffer),
    /// Playback has entered a segment that can be skipped.
    SkipOffer(SkipSegment),
    /// Stored progress has changed. Not raised for the position saved every few seconds.
    LibraryChanged {
        anilist_id: AnilistId,
        /// The show came to its end.
        finished: bool,
    },
    Toast(Toast),
}

/// As settings, errors and the history name it.
pub fn backend_name(backend: Backend) -> &'static str {
    match backend {
        Backend::Embedded => "embedded",
        Backend::Mpv => "mpv",
        Backend::Vlc => "vlc",
        Backend::Syncplay => "syncplay",
        Backend::Custom => "custom",
    }
}
