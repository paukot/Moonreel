// SPDX-License-Identifier: GPL-3.0-or-later

//! The files of the picture cache, `<cache>/images/<2 hex>/<sha256>`
//! (docs/07-data-and-storage.md). `catalog` writes them. Its sweep and "Delete all"
//! (`storage`) delete only what is named here: the cache folder can be a link to one with other
//! things in it. Everything here blocks.

use std::path::{Path, PathBuf};

use crate::paths::entries;

/// What the name of a picture that is being written begins with.
pub const PARTIAL_PREFIX: &str = "moonreel-";

/// Folders of version 0.1.
const LEFT_FOLDERS: [&str; 2] = ["assets", "ep-thumbs"];

/// A picture, or what is left of one that was being written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedFile {
    pub folder: PathBuf,
    pub path: PathBuf,
    /// `<2 hex>/<file>`, as the database names a picture.
    pub name: String,
}

/// Moonreel's files below `images`, those of one folder after another. A link is neither a
/// folder of it nor a file.
pub fn cached_files(images: &Path) -> impl Iterator<Item = CachedFile> {
    entries(images)
        .filter(|(_, name, kind)| {
            let is_folder = name.len() == 2 && is_hex(name) || LEFT_FOLDERS.contains(&&**name);
            kind.is_dir() && is_folder
        })
        .flat_map(|(folder, first, _)| {
            entries(&folder)
                .filter_map(move |(path, name, kind)| {
                    let is_ours = kind.is_file()
                        && (is_cache_file(&first, &name) || is_left_file(&first, &name));
                    is_ours.then(|| CachedFile {
                        folder: folder.clone(),
                        path,
                        name: format!("{first}/{name}"),
                    })
                })
                .collect::<Vec<_>>()
        })
}

/// The hash of an address, in the folder of its first two digits, or a file that is being
/// written.
fn is_cache_file(folder: &str, name: &str) -> bool {
    let is_picture = name.len() == 64 && is_hex(name) && name.starts_with(folder);
    let is_partial = || {
        name.strip_prefix(PARTIAL_PREFIX).is_some_and(|rest| {
            !rest.is_empty() && rest.bytes().all(|byte| byte.is_ascii_alphanumeric())
        })
    };
    is_picture || (folder.len() == 2 && is_partial())
}

/// What version 0.1 kept beside the pictures the database names: portraits in `assets`, by the
/// hash of their address, and frames in `ep-thumbs`, by the ID of the file. No row names one, so
/// the first start of a later version takes them.
fn is_left_file(folder: &str, name: &str) -> bool {
    let is_frame = || {
        let (id, rest) = name.split_once('.').unwrap_or((name, ""));
        let is_id = !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_digit());
        is_id && (rest == "jpg" || rest.starts_with("jpg.") && rest.ends_with(".part"))
    };
    match folder {
        "assets" => name.len() == 64 && is_hex(name),
        "ep-thumbs" => is_frame(),
        _ => false,
    }
}

/// As the hashes are written.
fn is_hex(name: &str) -> bool {
    name.bytes()
        .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}
