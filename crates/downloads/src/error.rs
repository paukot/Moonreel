// SPDX-License-Identifier: GPL-3.0-or-later

use std::io;
use std::path::Path;

use moonreel_common::error::CommandError;
use moonreel_engine::EngineError;
use moonreel_storage::{DownloadTool, Incomplete, StorageError};
use moonreel_tools::process::ProcessError;

use crate::disk::Space;
use crate::retry;

/// The codes of docs/10-errors-and-recovery.md, downloads.
#[derive(Debug, thiserror::Error)]
pub enum DownloadError {
    #[error("{} is missing", tool_name(*.0))]
    ToolMissing(DownloadTool),
    #[error("no space left")]
    DiskFull(Option<Space>),
    #[error("another file has the name")]
    FileExists { path: String },
    /// With the lengths when the video is only too short.
    #[error("the video is not what was wanted")]
    OutputInvalid(Option<Incomplete>),
    #[error("the file is gone")]
    FileMissing,
    #[error("there is no trash for the file")]
    TrashUnavailable,
    #[error("already in the queue")]
    Duplicate,
    #[error("the folder cannot be written to")]
    PermissionDenied { path: String },
    /// `cause` is one of Moonreel's own words: what a tool prints holds the address.
    #[error("{} ended with {exit_code:?}: {cause}", tool_name(*.tool))]
    ToolFailed {
        tool: DownloadTool,
        exit_code: Option<i32>,
        cause: String,
    },
    #[error("no progress")]
    Stalled,
    #[error("ffmpeg cannot use the proxy")]
    ProxyUnsupported,
    #[error("{}", .0.code())]
    Engine(EngineError),
    #[error(transparent)]
    Storage(#[from] StorageError),
    #[error("{0}")]
    Internal(&'static str),
}

pub(crate) fn tool_name(tool: DownloadTool) -> &'static str {
    match tool {
        DownloadTool::YtDlp => "yt-dlp",
        DownloadTool::Ffmpeg => "ffmpeg",
    }
}

impl DownloadError {
    /// What went wrong with a file in `folder`.
    pub(crate) fn of_file(error: &io::Error, folder: &Path) -> Self {
        match error.kind() {
            io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => Self::DiskFull(None),
            // Whatever else keeps a folder from being used is the same to the user.
            kind => {
                tracing::warn!(?kind, "a job folder cannot be used");
                Self::PermissionDenied {
                    path: folder.to_string_lossy().into_owned(),
                }
            }
        }
    }

    pub(crate) fn of_process(error: &ProcessError, tool: DownloadTool, folder: &Path) -> Self {
        match error {
            ProcessError::Start { .. } => Self::ToolMissing(tool),
            ProcessError::Folder { source, .. } => Self::of_file(source, folder),
            _ => Self::ToolFailed {
                tool,
                exit_code: None,
                cause: "it could not be followed".into(),
            },
        }
    }

    pub fn code(&self) -> &'static str {
        match self {
            Self::ToolMissing(_) => "downloads.tool_missing",
            Self::DiskFull(_) => "downloads.disk_full",
            Self::FileExists { .. } => "downloads.file_exists",
            Self::OutputInvalid(_) => "downloads.output_invalid",
            Self::FileMissing => "downloads.file_missing",
            Self::TrashUnavailable => "downloads.trash_unavailable",
            Self::Duplicate => "downloads.duplicate",
            Self::PermissionDenied { .. } => "downloads.permission_denied",
            Self::ToolFailed { .. } => "downloads.tool_failed",
            Self::Stalled => "downloads.stalled",
            Self::ProxyUnsupported => "downloads.proxy_unsupported",
            Self::Engine(error) => error.code(),
            Self::Storage(_) => "storage.io",
            Self::Internal(_) => "app.internal",
        }
    }
}

impl From<DownloadError> for CommandError {
    fn from(error: DownloadError) -> Self {
        let mut command_error = match error {
            // The text of an engine error may quote what the source has said.
            DownloadError::Engine(error) => Self {
                detail: None,
                ..Self::from(error)
            },
            DownloadError::Storage(error) => return error.into(),
            ref known => {
                let error = Self::new(known.code()).with_detail(known.to_string());
                match known {
                    DownloadError::ToolMissing(tool) => error.with_param("tool", tool_name(*tool)),
                    DownloadError::PermissionDenied { path }
                    | DownloadError::FileExists { path } => error.with_param("path", path),
                    DownloadError::DiskFull(Some(space)) => error
                        .with_number("free", space.free as f64)
                        .with_number("needed", space.needed as f64),
                    DownloadError::OutputInvalid(Some(lengths)) => error
                        .with_number("found_s", lengths.found_s)
                        .with_number("expected_s", lengths.expected_s),
                    DownloadError::ToolFailed {
                        tool, exit_code, ..
                    } => {
                        let code = exit_code.map_or_else(|| "?".into(), |code| code.to_string());
                        error
                            .with_param("tool", tool_name(*tool))
                            .with_param("exit_code", code)
                    }
                    _ => error,
                }
            }
        };
        command_error.retryable = retry::is_worth_it(&command_error.code);
        command_error
    }
}
