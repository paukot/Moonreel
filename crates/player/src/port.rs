// SPDX-License-Identifier: GPL-3.0-or-later

//! What a player has to offer a session. Each back end implements it, and a test its own.

use async_trait::async_trait;
use moonreel_common::ids::StreamLink;
use moonreel_storage::SegmentKind;
use moonreel_storage::settings::Backend;
use tokio::sync::mpsc;

use crate::progress::LocalFile;
use crate::segments::SkipSegment;
use crate::types::{
    BackendInfo, Capabilities, ChapterInfo, MediaStats, NextOffer, TrackInfo, VideoRect,
};

/// Why a back end did not start or did not do what it was asked. English, for the log.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct PortError(pub String);

/// The events of one load. They end with it: a new load has its own, so what is still under way
/// from the last file cannot be taken for the new one's.
pub type PortEvents = mpsc::UnboundedReceiver<PortEvent>;

#[async_trait]
pub trait PlayerPort: Send + Sync {
    fn backend(&self) -> Backend;

    fn capabilities(&self) -> Capabilities;

    /// Whether the user can pick it. Their own command cannot be picked while it is empty.
    fn is_listed(&self) -> bool {
        true
    }

    /// Whether it could play here. Starts nothing but a version check.
    async fn info(&self) -> BackendInfo;

    /// Starts the player, or takes the one that runs, and hands it the file, which replaces the
    /// one that plays. Whether the file can be played is told by the events. An error means
    /// that the player is not there or does not start, and that nothing of it is left running.
    ///
    /// The caller may drop this at any point, and calls [`PlayerPort::stop`] then.
    async fn load(&self, media: Media) -> Result<PortEvents, PortError>;

    /// The outcome shows in the events. It must not wait for the stream.
    async fn command(&self, command: PortCommand) -> Result<(), PortError>;

    /// No other file follows: the player goes away, or out of sight. No event follows either.
    /// Does nothing when the player does not run.
    async fn stop(&self);

    /// The app ends, and with it a player that Moonreel controls. One that it has only started
    /// stays.
    async fn quit(&self);
}

/// A file and how to play it.
#[derive(Clone, PartialEq)]
pub struct Media {
    /// For the player's window. Not translated.
    pub title: String,
    /// The show's title and the episode's number on their own, for the user's own command.
    pub show: String,
    pub episode: String,
    /// An address, or the path of a downloaded file.
    pub url: String,
    /// It is a downloaded file, and so is what `subtitle_url` names. A player must not look for
    /// more of them: it would take those of other episodes, whose names begin alike.
    pub is_file: bool,
    pub referer: Option<String>,
    pub origin: Option<String>,
    pub hls: bool,
    pub audio_url: Option<String>,
    pub subtitle_url: Option<String>,
    /// Additional sidecar subtitle files beside a local video.
    pub extra_subtitles: Vec<String>,
    /// In seconds. Zero is the beginning.
    pub start: f64,
    pub paused: bool,
    pub volume: u8,
    pub muted: bool,
    pub speed: f64,
    pub subtitles_visible: bool,
    pub subtitle_scale: f64,
}

impl Media {
    /// `link` at the beginning, with nothing changed about how it plays.
    pub fn of(title: String, link: &StreamLink) -> Self {
        Self {
            show: title.clone(),
            episode: String::new(),
            title,
            url: link.url.clone(),
            is_file: false,
            referer: link.referer.clone(),
            origin: link.origin.clone(),
            hls: link.hls,
            audio_url: link.audio_url.clone(),
            subtitle_url: link.subtitle_url.clone(),
            extra_subtitles: Vec::new(),
            start: 0.0,
            paused: false,
            volume: 100,
            muted: false,
            speed: 1.0,
            subtitles_visible: true,
            subtitle_scale: 1.0,
        }
    }

    /// The same for a downloaded file.
    pub fn of_file(title: String, file: &LocalFile) -> Self {
        let link = StreamLink {
            quality: file.quality.clone(),
            server: String::new(),
            url: file.path.clone(),
            referer: None,
            origin: None,
            hls: false,
            audio_url: None,
            subtitle_url: file.sidecar.clone(),
        };
        Self {
            is_file: true,
            extra_subtitles: file.extra_sidecars.clone(),
            ..Self::of(title, &link)
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PortCommand {
    Pause(bool),
    SeekTo(f64),
    SeekBy(f64),
    Volume(u8),
    Muted(bool),
    Speed(f64),
    SubtitlesVisible(bool),
    SubtitleDelay(f64),
    SubtitleScale(f64),
    AudioDelay(f64),
    /// Shows the countdown to the next episode, with a way to cancel it. None takes it away.
    Countdown(Option<NextOffer>),
    /// Says that a segment can be skipped, with a way to do it. None takes that back.
    SkipOffer(Option<SegmentKind>),
    /// Marks the segments of the file that plays where the player shows its length.
    Chapters(Vec<SkipSegment>),
    /// Stops the file. Another one follows, so the player stays.
    Unload,
    /// Embedded back end only: toggles the 320x180 corner mini-player geometry.
    SetMiniPlayer(bool),
    /// Embedded back end only: positions the video surface inside a bounded DOM rect, or full-window if None.
    SetVideoRect(Option<VideoRect>),
    SetAudioTrack(Option<i64>),
    SetSubtitleTrack(Option<i64>),
    FrameStep,
    FrameBackStep,
    SetLoopFile(bool),
    AbLoop,
    SetAspectRatio(String),
    SetVideoZoom(f64),
    SetVideoRotate(i64),
    SetDeinterlace(bool),
    SetHardwareDecoding(bool),
    Screenshot,
    RefreshStats,
    AddSubtitleFile(String),
}

#[derive(Debug, Clone, PartialEq)]
pub enum PortEvent {
    /// The player cannot be controlled: it was started and is only waited for. Comes before
    /// `Loaded`, and of what follows only `Closed` matters.
    LaunchOnly,
    /// The file plays, or would if it were not paused. A launch-only player says so once it
    /// runs.
    Loaded,
    /// How far playing has got. While a jump is under way, where it is going.
    Position(f64),
    Duration(f64),
    BufferedUntil(f64),
    Paused(bool),
    Buffering(bool),
    Volume(u8),
    Muted(bool),
    Speed(f64),
    SubtitlesVisible(bool),
    TracksChanged(Vec<TrackInfo>),
    ChaptersChanged(Vec<ChapterInfo>),
    StatsUpdated(MediaStats),
    AudioDelay(f64),
    SubtitleDelay(f64),
    SubtitleScale(f64),
    LoopFile(bool),
    Deinterlace(bool),
    AspectRatio(String),
    VideoZoom(f64),
    VideoRotate(i64),
    HwdecActive(bool),
    ScreenshotSaved(String),
    /// A jump has begun, whoever asked for it.
    Seeking,
    /// A jump has ended, here.
    Seeked(f64),
    EndOfFile,
    /// The file could not be loaded, or broke off.
    Failed(String),
    /// The user has pressed the key for it in the player's own window.
    NextPressed,
    CancelNextPressed,
    SkipPressed,
    /// The player still runs, but cannot be reached. Only `Closed` follows.
    ControlLost,
    /// The player has ended. So has the session when the events end without it.
    Closed,
}
