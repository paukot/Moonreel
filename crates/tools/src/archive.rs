// SPDX-License-Identifier: GPL-3.0-or-later

//! Unpacks the archive of a managed tool, entry by entry (docs/11-platforms-and-packaging.md,
//! Archive handling). The ready-made "unpack all" of the archive crates is never called: which
//! entry may be written, and where, is decided here alone. Everything here blocks.

use std::collections::HashSet;
use std::fmt::Display;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufReader, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

use flate2::read::GzDecoder;
use liblzma::read::XzDecoder;
use liblzma::stream::Stream;
use moonreel_common::names::is_inner_path;
use moonreel_updates::Archive;
use tokio_util::sync::CancellationToken;
use zip::ZipArchive;

const MOST_ENTRIES: usize = 10_000;
/// What some file systems take for one path or name.
const LONGEST_NAME: usize = 240;
const DEEPEST: usize = 16;
/// Also counts what is passed over, which a small archive could blow up just as well.
const MOST_BYTES: u64 = 1024 * 1024 * 1024;
/// The largest preset of xz needs 65 MB.
const MOST_MEMORY: u64 = 512 * 1024 * 1024;
const PIECE: usize = 128 * 1024;

/// The bits of a Unix mode that say what an entry is.
const KIND: u32 = 0o170_000;
const REGULAR: u32 = 0o100_000;
const FOLDER: u32 = 0o040_000;

#[derive(Debug, thiserror::Error)]
pub enum UnpackError {
    #[error("cancelled")]
    Cancelled,
    /// The archive is damaged, or has something in it that is never written.
    #[error("{0}")]
    Refused(String),
    #[error("could not write: {0}")]
    Io(#[from] io::Error),
}

#[derive(Debug, Clone, Copy)]
pub struct Shape<'a> {
    pub archive: Archive,
    /// Beginnings of paths. Only what begins with one of them is written. None: everything.
    pub keep: Option<&'a [String]>,
    /// The paths of what will be started. They are executable whatever the archive says.
    pub programs: &'a [&'a str],
    /// Nothing is written past it.
    pub largest: u64,
}

/// Writes into `folder`, which has to be there and empty, and returns how many bytes it wrote.
/// After an error the folder holds a part and is of no use.
pub fn unpack(
    file: File,
    shape: &Shape,
    folder: &Path,
    cancel: &CancellationToken,
) -> Result<u64, UnpackError> {
    let mut writer = Writer {
        shape,
        folder,
        cancel,
        seen: HashSet::new(),
        written: 0,
        links: Vec::new(),
    };
    match shape.archive {
        Archive::None => {
            let [program] = shape.programs else {
                return Err(refused("a single file is one program"));
            };
            if let Some(name) = writer.accept(program.as_bytes(), true)? {
                writer.file(&name, true, &mut BufReader::new(file))?;
            }
        }
        Archive::Zip => unzip(file, &mut writer)?,
        Archive::TarGz => untar(GzDecoder::new(BufReader::new(file)), &mut writer)?,
        Archive::TarXz => {
            let stream = Stream::new_stream_decoder(MOST_MEMORY, 0).map_err(refused)?;
            untar(
                XzDecoder::new_stream(BufReader::new(file), stream),
                &mut writer,
            )?;
        }
        Archive::SevenZ => return Err(refused("7z archives cannot be unpacked")),
    }
    writer.link()?;
    Ok(writer.written)
}

fn unzip(file: File, writer: &mut Writer) -> Result<(), UnpackError> {
    let mut archive = ZipArchive::new(BufReader::new(file)).map_err(refused)?;
    // Only one of them would be seen.
    if archive.has_duplicate_names() {
        return Err(refused("two entries have the same name"));
    }
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(refused)?;
        let kind = entry.unix_mode().unwrap_or_default() & KIND;
        let raw = entry.name_raw().to_owned();
        let is_usual = matches!(kind, 0 | REGULAR | FOLDER);
        let Some(name) = writer.accept(&raw, is_usual)? else {
            continue;
        };
        if raw.ends_with(b"/") || kind == FOLDER {
            continue;
        }
        let executable = entry.unix_mode().is_some_and(is_executable);
        writer.file(&name, executable, &mut entry)?;
    }
    Ok(())
}

fn untar(reader: impl Read, writer: &mut Writer) -> Result<(), UnpackError> {
    let mut archive = tar::Archive::new(Capped {
        reader,
        left: MOST_BYTES,
    });
    for entry in archive.entries().map_err(refused)? {
        let mut entry = entry.map_err(refused)?;
        let raw = entry.path_bytes().into_owned();
        let kind = entry.header().entry_type();
        let is_usual = kind.is_dir() || kind.is_symlink() || kind.is_file();
        let Some(name) = writer.accept(&raw, is_usual)? else {
            continue;
        };
        if kind.is_dir() {
            continue;
        }
        if kind.is_symlink() {
            let target = entry.link_name_bytes().unwrap_or_default().into_owned();
            writer.note_link(&name, &target)?;
        } else {
            let executable = is_executable(entry.header().mode().map_err(refused)?);
            writer.file(&name, executable, &mut entry)?;
        }
    }
    Ok(())
}

fn is_executable(mode: u32) -> bool {
    mode & 0o111 != 0
}

fn refused(reason: impl ToString) -> UnpackError {
    UnpackError::Refused(reason.to_string())
}

struct Capped<R> {
    reader: R,
    left: u64,
}

impl<R: Read> Read for Capped<R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let count = self.reader.read(buffer)?;
        self.left = self
            .left
            .checked_sub(count as u64)
            .ok_or_else(|| io::Error::other(format!("holds more than {MOST_BYTES} bytes")))?;
        Ok(count)
    }
}

struct Writer<'a> {
    shape: &'a Shape<'a>,
    folder: &'a Path,
    cancel: &'a CancellationToken,
    /// The names of every entry, also of those that nobody wants.
    seen: HashSet<String>,
    written: u64,
    /// The name and what it points at, both in the same folder.
    links: Vec<(PathBuf, String)>,
}

impl Writer<'_> {
    /// The name of an entry that is to be written, without a `/` at its end. One that nobody
    /// wants has to be harmless too: an archive with anything odd in it is not what was pinned
    /// with care. `is_usual`: it is of a kind that can be written.
    fn accept(&mut self, raw: &[u8], is_usual: bool) -> Result<Option<String>, UnpackError> {
        if self.cancel.is_cancelled() {
            return Err(UnpackError::Cancelled);
        }
        if self.seen.len() >= MOST_ENTRIES {
            return Err(refused(format!("more than {MOST_ENTRIES} entries")));
        }
        let shown = String::from_utf8_lossy(raw);
        let name = std::str::from_utf8(raw)
            .map_err(|_| refused(format!("{shown:?} is no name")))?
            .trim_end_matches('/');
        if !is_inner_path(name) || name.len() > LONGEST_NAME || name.split('/').count() > DEEPEST {
            return Err(refused(format!("{shown:?} is no name for a file")));
        }
        if !is_usual {
            return Err(refused(format!("{name} is not a file")));
        }
        if !self.seen.insert(name.to_owned()) {
            return Err(refused(format!("{name} is there twice")));
        }
        let wanted = |keep: &[String]| keep.iter().any(|start| name.starts_with(start));
        Ok(self.shape.keep.is_none_or(wanted).then(|| name.to_owned()))
    }

    fn file(
        &mut self,
        name: &str,
        executable: bool,
        reader: &mut dyn Read,
    ) -> Result<(), UnpackError> {
        let path = self.folder.join(name);
        self.make_parent(&path)?;
        // Never over a file that is there: on a system that ignores case two names can be one.
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
            .map_err(|error| twice(&name, error))?;
        let mut piece = vec![0; PIECE];
        loop {
            if self.cancel.is_cancelled() {
                return Err(UnpackError::Cancelled);
            }
            let count = match reader.read(&mut piece) {
                Ok(0) => break,
                Ok(count) => count,
                Err(error) if error.kind() == ErrorKind::Interrupted => continue,
                Err(error) => return Err(refused(format!("{name}: {error}"))),
            };
            self.written += count as u64;
            if self.written > self.shape.largest {
                let largest = self.shape.largest;
                return Err(refused(format!("more than {largest} bytes")));
            }
            file.write_all(&piece[..count])?;
        }
        set_mode(&file, executable || self.shape.programs.contains(&name))?;
        file.sync_all()?;
        Ok(())
    }

    fn note_link(&mut self, name: &str, target: &[u8]) -> Result<(), UnpackError> {
        let target = std::str::from_utf8(target)
            .ok()
            .filter(|target| is_inner_path(target) && !target.contains('/'))
            .ok_or_else(|| refused(format!("{name} points out of its folder")))?;
        self.links.push((self.folder.join(name), target.to_owned()));
        Ok(())
    }

    /// Links come last, so that no entry can be written through one.
    fn link(&self) -> Result<(), UnpackError> {
        for (path, target) in &self.links {
            self.make_parent(path)?;
            let name = path.display();
            symlink(target, path).map_err(|error| twice(&name, error))?;
        }
        for (path, _) in &self.links {
            // Also fails for links that point at each other.
            if !path.canonicalize().is_ok_and(|end| end.is_file()) {
                return Err(refused(format!("{} points at no file", path.display())));
            }
        }
        Ok(())
    }

    fn make_parent(&self, path: &Path) -> Result<(), UnpackError> {
        let parent = path.parent().unwrap_or(self.folder);
        fs::create_dir_all(parent).map_err(|error| twice(&parent.display(), error))
    }
}

/// A name that is taken is the archive's fault, everything else the disk's.
fn twice(name: &dyn Display, error: io::Error) -> UnpackError {
    match error.kind() {
        ErrorKind::AlreadyExists | ErrorKind::NotADirectory | ErrorKind::IsADirectory => {
            refused(format!("{name} is there twice"))
        }
        _ => UnpackError::Io(error),
    }
}

#[cfg(unix)]
fn set_mode(file: &File, executable: bool) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mode = if executable { 0o755 } else { 0o644 };
    file.set_permissions(fs::Permissions::from_mode(mode))
}

#[cfg(not(unix))]
fn set_mode(_: &File, _: bool) -> io::Result<()> {
    Ok(())
}

#[cfg(unix)]
fn symlink(target: &str, path: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(target, path)
}

/// Making one needs a right that most accounts lack, and no archive for these systems has any.
#[cfg(not(unix))]
fn symlink(_: &str, _: &Path) -> io::Result<()> {
    Err(ErrorKind::Unsupported.into())
}
