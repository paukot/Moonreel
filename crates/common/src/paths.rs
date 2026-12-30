// SPDX-License-Identifier: GPL-3.0-or-later

use std::fs::FileType;
use std::io;
use std::path::{Path, PathBuf};

/// Where Moonreel keeps its files (docs/07-data-and-storage.md, Where things live).
///
/// The host finds the base folders; everything below them is named here and nowhere else.
#[derive(Debug, Clone)]
pub struct AppPaths {
    data: PathBuf,
    cache: PathBuf,
    logs: PathBuf,
    config: Option<PathBuf>,
    player_sockets: Option<PathBuf>,
    is_for_testing: bool,
}

/// The folder of the players' control sockets in the system's folder for running programs.
pub fn player_sockets_in(runtime: &Path) -> PathBuf {
    runtime.join("moonreel")
}

/// The database. What is beside it is named after it.
pub const DATABASE_FILE: &str = "moonreel.db";

/// What the name of every log file begins with, before a dot and the date.
pub const LOG_FILE_PREFIX: &str = "moonreel.log";

/// Whether a name is one that a log file of Moonreel's has.
pub fn is_log_file(name: &str) -> bool {
    name.strip_prefix(LOG_FILE_PREFIX)
        .is_some_and(|rest| rest.starts_with('.'))
}

/// The entries of a folder with their names and what they are, a link as a link. None for a
/// folder that cannot be read. A name that is no text is none that Moonreel gives.
pub fn entries(folder: &Path) -> impl Iterator<Item = (PathBuf, String, FileType)> + use<> {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    entries.filter_map(|entry| {
        let kind = entry.file_type().ok()?;
        let name = entry.file_name().into_string().ok()?;
        Some((entry.path(), name, kind))
    })
}

/// The control socket of one player that the process `process` has started.
pub fn player_socket(process: u32, number: u32) -> String {
    format!("mpv-{process}-{number}.sock")
}

/// Whether a name is one that [`player_socket`] gives.
pub fn is_player_socket(name: &str) -> bool {
    let is_number = |part: &str| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit());
    name.strip_prefix("mpv-")
        .and_then(|rest| rest.strip_suffix(".sock"))
        .and_then(|rest| rest.split_once('-'))
        .is_some_and(|(process, number)| is_number(process) && is_number(number))
}

impl AppPaths {
    pub fn new(data: PathBuf, cache: PathBuf, logs: PathBuf) -> Self {
        Self {
            data,
            cache,
            logs,
            config: None,
            player_sockets: None,
            is_for_testing: false,
        }
    }

    /// The folders a normal run has outside its own three: the one of its configuration, and
    /// the system's for running programs, where there is one.
    pub fn with_system_folders(mut self, config: Option<PathBuf>, runtime: Option<&Path>) -> Self {
        self.config = config;
        self.player_sockets = runtime.map(player_sockets_in);
        self
    }

    /// A run for testing, which keeps everything under one folder of its own.
    pub fn for_testing(mut self) -> Self {
        self.is_for_testing = true;
        self
    }

    pub fn is_for_testing(&self) -> bool {
        self.is_for_testing
    }

    pub fn cache(&self) -> &Path {
        &self.cache
    }

    pub fn config(&self) -> Option<&Path> {
        self.config.as_deref()
    }

    /// The folder of [`player_sockets_in`], where this run has one.
    pub fn player_sockets(&self) -> Option<&Path> {
        self.player_sockets.as_deref()
    }

    /// Creates the data, cache and log folders. The download folder is made by the first
    /// download, so that a user who never downloads finds no empty folder.
    pub fn create(&self) -> io::Result<()> {
        for folder in [&self.data, &self.cache, &self.logs] {
            std::fs::create_dir_all(folder)?;
        }
        Ok(())
    }

    pub fn data(&self) -> &Path {
        &self.data
    }

    pub fn logs(&self) -> &Path {
        &self.logs
    }

    pub fn database(&self) -> PathBuf {
        self.data.join("moonreel.db")
    }

    /// Where version 0.1 kept the scripts it ran. Nothing is made there any more (G73); "Delete
    /// all" still removes what is left.
    pub fn engine(&self) -> PathBuf {
        self.data.join("engine")
    }

    /// Where version 0.1 kept its own copies of tools, as with [`Self::engine`].
    pub fn tools(&self) -> PathBuf {
        self.data.join("tools")
    }

    pub fn images(&self) -> PathBuf {
        self.cache.join("images")
    }

    /// The engine's scratch folder, emptied at start. What the engine leaves there has no shape
    /// to know it by, so the folder has a name that nothing else would give one: the cache
    /// folder can be a link to one with other things in it.
    pub fn scratch(&self) -> PathBuf {
        self.cache.join("moonreel-scratch")
    }

    /// For the control sockets of players, on a system without a runtime folder.
    pub fn sockets(&self) -> PathBuf {
        self.cache.join("sockets")
    }
}
