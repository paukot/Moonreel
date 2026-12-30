// SPDX-License-Identifier: GPL-3.0-or-later

//! What the host tells the page without being asked (docs/03-architecture.md, Events). A
//! module raises an event and the host forwards it.

use moonreel_common::error::CommandError;
use moonreel_common::ids::AnilistId;
use moonreel_storage::{Marked, TrackerKind};
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tokio::sync::watch;
use ts_rs::TS;

/// Carries a `Toast`. `npm run gen:commands` hands the name to the page.
pub const TOAST_EVENT: &str = "moonreel://notify/toast";

/// Carries a `PlayerSnapshot`, at any change and at most once a second for a new position.
pub const PLAYER_STATE_EVENT: &str = "moonreel://player/state";

/// Carries a `NextOffer`, when the countdown to the next episode starts.
pub const NEXT_OFFER_EVENT: &str = "moonreel://player/next-offer";

/// Carries a `SkipSegment`, when playing comes into one that can be skipped.
pub const SKIP_OFFER_EVENT: &str = "moonreel://player/skip-offer";

/// Carries a [`LibraryChanged`].
pub const LIBRARY_CHANGED_EVENT: &str = "moonreel://library/changed";

/// Carries a `ScanProgress`, while local library folders are being scanned and matched.
pub const LIBRARY_SCAN_PROGRESS_EVENT: &str = "moonreel://library/scan-progress";

/// Carries a [`ConnectionState`], after each request that says whether there is a connection.
pub const CONNECTION_EVENT: &str = "moonreel://app/connection";

/// Carries an `AppUpdate`, whenever something else is known of a newer Moonreel or of its
/// installation.
pub const APP_UPDATE_EVENT: &str = "moonreel://updates/app";

/// Carries a `TrackerSync`: how a sync gets on, or that something else waits for a tracker.
pub const TRACKER_SYNC_EVENT: &str = "moonreel://trackers/sync";

/// Carries a `TrackerConflict`, when a sync finds a show that the user has to decide about.
pub const TRACKER_CONFLICT_EVENT: &str = "moonreel://trackers/conflict";

/// Carries a [`NotificationsChanged`], when one came, went or was read.
pub const NOTIFICATIONS_CHANGED_EVENT: &str = "moonreel://notifications/changed";

/// Carries a [`GamepadEvent`], when a gamepad button or stick direction fires.
pub const GAMEPAD_EVENT: &str = "moonreel://input/gamepad";

/// Carries an [`AuthCallback`], when the browser came back from a sign-in.
pub const AUTH_CALLBACK_EVENT: &str = "moonreel://auth/callback";

/// Forwards every change of a watch channel until the channel closes.
pub(crate) async fn forward<T: Clone + Send + Sync + 'static>(
    mut channel: watch::Receiver<T>,
    mut send: impl FnMut(&T) + Send + 'static,
) {
    while channel.changed().await.is_ok() {
        let value = channel.borrow_and_update().clone();
        send(&value);
    }
}

/// Whom requests are made to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum Service {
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
    /// None when it is of many shows at once, as after an import or a library scan.
    pub anilist_id: Option<AnilistId>,
    /// Its last episode was watched just now, and the show is completed.
    pub finished: bool,
}

/// Tells the page to read again what is stored about a show, or with None about all of them.
pub(crate) fn library_changed(app: &AppHandle, anilist_id: impl Into<Option<AnilistId>>) {
    let anilist_id = anilist_id.into();
    // An event that cannot be sent has no page to reach.
    let _ = app.emit(
        LIBRARY_CHANGED_EVENT,
        LibraryChanged {
            anilist_id,
            finished: false,
        },
    );
}

/// The same after an episode was marked, which may have been the last one.
pub(crate) fn episodes_marked(app: &AppHandle, anilist_id: AnilistId, marked: Marked) {
    if marked.changed {
        let changed = LibraryChanged {
            anilist_id: Some(anilist_id),
            finished: marked.finished,
        };
        let _ = app.emit(LIBRARY_CHANGED_EVENT, changed);
    }
}

/// The list behind the bell is another one now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct NotificationsChanged {
    pub unread: u32,
}

/// A logical gamepad action using Xbox button names (docs/14-i18n-and-accessibility.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum GamepadAction {
    Up,
    Down,
    Left,
    Right,
    A,
    B,
    X,
    Y,
    Lb,
    Rb,
    Lt,
    Rt,
    Start,
    Select,
    LeftStickClick,
    ScrollUp,
    ScrollDown,
}

/// Whose names are on the buttons of a controller.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum GamepadMake {
    Xbox,
    Playstation,
    Nintendo,
    Steamdeck,
}

/// Payload of [`GAMEPAD_EVENT`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct GamepadEvent {
    pub action: GamepadAction,
    pub make: GamepadMake,
    pub pressed: bool,
    pub repeat: bool,
}

/// What an answer from the browser came to.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct AuthCallback {
    pub tracker: TrackerKind,
    /// None when the account is signed in.
    pub error: Option<CommandError>,
}
