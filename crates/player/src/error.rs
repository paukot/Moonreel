// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::error::CommandError;
use moonreel_storage::settings::Backend;

use crate::types::backend_name;

/// The codes of docs/10-errors-and-recovery.md, player, as far as a back end of this build
/// can cause them.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PlayerError {
    #[error("no player could be started: {detail}")]
    NoBackend { detail: String },
    #[error("{} did not start: {detail}", backend_name(*.backend))]
    BackendStartFailed { backend: Backend, detail: String },
    #[error("the stream could not be loaded: {detail}")]
    LoadFailed { detail: String },
    #[error("the stream stopped: {detail}")]
    StreamFailed { detail: String },
    #[error("the downloaded file is gone")]
    FileMissing,
    #[error("the downloaded file could not be played: {detail}")]
    FileFailed { detail: String },
    #[error("the connection to the player was lost")]
    IpcLost,
}

impl PlayerError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::NoBackend { .. } => "player.no_backend",
            Self::BackendStartFailed { .. } => "player.backend_start_failed",
            Self::LoadFailed { .. } => "player.load_failed",
            Self::StreamFailed { .. } => "player.stream_failed",
            Self::FileMissing => "player.file_missing",
            Self::FileFailed { .. } => "player.file_failed",
            Self::IpcLost => "player.ipc_lost",
        }
    }
}

impl From<PlayerError> for CommandError {
    fn from(error: PlayerError) -> Self {
        let command_error = Self::new(error.code()).with_detail(error.to_string());
        match error {
            PlayerError::BackendStartFailed { backend, .. } => {
                command_error.with_param("backend", backend_name(backend))
            }
            PlayerError::LoadFailed { .. } | PlayerError::StreamFailed { .. } => {
                command_error.retryable()
            }
            PlayerError::NoBackend { .. }
            | PlayerError::FileMissing
            | PlayerError::FileFailed { .. }
            | PlayerError::IpcLost => command_error,
        }
    }
}
