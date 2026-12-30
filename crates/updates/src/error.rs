// SPDX-License-Identifier: GPL-3.0-or-later

use moonreel_common::error::CommandError;
use moonreel_storage::StorageError;

/// docs/10-errors-and-recovery.md, Updates.
#[derive(Debug, thiserror::Error)]
pub enum UpdatesError {
    #[error("could not look for a newer version of the app: {0}")]
    AppCheckFailed(String),
    #[error(transparent)]
    Storage(#[from] StorageError),
}

impl UpdatesError {
    pub(crate) fn to_command(&self) -> CommandError {
        let new = CommandError::new;
        let found = match self {
            Self::AppCheckFailed(_) => new("updates.app_check_failed").retryable(),
            Self::Storage(_) => new("storage.io").retryable(),
        };
        found.with_detail(self.to_string())
    }
}

impl From<UpdatesError> for CommandError {
    fn from(error: UpdatesError) -> Self {
        match error {
            UpdatesError::Storage(error) => error.into(),
            error => error.to_command(),
        }
    }
}
