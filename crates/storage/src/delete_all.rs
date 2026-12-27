// SPDX-License-Identifier: GPL-3.0-or-later

//! "Delete all Moonreel data" (docs/07-data-and-storage.md, Reset and uninstall).
//!
//! What is deleted comes from [`AppPaths`] and nowhere else: no setting, row, marker or argument
//! of the page can add a target. They can only protect a folder. Links are never followed. What
//! is to go is planned by reading only, and one function removes it.

use std::ffi::OsStr;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use moonreel_common::paths::AppPaths;
use serde::{Deserialize, Serialize};

use crate::write_replacing;

/// While it is there, a deletion is under way: the next start finishes it.
const MARKER: &str = "delete-all.pending";
const WINDOW_STATE: &str = ".window-state.json";
/// The last part of the folder of the players' sockets.
const SOCKET_FOLDER: &str = "moonreel";
/// The database and what is beside it are named after it.
const DATABASE: &str = "moonreel.db";
/// And the log files.
const LOG_FILES: &str = "moonreel.log";
/// What else is Moonreel's by its name, where only that may go.
const KNOWN: [&str; 7] = [
    "engine",
    "tools",
    "secrets.json",
    "logs",
    "images",
    "scratch",
    "sockets",
];

#[derive(Serialize, Deserialize)]
struct Marker {
    protected: Vec<PathBuf>,
}

pub struct DeleteAll<'a> {
    pub paths: &'a AppPaths,
    /// The bundle identifier, which the folders the system gives the app end with.
    pub identifier: &'a str,
    pub home: Option<&'a Path>,
}

#[derive(Debug, Default)]
struct Plan {
    /// Removed with everything in them.
    remove: Vec<PathBuf>,
    /// The folders themselves, once nothing is left in them.
    emptied: Vec<PathBuf>,
}

impl DeleteAll<'_> {
    /// Asks for the deletion. From here on it is finished, by [`Self::at_exit`] or at the next
    /// start. `protected` are the folders of the user: the download folder, the temporary folder
    /// and those with downloaded files.
    pub fn mark(&self, protected: Vec<PathBuf>) -> io::Result<()> {
        let data = self.paths.data();
        if !self.may_empty(data, self.identifier) {
            return Err(io::Error::other(
                "the data folder is not one that Moonreel may delete",
            ));
        }
        let content = serde_json::to_vec(&Marker { protected }).map_err(io::Error::other)?;
        write_replacing(&data.join(MARKER), &content)
    }

    /// Deletes what was asked for, when nothing of the app is left running. None when nothing
    /// was asked, otherwise what could not be removed, which the next start tries once more.
    pub fn at_exit(&self) -> Option<Vec<(PathBuf, io::ErrorKind)>> {
        self.finish(true)
    }

    /// Finishes a deletion that was cut off, before the start makes or opens anything. It is the
    /// last try: the app has not run in between, so nothing new can be lost, which a later try
    /// could not say.
    pub fn at_start(&self) -> Option<Vec<(PathBuf, io::ErrorKind)>> {
        self.finish(false)
    }

    fn finish(&self, tries_again: bool) -> Option<Vec<(PathBuf, io::ErrorKind)>> {
        let marker = self.paths.data().join(MARKER);
        // Held until the deletion is over: a start while it runs waits for its end.
        let (held, read) = hold(&marker)?;
        let plan = match read.and_then(|text| serde_json::from_slice::<Marker>(&text).ok()) {
            Some(marker) => self.plan(&marker.protected),
            // Nothing says what to leave alone, so nothing is deleted.
            None => Plan::default(),
        };
        let mut left = carry_out(&plan);
        if left.is_empty() || !tries_again {
            if let Err(error) = fs::remove_file(&marker) {
                left.push((marker, error.kind()));
            }
            for folder in &plan.emptied {
                // One that still holds something stays.
                let _ = fs::remove_dir(folder);
            }
        }
        drop(held);
        Some(left)
    }

    fn plan(&self, protected: &[PathBuf]) -> Plan {
        let protected: Vec<PathBuf> = protected
            .iter()
            .filter(|folder| folder.is_absolute())
            .flat_map(|folder| names_of(folder))
            .collect();
        let paths = self.paths;
        let mut plan = Plan::default();
        self.plan_root(paths.data(), self.identifier, &protected, &mut plan);
        self.plan_root(paths.cache(), self.identifier, &protected, &mut plan);
        // Elsewhere only on a system that has a place of its own for logs.
        if !lies_in(paths.logs(), paths.data()) && !lies_in(paths.logs(), paths.cache()) {
            self.plan_root(paths.logs(), self.identifier, &protected, &mut plan);
        }
        if let Some(sockets) = paths.player_sockets() {
            self.plan_root(sockets, SOCKET_FOLDER, &protected, &mut plan);
        }
        if let Some(config) = paths.config()
            && config != paths.data()
            && self.may_empty(config, self.identifier)
        {
            let state = config.join(WINDOW_STATE);
            if fs::symlink_metadata(&state).is_ok_and(|found| !found.is_dir()) {
                plan.remove.push(state);
            }
            plan.emptied.push(config.to_owned());
        }
        plan
    }

    /// The entries of one folder of Moonreel's, but for those that are or hold a folder of the
    /// user.
    fn plan_root(&self, root: &Path, name: &str, protected: &[PathBuf], plan: &mut Plan) {
        if !self.may_empty(root, name) {
            return;
        }
        // What a link leads to is looked through, and the link stays.
        let Ok(real) = fs::canonicalize(root) else {
            return;
        };
        let Ok(entries) = fs::read_dir(&real) else {
            return;
        };
        // Only what is Moonreel's by name goes from a folder that may hold what is not: one
        // that a folder of the user is or holds, and one that is a link, which can lead to a
        // folder shared with anything.
        let is_link = fs::symlink_metadata(root).is_ok_and(|found| found.is_symlink());
        let only_known = is_link
            || names_of(root)
                .iter()
                .any(|root| protected.iter().any(|folder| lies_in(root, folder)));
        for entry in entries.flatten() {
            let file_name = entry.file_name();
            if file_name == MARKER || only_known && !is_known(&file_name) {
                continue;
            }
            let path = real.join(&file_name);
            let named = root.join(&file_name);
            let is_users = protected
                .iter()
                .any(|folder| lies_in(folder, &path) || lies_in(folder, &named));
            if !is_users {
                plan.remove.push(path);
            }
        }
        if !is_link {
            plan.emptied.push(root.to_owned());
        }
    }

    /// Whether a folder can be one of Moonreel's own: named as the system names them, and
    /// neither the whole disk nor the home folder or one above it.
    fn may_empty(&self, root: &Path, name: &str) -> bool {
        let is_named = self.paths.is_for_testing() || root.file_name() == Some(OsStr::new(name));
        let homes = self.home.map(names_of).unwrap_or_default();
        root.is_absolute()
            && is_named
            && names_of(root).iter().all(|root| {
                root.parent().is_some() && !homes.iter().any(|home| lies_in(home, root))
            })
    }
}

/// The marker, locked, and what it says. None when no deletion was asked for, or when the one
/// that was has ended while this waited for it.
fn hold(marker: &Path) -> Option<(Option<fs::File>, Option<Vec<u8>>)> {
    // A link or a folder of that name is not a marker.
    let is_there = || fs::symlink_metadata(marker).is_ok_and(|found| found.is_file());
    if !is_there() {
        return None;
    }
    let mut file = fs::File::options().read(true).write(true).open(marker).ok();
    if let Some(file) = &file {
        // Where the file system has no locks, the deletion still runs.
        let _ = file.lock();
    }
    if !is_there() {
        return None;
    }
    // Through the locked file: on Windows no other handle may read it.
    let read = file.as_mut().and_then(|file| {
        let mut content = Vec::new();
        file.read_to_end(&mut content).ok().map(|_| content)
    });
    Some((file, read))
}

/// The one function here that removes anything but the marker.
fn carry_out(plan: &Plan) -> Vec<(PathBuf, io::ErrorKind)> {
    let mut left = Vec::new();
    for path in &plan.remove {
        let removed = match fs::symlink_metadata(path) {
            // A link to a folder is removed as what it is; on Windows as a folder.
            Ok(found) if found.is_symlink() => {
                fs::remove_file(path).or_else(|_| fs::remove_dir(path))
            }
            // Which follows no link inside either.
            Ok(found) if found.is_dir() => fs::remove_dir_all(path),
            Ok(_) => fs::remove_file(path),
            Err(error) => Err(error),
        };
        match removed {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                left.push((path.clone(), error.kind()));
            }
            // Something that still ran may have made it anew.
            _ if fs::symlink_metadata(path).is_ok() => {
                left.push((path.clone(), io::ErrorKind::AlreadyExists));
            }
            _ => {}
        }
    }
    left
}

fn is_known(name: &OsStr) -> bool {
    name.to_str().is_some_and(|name| {
        name.starts_with(DATABASE) || name.starts_with(LOG_FILES) || KNOWN.contains(&name)
    })
}

/// Both names of a folder: as written, and with its links resolved, so that a link does not
/// hide that two are the same.
fn names_of(path: &Path) -> Vec<PathBuf> {
    let resolved = path.ancestors().find_map(|there| {
        let real = fs::canonicalize(there).ok()?;
        let rest = path.strip_prefix(there).ok()?;
        Some(real.join(rest))
    });
    let mut names = vec![path.to_owned()];
    names.extend(resolved.filter(|resolved| resolved != path));
    names
}

/// Whether `inner` is `outer` or lies in it. Letters count as equal in either case, as some
/// file systems have it: every use of this leaves more alone for it.
fn lies_in(inner: &Path, outer: &Path) -> bool {
    let mut inner = inner.components();
    outer.components().all(|part| {
        inner
            .next()
            .is_some_and(|other| other.as_os_str().eq_ignore_ascii_case(part.as_os_str()))
    })
}

#[cfg(test)]
#[path = "delete_all_test.rs"]
mod delete_all_test;
