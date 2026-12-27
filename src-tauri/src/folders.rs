// SPDX-License-Identifier: GPL-3.0-or-later

//! Where Moonreel's things are on this system, for what works on its files as a whole.

use std::path::{Path, PathBuf};

use moonreel_common::error::CommandError;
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

    /// Refuses a place for an export inside a folder that Moonreel uses for its own files.
    pub fn check_export_place(&self, file: &Path) -> Result<(), CommandError> {
        if self.delete_all().holds(file) {
            return Err(CommandError::new("app.export_in_own_folder")
                .with_param("path", file.display().to_string()));
        }
        Ok(())
    }
}
