// SPDX-License-Identifier: GPL-3.0-or-later

//! Where Moonreel's things are on this system, for what works on its files as a whole.

use std::path::PathBuf;

use moonreel_common::paths::AppPaths;
use moonreel_storage::DeleteAll;

#[derive(Debug, Clone)]
pub struct Folders {
    pub paths: AppPaths,
    pub home: Option<PathBuf>,
    /// The bundle identifier.
    pub identifier: String,
}

impl Folders {
    /// The rules of "Delete all data" for these folders.
    pub fn delete_all(&self) -> DeleteAll<'_> {
        DeleteAll {
            paths: &self.paths,
            identifier: &self.identifier,
            home: self.home.as_deref(),
        }
    }
}
