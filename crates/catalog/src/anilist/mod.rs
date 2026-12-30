// SPDX-License-Identifier: GPL-3.0-or-later

//! AniList as the catalog (docs/08-metadata-and-trackers.md).

mod client;
mod discover;
mod limiter;
mod lists;
mod model;
mod people;
mod queries;

pub use client::{AnilistClient, ShowsById};
pub use discover::{DiscoverQuery, DiscoverShows, Filters, ShowSet, TagFilter};
pub use limiter::{Limiter, Priority};
pub use lists::{LISTS_AT_ONCE, ListQuery, ListedShow};
pub use people::{
    CharacterInfo, CharacterRole, Person, PersonRef, StaffInfo, StaffWork, StudioInfo, StudioRef,
    Voice, VoiceRole, VoicedCharacter, WorksSort,
};
pub(crate) use queries::PAGE;

/// Where AniList answers.
pub const ENDPOINT: &str = "https://graphql.anilist.co";
