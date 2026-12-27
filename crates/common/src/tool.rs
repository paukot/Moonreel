// SPDX-License-Identifier: GPL-3.0-or-later

//! What a copy of a tool that Moonreel installed is on disk (docs/11-platforms-and-packaging.md,
//! Managed installs). `tools` makes and removes the copies, and "Delete all" (`storage`)
//! removes them too. Both delete only what is named here: the data folder can be a link to one
//! with other things in it. Everything here blocks.

use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::names::{is_folder_name, is_inner_path};
use crate::paths::entries;

/// What was unpacked, in the folder of a copy.
pub const FILES: &str = "files";
/// Beside it, written only for a copy that was checked and tried.
pub const RECORD: &str = "installed.json";
/// What the record is renamed to when the tool is removed: the folder stays Moonreel's while
/// files of it are left.
const REMOVED: &str = "removed.json";
/// Beside the folders of the tools: copies that are being made.
pub const PARTIAL: &str = ".partial";
/// What the name of the folder begins with in which one is made.
pub const STAGING_PREFIX: &str = "moonreel-";
/// The new copy, in that folder.
pub const STAGED: &str = "new";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Program {
    pub name: String,
    /// Below `files`, with `/`.
    pub path: String,
}

/// `installed.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    pub version: String,
    /// Of the file that was downloaded.
    pub sha256: String,
    pub bin: Vec<Program>,
    /// In Unix seconds. The newest copy is the one in use.
    #[serde(default)]
    pub installed_at: i64,
}

impl Record {
    /// The record of the copy in this folder, if it is one that can be used.
    pub fn read(copy: &Path) -> Option<Self> {
        Self::in_file(copy, RECORD)
    }

    fn in_file(copy: &Path, name: &str) -> Option<Self> {
        let file = copy.join(name);
        if !fs::symlink_metadata(&file).ok()?.is_file() {
            return None;
        }
        let record: Self = serde_json::from_slice(&fs::read(file).ok()?).ok()?;
        let is_inside = |program: &Program| is_inner_path(&program.path);
        let is_whole =
            copy.file_name() == Some(record.version.as_ref()) && record.bin.iter().all(is_inside);
        is_whole.then_some(record)
    }
}

/// The folders in `<tools>/<tool>` that hold a copy Moonreel installed, also one that was
/// removed and left files. A link is none: it would lead out.
pub fn copies(tool: &Path) -> Vec<PathBuf> {
    let is_ours = |copy: &Path| {
        [RECORD, REMOVED]
            .iter()
            .any(|name| Record::in_file(copy, name).is_some())
    };
    entries(tool)
        .filter(|(copy, name, kind)| kind.is_dir() && is_folder_name(name) && is_ours(copy))
        .map(|(copy, ..)| copy)
        .collect()
}

/// The folders in `<tools>/.partial` that Moonreel made a copy in.
pub fn staging(partial: &Path) -> Vec<PathBuf> {
    entries(partial)
        .filter(|(_, name, kind)| kind.is_dir() && name.starts_with(STAGING_PREFIX))
        .map(|(folder, ..)| folder)
        .collect()
}

/// Takes a copy out of use.
pub fn retire(copy: &Path) -> io::Result<()> {
    gone(fs::rename(copy.join(RECORD), copy.join(REMOVED)))
}

/// Removes a folder of [`copies`] or of [`staging`]. The files go before the record, so that one
/// that cannot be removed whole is still known.
pub fn delete(folder: &Path) -> io::Result<()> {
    gone(fs::remove_dir_all(folder.join(FILES)))?;
    gone(fs::remove_dir_all(folder))
}

fn gone(result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        result => result,
    }
}
