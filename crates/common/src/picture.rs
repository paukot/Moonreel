// SPDX-License-Identifier: GPL-3.0-or-later

//! The files of the picture cache, `<cache>/images/<2 hex>/<sha256>`
//! (docs/07-data-and-storage.md). `catalog` writes them. Its sweep and "Delete all"
//! (`storage`) delete only what is named here: the cache folder can be a link to one with other
//! things in it. Everything here blocks.

use std::path::{Path, PathBuf};

use crate::paths::entries;

/// What the name of a picture that is being written begins with.
pub const PARTIAL_PREFIX: &str = "moonreel-";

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
        .filter(|(_, name, kind)| kind.is_dir() && name.len() == 2 && is_hex(name))
        .flat_map(|(folder, first, _)| {
            entries(&folder)
                .filter_map(move |(path, name, kind)| {
                    let is_ours = kind.is_file() && is_cache_file(&first, &name);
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
    is_picture || is_partial()
}

/// As the hashes are written.
fn is_hex(name: &str) -> bool {
    name.bytes()
        .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}
