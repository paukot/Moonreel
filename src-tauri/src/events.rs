// SPDX-License-Identifier: GPL-3.0-or-later

//! What the host tells the page without being asked (docs/03-architecture.md, Events). A
//! module raises an event and the host forwards it.

use moonreel_common::ids::AnilistId;
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use ts_rs::TS;

/// Carries a `Toast`. `npm run gen:commands` hands the name to the page.
pub const TOAST_EVENT: &str = "moonreel://notify/toast";

/// Carries an `EngineStatus`, whenever the pack or its mode changes.
pub const ENGINE_STATUS_EVENT: &str = "moonreel://engine/status";

/// Carries a [`HealthBanner`], and null when the banner is no longer due.
pub const HEALTH_BANNER_EVENT: &str = "moonreel://engine/health-banner";

/// Carries a `PlayerSnapshot`, at any change and at most once a second for a new position.
pub const PLAYER_STATE_EVENT: &str = "moonreel://player/state";

/// Carries a `NextOffer`, when the countdown to the next episode starts.
pub const NEXT_OFFER_EVENT: &str = "moonreel://player/next-offer";

/// Carries a [`LibraryChanged`].
pub const LIBRARY_CHANGED_EVENT: &str = "moonreel://library/changed";

/// What is stored about a show has changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct LibraryChanged {
    pub anilist_id: AnilistId,
}

/// Tells the page to read again what is stored about a show.
pub(crate) fn library_changed(app: &AppHandle, anilist_id: AnilistId) {
    // An event that cannot be sent has no page to reach.
    let _ = app.emit(LIBRARY_CHANGED_EVENT, LibraryChanged { anilist_id });
}

/// A banner about the engine: a code the page translates, never text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct HealthBanner {
    pub level: BannerLevel,
    pub code: String,
}

/// The banner variants of DESIGN.md.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum BannerLevel {
    Info,
    Warning,
    Blocking,
}
