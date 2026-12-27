// SPDX-License-Identifier: GPL-3.0-or-later

//! The signed engine manifest, verified downloads and the choice between engine packs
//! (docs/12-updates.md).

pub mod download;
mod error;
pub mod fetch;
#[cfg(test)]
mod key_file;
mod manifest;
mod names;
mod packs;
mod script;
mod select;
mod service;
mod status;
#[cfg(feature = "test-support")]
pub mod testing;
mod verify;
mod version;

pub use error::UpdatesError;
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

#[cfg(test)]
#[path = "key_file_test.rs"]
mod key_file_test;
#[cfg(test)]
#[path = "names_test.rs"]
mod names_test;
#[cfg(test)]
#[path = "script_test.rs"]
mod script_test;
#[cfg(test)]
#[path = "select_test.rs"]
mod select_test;
