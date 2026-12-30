// SPDX-License-Identifier: GPL-3.0-or-later

//! What version 0.1 kept in the data folder and no version makes any more (G73): the scripts it
//! ran, in `engine/packs`, and its own copies of tools, in `tools`. Only "Delete all" reads
//! this, and it deletes only what is named here: the data folder can be a link to one with other
//! things in it. Everything here blocks.

use std::fs;
use std::path::{Path, PathBuf};

use moonreel_common::names::{is_folder_name, is_inner_path};
use moonreel_common::paths::entries;
use serde::Deserialize;

/// The files of the folder of a script.
pub(crate) const PACK_FILES: [&str; 3] = ["ani-cli", "moonreel-bridge.sh", PACK_DESCRIPTION];
const PACK_DESCRIPTION: &str = "pack.json";
/// One that was not complete yet lay beside the others in a folder of this name.
const PACK_STAGING_PREFIX: &str = ".new-";

/// Written beside what was unpacked, for a copy of a tool that was checked and tried.
const RECORD: &str = "installed.json";
/// What the record was renamed to when the tool was removed and files of it were left.
const REMOVED: &str = "removed.json";
/// Beside the folders of the tools: copies that were being made.
pub(crate) const PARTIAL: &str = ".partial";
/// What the name of the folder began with in which one was made.
const STAGING_PREFIX: &str = "moonreel-";

/// `pack.json`, as far as it tells that the folder is one of Moonreel's.
#[derive(Deserialize)]
struct PackInfo {
    #[serde(rename = "id")]
    _id: String,
    #[serde(rename = "ani_cli_version")]
    _version: String,
    #[serde(rename = "ani_cli_sha256")]
    _sha256: String,
    #[serde(rename = "provider")]
    _provider: String,
    #[serde(rename = "origin")]
    _origin: PackOrigin,
    #[serde(rename = "installed_at")]
    _installed_at: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
enum PackOrigin {
    Bundled,
    Signed,
    Untested,
}

/// Whether a folder in `engine/packs` held a script, also one that was being made.
pub(crate) fn is_pack(folder: &Path, name: &str) -> bool {
    let description = folder.join(PACK_DESCRIPTION);
    let is_file = |path: &Path| fs::symlink_metadata(path).is_ok_and(|found| found.is_file());
    name.starts_with(PACK_STAGING_PREFIX)
        || is_file(&description)
            && fs::read(description)
                .is_ok_and(|text| serde_json::from_slice::<PackInfo>(&text).is_ok())
}

#[derive(Deserialize)]
struct Program {
    #[serde(rename = "name")]
    _name: String,
    /// Below the unpacked files, with `/`.
    path: String,
}

/// `installed.json`.
#[derive(Deserialize)]
struct Record {
    version: String,
    #[serde(rename = "sha256")]
    _sha256: String,
    bin: Vec<Program>,
}

impl Record {
    fn is_in(copy: &Path, name: &str) -> bool {
        let file = copy.join(name);
        if !fs::symlink_metadata(&file).is_ok_and(|found| found.is_file()) {
            return false;
        }
        let Some(record) = fs::read(file)
            .ok()
            .and_then(|text| serde_json::from_slice::<Self>(&text).ok())
        else {
            return false;
        };
        let is_inside = |program: &Program| is_inner_path(&program.path);
        copy.file_name() == Some(record.version.as_ref()) && record.bin.iter().all(is_inside)
    }
}

/// The folders in `<tools>/<tool>` that hold a copy Moonreel installed, also one that was
/// removed and left files. A link is none: it would lead out.
pub(crate) fn copies(tool: &Path) -> Vec<PathBuf> {
    let is_ours = |copy: &Path| {
        [RECORD, REMOVED]
            .iter()
            .any(|name| Record::is_in(copy, name))
    };
    entries(tool)
        .filter(|(copy, name, kind)| kind.is_dir() && is_folder_name(name) && is_ours(copy))
        .map(|(copy, ..)| copy)
        .collect()
}

/// The folders in `<tools>/.partial` that Moonreel made a copy in.
pub(crate) fn staging(partial: &Path) -> Vec<PathBuf> {
    entries(partial)
        .filter(|(_, name, kind)| kind.is_dir() && name.starts_with(STAGING_PREFIX))
        .map(|(folder, ..)| folder)
        .collect()
}
