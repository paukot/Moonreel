// SPDX-License-Identifier: GPL-3.0-or-later

//! AniList as the catalog (docs/08-metadata-and-trackers.md).

mod client;
mod limiter;
mod model;
mod queries;

pub use client::{AnilistClient, DiscoverQuery, DiscoverShows, HomeShows, ShowsById};
pub use limiter::{Limiter, Priority};
pub(crate) use queries::{PAGE, TITLES_AT_ONCE};

/// Where AniList answers.
pub const ENDPOINT: &str = "https://graphql.anilist.co";
