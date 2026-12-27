// SPDX-License-Identifier: GPL-3.0-or-later

//! What the host tells the page without being asked (docs/03-architecture.md, Events). A
//! module raises an event and the host forwards it.

use moonreel_common::ids::AnilistId;
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tokio::sync::watch;
use ts_rs::TS;

use crate::engine::forward;

/// Carries a `Toast`. `npm run gen:commands` hands the name to the page.
pub const TOAST_EVENT: &str = "moonreel://notify/toast";

/// Carries an `EngineStatus`, whenever the pack or its mode changes, and after each operation.
pub const ENGINE_STATUS_EVENT: &str = "moonreel://engine/status";

/// Carries nothing: `engine_packs` would answer something else now.
pub const ENGINE_PACKS_EVENT: &str = "moonreel://engine/packs";

/// Carries a [`HealthBanner`], and null when the banner is no longer due.
pub const HEALTH_BANNER_EVENT: &str = "moonreel://engine/health-banner";

/// Carries a `PlayerSnapshot`, at any change and at most once a second for a new position.
pub const PLAYER_STATE_EVENT: &str = "moonreel://player/state";

/// Carries a `NextOffer`, when the countdown to the next episode starts.
pub const NEXT_OFFER_EVENT: &str = "moonreel://player/next-offer";

/// Carries a `SkipSegment`, when playing comes into one that can be skipped.
pub const SKIP_OFFER_EVENT: &str = "moonreel://player/skip-offer";

/// Carries a [`LibraryChanged`].
pub const LIBRARY_CHANGED_EVENT: &str = "moonreel://library/changed";

/// Carries a `CloseRequest`, when the window was asked to close and is still there.
pub const CLOSE_REQUESTED_EVENT: &str = "moonreel://app/close-requested";

/// Carries a [`Destination`], when a click in the tray or on a notification asks for a screen.
pub const NAVIGATE_EVENT: &str = "moonreel://app/navigate";

/// Carries a `DownloadChanged`, at most twice a second for each job.
pub const DOWNLOADS_CHANGED_EVENT: &str = "moonreel://downloads/changed";

/// Carries a `QueueSummary`, when a job is added, moved or gone or changes its state.
pub const DOWNLOADS_QUEUE_EVENT: &str = "moonreel://downloads/queue";

/// Carries a [`ConnectionState`], after each request that says whether there is a connection.
pub const CONNECTION_EVENT: &str = "moonreel://app/connection";

/// Carries an `UpdateAvailable`, when a newer engine waits for the user.
pub const UPDATE_AVAILABLE_EVENT: &str = "moonreel://updates/available";

/// Carries an `AppUpdate`, whenever something else is known of a newer Moonreel or of its
/// installation.
pub const APP_UPDATE_EVENT: &str = "moonreel://updates/app";

/// Carries every message of the project that counts now, when a new list changes them.
pub const MESSAGES_EVENT: &str = "moonreel://updates/messages";

/// Carries a `SetupProgress`, while a tool is installed. The last one says how it ended.
pub const SETUP_PROGRESS_EVENT: &str = "moonreel://setup/progress";

/// A screen the host asks the page for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum Destination {
    Downloads,
}

/// Whom requests are made to. Each is reached, or not, on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum Service {
    Source,
    Anilist,
}

/// Whether the last request to a service got there. The page shows the offline banner from it:
/// real requests, not a flag of the operating system.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct ConnectionState {
    pub service: Service,
    pub online: bool,
}

/// Hands every report of a module to the page.
pub(crate) fn forward_connection(
    app: &AppHandle,
    service: Service,
    reports: watch::Receiver<bool>,
) {
    let app = app.clone();
    tauri::async_runtime::spawn(forward(reports, move |online| {
        let state = ConnectionState {
            service,
            online: *online,
        };
        // An event that cannot be sent has no page to reach.
        let _ = app.emit(CONNECTION_EVENT, state);
    }));
}

/// What is stored about a show has changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct LibraryChanged {
    /// None when it is of many shows at once, as after an import.
    pub anilist_id: Option<AnilistId>,
}

/// Tells the page to read again what is stored about a show, or with None about all of them.
pub(crate) fn library_changed(app: &AppHandle, anilist_id: impl Into<Option<AnilistId>>) {
    let anilist_id = anilist_id.into();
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
