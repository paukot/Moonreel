// SPDX-License-Identifier: GPL-3.0-or-later

//! Writing a file that the user keeps: the new content takes the old file's place at once, or
//! not at all.

use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// As many symbolic links as the system itself follows.
const LINKS_FOLLOWED: u8 = 40;

/// Writes `content` to a file beside `file` and renames that over it, so that a failed write
/// leaves what was there. A symbolic link is followed and stays a link. A file that is there
/// keeps its permissions; a new one is the user's alone.
pub fn write_replacing(file: &Path, content: &[u8]) -> io::Result<()> {
    let file = behind_links(file)?;
    let folder = match file.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder,
        _ => Path::new("."),
    };
    std::fs::create_dir_all(folder)?;
    // The errors of tempfile name the path, and these texts are logged: only the kind is
    // kept, and the content is written through the plain file.
    let mut new =
        tempfile::NamedTempFile::new_in(folder).map_err(|error| io::Error::from(error.kind()))?;
    new.as_file_mut().write_all(content)?;
    match std::fs::metadata(&file) {
        Ok(old) => new.as_file().set_permissions(old.permissions())?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    new.as_file().sync_all()?;
    new.persist(&file).map_err(|error| error.error)?;
    Ok(())
}

/// The file a path leads to, also one that is not there yet: a rename over a link would
/// replace the link.
pub(crate) fn behind_links(path: &Path) -> io::Result<PathBuf> {
    let mut path = path.to_owned();
    for _ in 0..LINKS_FOLLOWED {
        let is_link = std::fs::symlink_metadata(&path).is_ok_and(|found| found.is_symlink());
        if !is_link {
            return Ok(path);
        }
        let target = std::fs::read_link(&path)?;
        // A relative target is relative to the folder of the link.
        path = match path.parent() {
            Some(folder) if target.is_relative() => folder.join(target),
            _ => target,
        };
    }
    Err(io::Error::other("too many symbolic links"))
}
