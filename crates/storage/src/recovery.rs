// SPDX-License-Identifier: GPL-3.0-or-later

//! What a damaged database can be replaced with (docs/10-errors-and-recovery.md, Crashes).
//! The damaged one is copied beside itself before anything is taken from it, and a step that
//! is cut off leaves a database in place.
//!
//! Both replacements are for a database that nothing has open.

use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use crate::StorageError;
use crate::migrate::{self, MIGRATIONS};

/// What SQLite keeps beside a database, and reads as a part of it.
const BESIDE: [&str; 3] = ["-wal", "-shm", "-journal"];
/// The backup as it is written out, before it takes the database's place.
const RESTORED: &str = ".restore.tmp";

/// A copy that was made before a migration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Backup {
    pub file: PathBuf,
    /// Unix seconds. None when the system does not say.
    pub made_at: Option<i64>,
}

/// The newest copy of the database that this version can read.
pub fn newest_backup(database: &Path) -> io::Result<Option<Backup>> {
    let (Some(folder), Some(name)) = (database.parent(), database.file_name()) else {
        return Ok(None);
    };
    let prefix = format!("{}.bak-", name.to_string_lossy());
    let known = migrate::latest(MIGRATIONS);
    let mut newest = None;
    for entry in std::fs::read_dir(folder)? {
        let entry = entry?;
        let version = entry
            .file_name()
            .to_str()
            .and_then(|name| name.strip_prefix(&prefix))
            .and_then(|version| version.parse::<u32>().ok())
            .filter(|version| *version <= known);
        let Some(version) = version else { continue };
        let metadata = entry.metadata()?;
        if metadata.is_file() && newest.as_ref().is_none_or(|(found, _)| *found < version) {
            let made_at = metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .and_then(|since| i64::try_from(since.as_secs()).ok());
            let file = entry.path();
            newest = Some((version, Backup { file, made_at }));
        }
    }
    Ok(newest.map(|(_, backup)| backup))
}

/// Puts the newest backup where the damaged database is. `now` names the copy that is kept
/// of the damaged one.
pub fn restore_backup(database: &Path, now: i64) -> Result<(), StorageError> {
    let backup = newest_backup(database)?
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "there is no backup to restore"))?;
    // Written out first: what replaces the database has to be whole before anything goes.
    let restored = beside(database, RESTORED);
    let prepared = write_out(&backup.file, &restored).and_then(|()| keep_damaged(database, now));
    if let Err(error) = prepared {
        // On a full disk, what stays of this try would take the room of the next.
        let _ = remove(&restored);
        return Err(error.into());
    }
    remove_beside(database)?;
    std::fs::rename(&restored, database)?;
    Ok(())
}

/// Removes the damaged database, so that the next start makes a new one.
pub fn start_fresh(database: &Path, now: i64) -> Result<(), StorageError> {
    // Left by a restore that was cut off.
    remove(&beside(database, RESTORED))?;
    keep_damaged(database, now)?;
    remove_beside(database)?;
    remove(database)?;
    Ok(())
}

fn write_out(backup: &Path, to: &Path) -> io::Result<()> {
    std::fs::copy(backup, to)?;
    std::fs::File::options().write(true).open(to)?.sync_all()
}

/// Copies the database, and what is beside it, to `<database>.damaged-<now>`: all of it, or
/// nothing stays.
fn keep_damaged(database: &Path, now: i64) -> io::Result<()> {
    let mut made = Vec::new();
    let copied = std::iter::once("").chain(BESIDE).try_for_each(|part| {
        let copy = beside(database, &format!(".damaged-{now}{part}"));
        if !copy.exists() {
            made.push(copy.clone());
        }
        match std::fs::copy(beside(database, part), copy) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    });
    if copied.is_err() {
        for copy in &made {
            let _ = remove(copy);
        }
    }
    copied
}

/// The new database must not be read together with what belonged to the old one.
fn remove_beside(database: &Path) -> io::Result<()> {
    BESIDE
        .iter()
        .try_for_each(|part| remove(&beside(database, part)))
}

fn remove(file: &Path) -> io::Result<()> {
    match std::fs::remove_file(file) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn beside(file: &Path, suffix: &str) -> PathBuf {
    let mut name = OsString::from(file.as_os_str());
    name.push(suffix);
    name.into()
}
