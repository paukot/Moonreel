// SPDX-License-Identifier: GPL-3.0-or-later

//! The core types of docs/03-architecture.md.

use serde::{Deserialize, Deserializer, Serialize, Serializer};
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

/// Written as text everywhere: "best", "worst" or a height such as "1080".
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, TS)]
// It crosses IPC as text.
#[ts(as = "String")]
pub enum QualityPref {
    Best,
    Worst,
    Height(u16),
}

#[derive(Debug, thiserror::Error)]
#[error("not a quality: {0:?}")]
pub struct InvalidQuality(String);

impl TryFrom<String> for QualityPref {
    type Error = InvalidQuality;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        match text.as_str() {
            "best" => Ok(Self::Best),
            "worst" => Ok(Self::Worst),
            height => match height.parse() {
                Ok(height) => Ok(Self::Height(height)),
                Err(_) => Err(InvalidQuality(text)),
            },
        }
    }
}

// By hand, not `#[serde(try_from, into)]`: ts-rs cannot read those and warns on every build.
impl Serialize for QualityPref {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&String::from(*self))
    }
}

impl<'de> Deserialize<'de> for QualityPref {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::try_from(text).map_err(serde::de::Error::custom)
    }
}

impl From<QualityPref> for String {
    fn from(quality: QualityPref) -> Self {
        match quality {
            QualityPref::Best => "best".into(),
            QualityPref::Worst => "worst".into(),
            QualityPref::Height(height) => height.to_string(),
        }
    }
}

/// How the engine addresses a show.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SourceRef {
    /// Changes when upstream switches its source.
    pub provider: String,
    pub kind: SourceRefKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SourceRefKind {
    /// An opaque string the bridge got from a search.
    Bridge { token: String },
    Fallback {
        query: String,
        index: u32,
        /// Empty while it is not known: a search with one result does not give it.
        title: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct SourceShow {
    pub source_ref: SourceRef,
    pub title: String,
    /// Always there in bridge mode.
    pub anilist_id: Option<AnilistId>,
    /// For a show without an AniList ID. Given when the show is stored.
    pub local_id: Option<LocalId>,
    pub mal_id: Option<MalId>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamLink {
    /// As the source writes it: "1080p", "480" or "default".
    pub quality: String,
    pub server: String,
    pub url: String,
    pub referer: Option<String>,
    pub origin: Option<String>,
    pub hls: bool,
    pub audio_url: Option<String>,
    pub subtitle_url: Option<String>,
}
