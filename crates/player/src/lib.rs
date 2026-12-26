// SPDX-License-Identifier: GPL-3.0-or-later

//! Plays episodes: the playback session, its rules and what a player has to offer it
//! (docs/05-player.md).

pub mod args;
mod error;
pub mod mpv;
pub mod port;
mod progress;
pub mod rules;
mod session;
mod types;

pub use error::PlayerError;
pub use progress::{Progress, SessionStore, Sitting};
pub use session::{Player, PlayerParts};
pub use types::{
    BackendInfo, Capabilities, NextOffer, PlaybackRequest, PlayerCommand, PlayerEvent,
    PlayerSnapshot, PlayerState, StartAt, Unavailable, backend_name,
};
