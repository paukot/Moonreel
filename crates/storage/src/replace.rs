// SPDX-License-Identifier: GPL-3.0-or-later

//! Writing a file that the user keeps: the new content takes the old file's place at once, or
//! not at all.

use std::ffi::OsStr;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use tempfile::NamedTempFile;

/// As many symbolic links as the system itself follows.
const LINKS_FOLLOWED: u8 = 40;

/// Writes `content` to a file beside `file` and renames that over it, so that a failed write
/// leaves what was there. A symbolic link is followed and stays a link. A file that is there
/// keeps its permissions; a new one is the user's alone.
pub fn write_replacing(file: &Path, content: &[u8]) -> io::Result<()> {
    let folder = folder_of(file)?;
    std::fs::create_dir_all(&folder)?;
    let new = NamedTempFile::new_in(folder).map_err(without_the_path)?;
    put_in_place(new, file, content)
}

/// An empty file of this name beside `file`, for a content so large that what a cut-off write
/// leaves has to be found again. Whatever has that name goes: it is Moonreel's alone.
pub fn make_beside(file: &Path, name: &OsStr) -> io::Result<NamedTempFile> {
    remove_beside(file, name)?;
    tempfile::Builder::new()
        .prefix(name)
        .rand_bytes(0)
        .tempfile_in(folder_of(file)?)
        .map_err(without_the_path)
}

/// Removes what [`make_beside`] has made. A link goes itself, and not what it leads to.
pub fn remove_beside(file: &Path, name: &OsStr) -> io::Result<()> {
    match std::fs::remove_file(folder_of(file)?.join(name)) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// The last step of [`write_replacing`], with a `new` file that lies beside `file`.
pub fn put_in_place(mut new: NamedTempFile, file: &Path, content: &[u8]) -> io::Result<()> {
    let file = behind_links(file)?;
    // Not through the file of tempfile, whose errors name the path.
    new.as_file_mut().write_all(content)?;
    match std::fs::metadata(&file) {
        Ok(old) => new.as_file().set_permissions(old.permissions())?,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    new.as_file().sync_all()?;
    if !is_still_there(&new)? {
        // Another writer has taken the name, and what is there now is of that one.
        new.disable_cleanup(true);
        return Err(io::ErrorKind::NotFound.into());
    }
    new.persist(&file).map_err(|error| error.error)?;
    Ok(())
}

/// Whether the name still leads to the file that was written: a rename goes by the name.
fn is_still_there(new: &NamedTempFile) -> io::Result<bool> {
    let there = match std::fs::symlink_metadata(new.path()) {
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        there => there?,
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        let written = new.as_file().metadata()?;
        Ok((there.dev(), there.ino()) == (written.dev(), written.ino()))
    }
    // The standard library does not say which file it is elsewhere, and no name is fixed there.
    #[cfg(not(unix))]
    Ok(there.is_file())
}

/// The errors of tempfile name the path, and these texts are logged.
fn without_the_path(error: io::Error) -> io::Error {
    error.kind().into()
}

fn folder_of(file: &Path) -> io::Result<PathBuf> {
    Ok(match behind_links(file)?.parent() {
        Some(folder) if !folder.as_os_str().is_empty() => folder.to_owned(),
        _ => PathBuf::from("."),
    })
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
