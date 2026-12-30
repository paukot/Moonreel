// SPDX-License-Identifier: GPL-3.0-or-later

//! The core types of docs/03-architecture.md.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct AnilistId(pub u32);

impl From<u32> for AnilistId {
    fn from(id: u32) -> Self {
        Self(id)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct MalId(pub u32);

/// Moonreel's own number for a show whose AniList ID is not known.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct LocalId(pub i64);

/// A show as the page names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum WantedShow {
    Anilist(AnilistId),
    Local(LocalId),
}

impl WantedShow {
    pub fn anilist_id(self) -> Option<AnilistId> {
        match self {
            Self::Anilist(id) => Some(id),
            Self::Local(_) => None,
        }
    }
}

/// Upstream's text ("1", "12", "12.5"). Identity is the text, so it has no `Ord`: order by
/// [`EpisodeNumber::sort_value`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct EpisodeNumber(pub String);

impl EpisodeNumber {
    /// The number to sort by. Text that is not a number sorts last.
    pub fn sort_value(&self) -> f64 {
        self.0
            .trim()
            .parse()
            .ok()
            .filter(|value: &f64| value.is_finite())
            .unwrap_or(f64::MAX)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Sub,
    Dub,
}
