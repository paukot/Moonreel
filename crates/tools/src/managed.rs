// SPDX-License-Identifier: GPL-3.0-or-later

//! The copies Moonreel has installed itself (docs/11-platforms-and-packaging.md, Managed
//! installs). A copy is `<data>/tools/<tool>/<version>/`: what was unpacked in `files`, and
//! beside it the record that is written only for a copy that was checked and tried. Everything
//! here blocks.

use std::fs::{self, File};
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

use moonreel_common::names::{is_folder_name, is_inner_path};
use moonreel_common::paths::{TOOL_FILES, TOOL_PARTIAL, TOOL_RECORD, TOOL_STAGED};
use moonreel_common::time::unix_now;
use serde::{Deserialize, Serialize};
use tempfile::TempDir;
use ts_rs::TS;

use crate::discovery::Tool;

const FILES: &str = TOOL_FILES;
const RECORD: &str = TOOL_RECORD;
/// No name of a tool, and beside them so that a finished copy is only renamed.
const PARTIAL: &str = TOOL_PARTIAL;

/// What Moonreel can install.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, TS)]
#[ts(export)]
#[serde(rename_all = "snake_case")]
pub enum ManagedTool {
    YtDlp,
    Ffmpeg,
    CurlImpersonate,
}

impl ManagedTool {
    pub const ALL: [Self; 3] = [Self::YtDlp, Self::Ffmpeg, Self::CurlImpersonate];

    /// In the signed list and on disk.
    pub fn name(self) -> &'static str {
        match self {
            Self::YtDlp => "yt-dlp",
            Self::Ffmpeg => "ffmpeg",
            Self::CurlImpersonate => "curl-impersonate",
        }
    }

    /// What has to work before a copy counts, the one discovery looks for first.
    pub fn programs(self) -> &'static [Tool] {
        match self {
            Self::YtDlp => &[Tool::YtDlp],
            Self::Ffmpeg => &[Tool::Ffmpeg, Tool::Ffprobe],
            Self::CurlImpersonate => &[Tool::CurlImpersonate],
        }
    }

    pub fn with(program: Tool) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|tool| tool.programs().contains(&program))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Program {
    pub name: String,
    /// Below `files`, with `/`.
    pub path: String,
}

/// `installed.json`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    pub version: String,
    /// Of the file that was downloaded.
    pub sha256: String,
    pub bin: Vec<Program>,
    /// In Unix seconds. The newest copy is the one in use.
    #[serde(default)]
    pub installed_at: i64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installed {
    pub record: Record,
    folder: PathBuf,
}

impl Installed {
    /// Where the program that discovery looks for lies.
    pub fn program(&self, tool: Tool) -> Option<PathBuf> {
        program_in(&self.folder.join(FILES), &self.record.bin, tool)
    }

    fn read(folder: PathBuf) -> Option<Self> {
        let record: Record = serde_json::from_slice(&fs::read(folder.join(RECORD)).ok()?).ok()?;
        let is_inside = |program: &Program| is_inner_path(&program.path);
        let is_whole =
            folder.file_name() == Some(record.version.as_ref()) && record.bin.iter().all(is_inside);
        is_whole.then_some(Self { record, folder })
    }
}

/// The best of the names `tool` can have.
pub(crate) fn program_in(files: &Path, bin: &[Program], tool: Tool) -> Option<PathBuf> {
    let named = |name: &&str| bin.iter().find(|program| program.name == **name);
    let program = tool.names().iter().find_map(named)?;
    Some(files.join(&program.path))
}

/// A copy that is being made. What is not committed goes when this is dropped.
#[derive(Debug)]
pub struct Staged(TempDir);

impl Staged {
    /// For the download.
    pub fn folder(&self) -> &Path {
        self.0.path()
    }

    /// Where to unpack.
    pub fn files(&self) -> PathBuf {
        self.new_copy().join(FILES)
    }

    fn new_copy(&self) -> PathBuf {
        self.0.path().join(TOOL_STAGED)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum RemoveError {
    /// The copy in use stays in use.
    #[error("the copy is still there: {0}")]
    StillThere(io::Error),
    /// None is in use any more. What is left goes at the next start.
    #[error("some files are left: {0}")]
    FilesLeft(io::Error),
}

/// `<data>/tools`.
#[derive(Debug, Clone)]
pub struct Store(PathBuf);

impl Store {
    pub fn new(folder: PathBuf) -> Self {
        Self(folder)
    }

    /// The folder all copies are below.
    pub fn folder(&self) -> &Path {
        &self.0
    }

    /// The copy in use.
    pub fn installed(&self, tool: ManagedTool) -> Option<Installed> {
        self.copies(tool)
            .into_iter()
            .filter_map(Installed::read)
            .max_by_key(|copy| copy.record.installed_at)
    }

    pub fn stage(&self) -> io::Result<Staged> {
        let folder = self.0.join(PARTIAL);
        fs::create_dir_all(&folder)?;
        let staged = Staged(TempDir::new_in(folder)?);
        fs::create_dir_all(staged.files())?;
        Ok(staged)
    }

    /// Puts a copy that was checked and tried in its place. The one before stays until the next
    /// start: a download may be running with it.
    pub fn commit(&self, tool: ManagedTool, staged: Staged, mut record: Record) -> io::Result<()> {
        if !is_folder_name(&record.version) {
            return Err(io::Error::new(
                ErrorKind::InvalidInput,
                "no name for a folder",
            ));
        }
        // The clock may have been set back since.
        let before = self
            .installed(tool)
            .map_or(0, |copy| copy.record.installed_at.saturating_add(1));
        record.installed_at = unix_now().max(before);
        let new = staged.new_copy();
        let file = File::create_new(new.join(RECORD))?;
        serde_json::to_writer_pretty(&file, &record)?;
        file.sync_all()?;

        let place = self.0.join(tool.name()).join(&record.version);
        fs::create_dir_all(self.0.join(tool.name()))?;
        let old = staged.0.path().join("old");
        let is_replaced = match fs::rename(&place, &old) {
            Ok(()) => true,
            Err(error) if error.kind() == ErrorKind::NotFound => false,
            Err(error) => return Err(error),
        };
        fs::rename(&new, &place).inspect_err(|_| {
            if is_replaced && let Err(error) = fs::rename(&old, &place) {
                tracing::warn!(%error, "the copy of a tool that was to be replaced is lost");
            }
        })
    }

    /// Deletes every copy.
    pub fn remove(&self, tool: ManagedTool) -> Result<(), RemoveError> {
        let copies = self.copies(tool);
        let mut used: Vec<_> = copies.iter().cloned().filter_map(Installed::read).collect();
        // The one in use last: if an older one cannot go, nothing changes.
        used.sort_by_key(|copy| copy.record.installed_at);
        for copy in used {
            gone(fs::remove_file(copy.folder.join(RECORD))).map_err(RemoveError::StillThere)?;
        }
        let mut result = Ok(());
        for copy in &copies {
            let removed = gone(fs::remove_dir_all(copy));
            result = result.and(removed.map_err(RemoveError::FilesLeft));
        }
        result
    }

    /// At the start, when nothing runs yet: deletes what was not finished and every copy that is
    /// not in use.
    pub fn clean_up(&self) {
        let mut useless = vec![self.0.join(PARTIAL)];
        for tool in ManagedTool::ALL {
            let used = self.installed(tool).map(|copy| copy.folder);
            useless.extend(
                self.copies(tool)
                    .into_iter()
                    .filter(|copy| Some(copy) != used.as_ref()),
            );
        }
        for folder in useless {
            if let Err(error) = gone(fs::remove_dir_all(&folder)) {
                tracing::warn!(%error, "an old copy of a tool could not be deleted");
            }
        }
    }

    /// The one place that names what is read, replaced and deleted: real folders directly below
    /// that of the tool. A link would lead out of it.
    fn copies(&self, tool: ManagedTool) -> Vec<PathBuf> {
        let folder = self.0.join(tool.name());
        let Ok(entries) = fs::read_dir(&folder) else {
            return Vec::new();
        };
        entries
            .flatten()
            .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
            .filter(|entry| entry.file_name().to_str().is_some_and(is_folder_name))
            .map(|entry| entry.path())
            .collect()
    }
}

fn gone(result: io::Result<()>) -> io::Result<()> {
    match result {
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(()),
        result => result,
    }
}
