// SPDX-License-Identifier: GPL-3.0-or-later

//! The two programs that download: their arguments, their environment, and how they are watched
//! (docs/06-downloads.md, Running a job).

pub mod env;
pub mod ffmpeg;
mod watch;
pub mod ytdlp;

pub(crate) use watch::{Cause, Seen, Watched, watch};
