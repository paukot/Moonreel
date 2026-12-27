// SPDX-License-Identifier: GPL-3.0-or-later

//! The signed engine manifest, verified downloads and the choice between engine packs
//! (docs/12-updates.md), and whether there is a newer version of the app itself.

mod app;
pub mod download;
mod error;
pub mod fetch;
mod image;
#[cfg(test)]
mod key_file;
mod manifest;
mod packs;
mod script;
mod select;
mod service;
mod status;
#[cfg(feature = "test-support")]
pub mod testing;
mod verify;
mod version;

pub use app::{
    AppChangeKind, AppChanges, AppChangesSection, AppInstall, AppOffer, AppPlaces, AppUpdate,
    AppUpdateState, AppUpdates, AppUpdatesParts,
};
pub use error::UpdatesError;
pub use image::{AppInstallError, RunningImage};
pub use manifest::{
    AppRange, Archive, BridgeEntry, EntryState, Manifest, Message, MessageLevel, PackEntry,
    Program, ToolEntry, read_time,
};
pub use script::UPSTREAM;
pub use select::{Asked, Bundled};
pub use service::{
    Change, Changes, Engine, ListState, PLACES, Stopped, Tested, Testing, Updates, UpdatesParts,
    UserAct, lowest_sequence,
};
pub use status::{EnginePack, EnginePacks, Fetched, NeedsApp, PackOffer, PackState};
pub use verify::{Keys, SignedBy, SignedList};
pub use version::AppVersion;

/// Whether this build is one the project publishes: it is made with `MOONREEL_PUBLISH=1`.
pub fn is_published_build() -> bool {
    option_env!("MOONREEL_PUBLISH") == Some("1")
}

#[cfg(test)]
#[path = "key_file_test.rs"]
mod key_file_test;
#[cfg(test)]
#[path = "script_test.rs"]
mod script_test;
#[cfg(test)]
#[path = "select_test.rs"]
mod select_test;
