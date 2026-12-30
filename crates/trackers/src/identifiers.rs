// SPDX-License-Identifier: GPL-3.0-or-later

//! The clients that Moonreel itself is registered as (docs/08-metadata-and-trackers.md, Client
//! identifiers). An empty one is not registered, and only a client of the user's own works then.

use moonreel_storage::TrackerKind;

/// AniList's identifiers are public: they stand in the address of every sign-in. This one comes
/// back to `moonreel://auth/anilist`.
const ANILIST: &str = "";
/// Comes back to AniList's page that shows the token to copy.
const ANILIST_PASTE: &str = "";

#[derive(Debug, Clone, Copy, Default)]
pub struct Identifiers {
    pub anilist: Option<&'static str>,
    pub anilist_paste: Option<&'static str>,
    /// Never in the repository.
    pub mal: Option<&'static str>,
}

impl Identifiers {
    /// Those of this build.
    pub fn built_in() -> Self {
        let registered = |id: &'static str| Some(id.trim()).filter(|id| !id.is_empty());
        Self {
            anilist: registered(ANILIST),
            anilist_paste: registered(ANILIST_PASTE),
            mal: option_env!("MOONREEL_MAL_CLIENT_ID").and_then(registered),
        }
    }

    pub fn of(&self, tracker: TrackerKind) -> Option<&'static str> {
        match tracker {
            TrackerKind::Anilist => self.anilist,
            TrackerKind::Mal => self.mal,
        }
    }
}
