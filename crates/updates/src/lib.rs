// SPDX-License-Identifier: GPL-3.0-or-later

//! Whether there is a newer version of the app, and how an AppImage replaces itself
//! (docs/12-updates.md).

mod app;
mod error;
pub mod fetch;
mod image;
#[cfg(feature = "test-support")]
pub mod testing;

pub use app::{
    AppChangeKind, AppChanges, AppChangesSection, AppInstall, AppOffer, AppPlaces, AppUpdate,
    AppUpdateState, AppUpdates, AppUpdatesParts,
};
pub use error::UpdatesError;
pub use image::{AppInstallError, RunningImage};

/// Whether this build is one the project publishes: it is made with `MOONREEL_PUBLISH=1`.
pub fn is_published_build() -> bool {
    option_env!("MOONREEL_PUBLISH") == Some("1")
}
