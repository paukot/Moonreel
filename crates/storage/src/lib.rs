// SPDX-License-Identifier: GPL-3.0-or-later

//! The one SQLite database: opening, migrations and typed access
//! (docs/07-data-and-storage.md).

mod database;
mod error;
mod migrate;
pub mod settings;

pub use database::Database;
pub use error::StorageError;

#[cfg(test)]
#[path = "migrate_test.rs"]
mod migrate_test;
