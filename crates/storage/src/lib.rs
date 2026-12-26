// SPDX-License-Identifier: GPL-3.0-or-later

//! The one SQLite database: opening, migrations and typed access
//! (docs/07-data-and-storage.md).

mod database;
mod error;
mod migrate;
mod packs;
mod progress;
pub mod settings;
mod sources;

pub use database::Database;
pub use error::StorageError;
pub use packs::{HealthRow, PackRow};
pub use progress::{EpisodeProgress, HistoryEvent, Position};
pub use sources::StoredSource;

#[cfg(test)]
#[path = "migrate_test.rs"]
mod migrate_test;
