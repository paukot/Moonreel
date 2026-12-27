// SPDX-License-Identifier: GPL-3.0-or-later

//! "Delete all Moonreel data" (docs/07-data-and-storage.md, Reset and uninstall).
//!
//! What is deleted comes from [`AppPaths`] and nowhere else: no setting, row, marker or argument
//! of the page can add a target. They can only protect a folder. Links are never followed. What
//! is to go is planned by reading only, and one function removes it.
//!
//! A folder of Moonreel's that nothing else can be in is emptied. In one that may hold what is
//! not Moonreel's, only what has the shape of what Moonreel writes there goes.

use std::ffi::OsStr;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use moonreel_common::pack::{BRIDGE, DESCRIPTION, PackInfo, SCRIPT, STAGING_PREFIX};
use moonreel_common::paths::{
    AppPaths, DATABASE_FILE, LOG_FILE_PREFIX, TOOL_PARTIAL, TOOL_RECORD, TOOL_STAGED,
    is_player_socket,
};
use serde::{Deserialize, Serialize};

use crate::write_replacing;

/// While it is there, a deletion is under way: the next start finishes it.
const MARKER: &str = "delete-all.pending";
const WINDOW_STATE: &str = ".window-state.json";
/// The last part of the folder of the players' sockets.
const SOCKET_FOLDER: &str = "moonreel";
/// Where secrets are kept on a system without a keychain.
const SECRETS: &str = "secrets.json";

/// Which folder of Moonreel's is looked through: each has names of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Root {
    Data,
    Cache,
    Logs,
    Sockets,
}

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
        self.may_mark()?;
        let content = serde_json::to_vec(&Marker { protected }).map_err(io::Error::other)?;
        write_replacing(&self.paths.data().join(MARKER), &content)
    }

    /// Whether [`Self::mark`] would be accepted, asked before anything is done for a deletion.
    pub fn may_mark(&self) -> io::Result<()> {
        let data = self.paths.data();
        if !self.may_empty(data, self.identifier) {
            return Err(io::Error::other(
                "the data folder is not one that Moonreel may delete",
            ));
        }
        // A folder that cannot be written would refuse the marker. The error would name the
        // path, so only its kind is kept.
        tempfile::NamedTempFile::new_in(data)
            .map(drop)
            .map_err(|error| io::Error::from(error.kind()))
    }

    /// Whether a file saved here would lie in a folder of Moonreel's, which a deletion empties.
    pub fn holds(&self, file: &Path) -> bool {
        let paths = self.paths;
        let folders = [Some(paths.data()), Some(paths.cache()), Some(paths.logs())];
        let file = names_of(file);
        folders
            .into_iter()
            .chain([paths.config()])
            .flatten()
            .flat_map(names_of)
            .any(|folder| file.iter().any(|file| lies_in(file, &folder)))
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
        let id = self.identifier;
        self.plan_root(paths.data(), id, Root::Data, &protected, &mut plan);
        self.plan_root(paths.cache(), id, Root::Cache, &protected, &mut plan);
        // Elsewhere only on a system that has a place of its own for logs.
        if !lies_in(paths.logs(), paths.data()) && !lies_in(paths.logs(), paths.cache()) {
            self.plan_root(paths.logs(), id, Root::Logs, &protected, &mut plan);
        }
        if let Some(sockets) = paths.player_sockets() {
            self.plan_root(sockets, SOCKET_FOLDER, Root::Sockets, &protected, &mut plan);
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

    /// What goes from one folder of Moonreel's, but for what is or holds a folder of the user.
    fn plan_root(
        &self,
        root: &Path,
        name: &str,
        kind: Root,
        protected: &[PathBuf],
        plan: &mut Plan,
    ) {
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
        let is_link = fs::symlink_metadata(root).is_ok_and(|found| found.is_symlink());
        let ground = Ground {
            real: &real,
            named: root,
            protected,
        };
        // May hold what is not Moonreel's: a folder that a folder of the user is or holds, one
        // that is a link, which can lead to a folder shared with anything, and that of the
        // sockets, whose place a variable of the system names.
        let is_shared = kind == Root::Sockets
            || is_link
            || names_of(root)
                .iter()
                .any(|root| protected.iter().any(|folder| lies_in(root, folder)));
        if is_shared {
            match kind {
                Root::Data => self.plan_own_data(&ground, plan),
                Root::Cache => self.plan_own_cache(&ground, plan),
                Root::Logs => plan_own_logs(&ground, &real, plan),
                Root::Sockets => plan_own_sockets(&ground, &real, plan),
            }
        } else {
            for entry in entries.flatten() {
                if entry.file_name() != MARKER {
                    ground.remove(real.join(entry.file_name()), plan);
                }
            }
        }
        if !is_link {
            plan.emptied.push(root.to_owned());
        }
    }

    fn plan_own_data(&self, ground: &Ground, plan: &mut Plan) {
        let paths = self.paths;
        for (path, name, kind) in inside(ground.real) {
            let is = |folder: &Path| folder == paths.data().join(&name);
            if kind.is_file() && (name.starts_with(DATABASE_FILE) || name == SECRETS) {
                ground.remove(path, plan);
            } else if !kind.is_dir() {
                continue;
            } else if is(&paths.engine()) {
                plan_own_engine(ground, &path, plan);
            } else if is(&paths.tools()) {
                plan_own_tools(ground, &path, plan);
            } else if is(paths.logs()) {
                plan_own_logs(ground, &path, plan);
                ground.empty(path, plan);
            }
        }
    }

    fn plan_own_cache(&self, ground: &Ground, plan: &mut Plan) {
        let paths = self.paths;
        for (path, name, kind) in inside(ground.real) {
            let is = |folder: PathBuf| folder == paths.cache().join(&name);
            if !kind.is_dir() {
                continue;
            } else if is(paths.images()) {
                plan_own_pictures(ground, &path, plan);
            } else if is(paths.sockets()) {
                plan_own_sockets(ground, &path, plan);
                ground.empty(path, plan);
            } else if is(paths.scratch()) {
                // What the engine leaves there has no shape to know it by.
                ground.empty(path, plan);
            }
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

/// One folder of Moonreel's, as it is looked through.
struct Ground<'a> {
    /// With its links resolved.
    real: &'a Path,
    /// As Moonreel names it.
    named: &'a Path,
    protected: &'a [PathBuf],
}

impl Ground<'_> {
    /// Whether a path below `real` is or holds a folder of the user.
    fn is_users(&self, path: &Path) -> bool {
        let named = path
            .strip_prefix(self.real)
            .map(|rest| self.named.join(rest));
        self.protected.iter().any(|folder| {
            lies_in(folder, path) || named.as_ref().is_ok_and(|named| lies_in(folder, named))
        })
    }

    fn remove(&self, path: PathBuf, plan: &mut Plan) {
        if !self.is_users(&path) {
            plan.remove.push(path);
        }
    }

    /// The folder goes if nothing is left in it.
    fn empty(&self, folder: PathBuf, plan: &mut Plan) {
        if !self.is_users(&folder) {
            plan.emptied.push(folder);
        }
    }
}

/// The entries of a folder with their names and what they are, a link as a link. A name that is
/// no text is none that Moonreel gives.
fn inside(folder: &Path) -> impl Iterator<Item = (PathBuf, String, fs::FileType)> {
    let entries = fs::read_dir(folder).into_iter().flatten().flatten();
    entries.filter_map(|entry| {
        let kind = entry.file_type().ok()?;
        let name = entry.file_name().into_string().ok()?;
        Some((entry.path(), name, kind))
    })
}

fn is_dir(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|found| found.is_dir())
}

fn is_file(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|found| found.is_file())
}

fn plan_own_logs(ground: &Ground, folder: &Path, plan: &mut Plan) {
    for (path, name, kind) in inside(folder) {
        if kind.is_file() && name.starts_with(LOG_FILE_PREFIX) {
            ground.remove(path, plan);
        }
    }
}

/// `engine/packs/<pack>/`: the files of a pack that says what it is, or that was being made.
fn plan_own_engine(ground: &Ground, engine: &Path, plan: &mut Plan) {
    let packs = engine.join("packs");
    if is_dir(&packs) {
        for (pack, name, kind) in inside(&packs) {
            let is_pack = || name.starts_with(STAGING_PREFIX) || is_described(&pack);
            if kind.is_dir() && is_pack() {
                for file in [SCRIPT, BRIDGE, DESCRIPTION] {
                    let file = pack.join(file);
                    if is_file(&file) {
                        ground.remove(file, plan);
                    }
                }
                ground.empty(pack, plan);
            }
        }
        ground.empty(packs, plan);
    }
    ground.empty(engine.to_owned(), plan);
}

fn is_described(pack: &Path) -> bool {
    let description = pack.join(DESCRIPTION);
    is_file(&description)
        && fs::read(description).is_ok_and(|text| serde_json::from_slice::<PackInfo>(&text).is_ok())
}

/// `tools/<tool>/<version>/` with its record, and the copies that were being made.
fn plan_own_tools(ground: &Ground, tools: &Path, plan: &mut Plan) {
    for (tool, name, kind) in inside(tools) {
        if !kind.is_dir() {
            continue;
        }
        let mut has_one = false;
        for (copy, version, kind) in inside(&tool) {
            let is_ours = || {
                if name == TOOL_PARTIAL {
                    version.starts_with(".tmp") && is_dir(&copy.join(TOOL_STAGED))
                } else {
                    is_installed(&copy, &version)
                }
            };
            if kind.is_dir() && is_ours() {
                ground.remove(copy, plan);
                has_one = true;
            }
        }
        if has_one || name == TOOL_PARTIAL {
            ground.empty(tool, plan);
        }
    }
    ground.empty(tools.to_owned(), plan);
}

/// Whether the folder has the record of a copy of this version.
fn is_installed(copy: &Path, version: &str) -> bool {
    let record = copy.join(TOOL_RECORD);
    let read = is_file(&record)
        .then(|| fs::read(record).ok())
        .flatten()
        .and_then(|text| serde_json::from_slice::<serde_json::Value>(&text).ok());
    read.is_some_and(|record| {
        record["version"] == version && record["sha256"].is_string() && record["bin"].is_array()
    })
}

/// `images/<2 hex>/<64 hex>`, the name of a picture being the hash of its address.
fn plan_own_pictures(ground: &Ground, images: &Path, plan: &mut Plan) {
    let is_hex = |name: &str, length: usize| {
        name.len() == length && name.bytes().all(|byte| byte.is_ascii_hexdigit())
    };
    for (shard, first, kind) in inside(images) {
        if !kind.is_dir() || !is_hex(&first, 2) {
            continue;
        }
        let mut has_one = false;
        for (picture, name, kind) in inside(&shard) {
            if kind.is_file() && is_hex(&name, 64) && name.starts_with(&first) {
                ground.remove(picture, plan);
                has_one = true;
            }
        }
        if has_one {
            ground.empty(shard, plan);
        }
    }
    ground.empty(images.to_owned(), plan);
}

fn plan_own_sockets(ground: &Ground, folder: &Path, plan: &mut Plan) {
    for (path, name, kind) in inside(folder) {
        if is_socket(kind) && is_player_socket(&name) {
            ground.remove(path, plan);
        }
    }
}

#[cfg(unix)]
fn is_socket(kind: fs::FileType) -> bool {
    std::os::unix::fs::FileTypeExt::is_socket(&kind)
}

/// Only Unix has a folder of sockets.
#[cfg(not(unix))]
fn is_socket(_: fs::FileType) -> bool {
    false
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
