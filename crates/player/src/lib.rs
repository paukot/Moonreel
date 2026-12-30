// SPDX-License-Identifier: GPL-3.0-or-later

//! Plays episodes: the playback session, its rules and what a player has to offer it
//! (docs/05-player.md).

pub mod args;
pub mod embedded;
mod error;
mod extras;
pub mod launch_only;
pub mod media_controls;
pub mod mpv;
pub mod port;
mod progress;
pub mod rules;
pub mod segments;
mod session;
mod types;

pub use error::PlayerError;
pub use extras::ShowExtras;
pub use progress::{LocalFile, Progress, SessionStore, Sitting};
pub use session::{Player, PlayerParts};
pub use types::{
    BackendInfo, Capabilities, ChapterInfo, Ending, EpisodeRange, NextOffer, PlaybackRequest,
    PlayerCommand, PlayerEvent, PlayerSnapshot, PlayerState, QueueEntry, QueueItem, SleepTimer,
    StartAt, TrackInfo, Unavailable, VideoRect, backend_name,
};
