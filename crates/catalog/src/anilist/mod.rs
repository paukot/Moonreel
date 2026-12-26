// SPDX-License-Identifier: GPL-3.0-or-later

//! AniList as the catalog (docs/08-metadata-and-trackers.md).

mod client;
mod limiter;
mod model;
mod queries;

pub use client::{AnilistClient, HomeShows};
pub use limiter::{Limiter, Priority};

/// Where AniList answers.
pub const ENDPOINT: &str = "https://graphql.anilist.co";
