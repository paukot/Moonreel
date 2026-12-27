// SPDX-License-Identifier: GPL-3.0-or-later

use std::path::PathBuf;

use moonreel_common::error::CommandError;

use super::SetupTool;
use crate::managed::{ManagedTool, RemoveError};
use crate::version::Version;

/// In bytes.
#[derive(Debug, Clone, Copy)]
pub struct Space {
    pub free: u64,
    pub needed: u64,
}

/// docs/10-errors-and-recovery.md, Setup and tools.
#[derive(Debug, thiserror::Error)]
pub enum SetupError {
    #[error("this build installs no tools")]
    Unsupported(ManagedTool),
    /// The build has no key to check a list with.
    #[error("this build trusts no list of tools")]
    NoList(ManagedTool),
    #[error("the list of tools could not be fetched: {0}")]
    ListUnavailable(String),
    #[error("the list has no such tool for this system")]
    NotListed(ManagedTool),
    #[error("not downloaded: {1}")]
    Download(ManagedTool, String),
    #[error("not the listed file: {1}")]
    WrongFile(ManagedTool, String),
    #[error("the disk is full: {0:?}")]
    DiskFull(ManagedTool, Option<Space>),
    #[error("not unpacked: {1}")]
    Unpack(ManagedTool, String),
    #[error("not written: {1}")]
    Write(ManagedTool, String),
    #[error("{1} does not work")]
    NotWorking(ManagedTool, &'static str),
    #[error("the chosen file does not work as {0:?}")]
    PathInvalid(SetupTool),
    #[error("the chosen {0:?} is {1:?} and has to be {2} at least")]
    TooOld(SetupTool, Option<Version>, Version),
    /// The file that ani-cli would use all the same.
    #[error("ani-cli finds another {0:?} first")]
    Outranked(SetupTool, PathBuf),
    #[error("downloads need it")]
    InUse(ManagedTool),
    #[error("not removed: {1}")]
    Remove(ManagedTool, RemoveError),
    #[error("cancelled")]
    Cancelled(ManagedTool),
    #[error("the work ended without a result")]
    Stopped(ManagedTool),
}

impl From<SetupError> for CommandError {
    fn from(error: SetupError) -> Self {
        let new = |code: &str, tool: ManagedTool| Self::new(code).with_param("tool", tool.name());
        #[expect(
            clippy::cast_precision_loss,
            reason = "a page shows megabytes, and a number of JavaScript holds no more"
        )]
        let bytes = |count: u64| count as f64;
        let unpacking =
            |tool, reason| new("setup.extract_failed", tool).with_param("reason", reason);
        let found = match &error {
            SetupError::Unsupported(tool) | SetupError::NotListed(tool) => {
                new("setup.unsupported_platform", *tool)
            }
            SetupError::NoList(tool) => new("setup.no_list", *tool),
            SetupError::ListUnavailable(_) => Self::new("setup.list_unavailable").retryable(),
            SetupError::Download(tool, _) => new("setup.download_failed", *tool).retryable(),
            SetupError::WrongFile(tool, _) => new("setup.checksum_mismatch", *tool).retryable(),
            SetupError::DiskFull(tool, space) => {
                let full = unpacking(*tool, "disk_full").retryable();
                match space {
                    Some(Space { free, needed }) => full
                        .with_number("free", bytes(*free))
                        .with_number("needed", bytes(*needed)),
                    None => full,
                }
            }
            SetupError::Unpack(tool, _) => unpacking(*tool, "archive").retryable(),
            SetupError::Write(tool, _) => unpacking(*tool, "write").retryable(),
            SetupError::NotWorking(tool, _) => new("setup.not_working", *tool).retryable(),
            SetupError::PathInvalid(tool) => {
                Self::new("setup.path_invalid").with_param("tool", tool.name())
            }
            SetupError::TooOld(tool, found, needed) => Self::new("setup.version_too_old")
                .with_param("tool", tool.name())
                .with_param(
                    "found",
                    found.map(|found| found.to_string()).unwrap_or_default(),
                )
                .with_param("needed", needed.to_string()),
            SetupError::Outranked(tool, first) => Self::new("setup.other_first")
                .with_param("tool", tool.name())
                .with_param("path", first.display().to_string()),
            SetupError::InUse(tool) => new("setup.in_use", *tool),
            SetupError::Remove(tool, RemoveError::StillThere(_)) => {
                new("setup.remove_failed", *tool).retryable()
            }
            SetupError::Remove(tool, RemoveError::FilesLeft(_)) => new("setup.files_left", *tool),
            SetupError::Cancelled(tool) => new("setup.cancelled", *tool),
            SetupError::Stopped(_) => Self::new("app.internal"),
        };
        found.with_detail(error.to_string())
    }
}
